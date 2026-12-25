"""What breaks between an app and a server of different versions, read from their two API contracts.

`breaks(app, server)` lists what an app built for one contract can't do with a server that speaks the other. It works in
both directions, because phone and TV apps update on their own schedule and either side can be the newer one.

- An answer: the app reads the fields its contract promises. A promised field the server may leave out, a `null`, a type or
  a word (enum value) the app's contract doesn't have is a break. Fields the app doesn't know are skipped.
- A request: the server takes what its contract allows. A field it needs and the app never sends, a word it doesn't
  know, or a field it refuses to take is a break.
- A call the server doesn't have is listed by `missing`, because a newer app meets that every time a feature is added.
"""
METHODS = ("get", "put", "post", "patch", "delete")


def operations(contract):
    return {f"{method.upper()} {path}": item[method] for path, item in contract["paths"].items()
            for method in METHODS if method in item}


def missing(app, server):
    return sorted(operations(app).keys() - operations(server).keys())


def breaks(app, server):
    found = []
    theirs = operations(server)
    for name, call in sorted(operations(app).items()):
        if name not in theirs:
            continue
        other = theirs[name]
        asked = Comparison(sender=app, receiver=server, refuses_unknown=True)
        asked.body(call.get("requestBody"), other.get("requestBody"))
        asked.parameters(call.get("parameters", []), other.get("parameters", []))
        answered = Comparison(sender=server, receiver=app, refuses_unknown=False)
        for status, answer in other["responses"].items():
            if status.startswith("2") and status in call["responses"]:
                answered.contents(answer, call["responses"][status])
            elif status.startswith("2"):
                answered.found.append(f"answers {status}, which the app doesn't expect")
        found += [f"{name}: request {problem}" for problem in dict.fromkeys(asked.found)]
        found += [f"{name}: answer {problem}" for problem in dict.fromkeys(answered.found)]
    return found


class Comparison:
    """Whether everything the sender's schema allows can be read with the receiver's."""

    def __init__(self, sender, receiver, refuses_unknown):
        self.sender, self.receiver, self.refuses_unknown = sender, receiver, refuses_unknown
        self.found, self.seen = [], set()

    def body(self, sent, taken):
        if sent and taken:
            self.contents(sent, taken)
        elif taken and taken.get("required"):
            self.found.append("needs a body the app doesn't send")

    def parameters(self, sent, taken):
        names = {(one["in"], one["name"].lower()) for one in sent}
        for one in taken:
            if one.get("required") and (one["in"], one["name"].lower()) not in names:
                self.found.append(f"needs {one['name']}, which the app doesn't send")

    def contents(self, sent, taken):
        sent, taken = follow(sent, self.sender)[0], follow(taken, self.receiver)[0]
        both = sent.get("content", {}).keys() & taken.get("content", {}).keys()
        for kind in sorted(both):
            self.schema(sent["content"][kind].get("schema", {}), taken["content"][kind].get("schema", {}), "")

    def schema(self, sent, taken, where):
        sent, sent_name = follow(sent, self.sender)
        taken, taken_name = follow(taken, self.receiver)
        if sent_name and taken_name:
            if (sent_name, taken_name) in self.seen:
                return
            self.seen.add((sent_name, taken_name))
            where = taken_name
        variants, readers = choices(sent), choices(taken)
        if len(variants) > 1 or len(readers) > 1:
            self.variants(variants, readers, where)
            return
        self.kinds(sent, taken, where)
        self.words(sent, taken, where)
        self.fields(sent, taken, where)
        if "items" in sent and "items" in taken:
            self.schema(sent["items"], taken["items"], f"{where}[]")

    def variants(self, sent, taken, where):
        for one in sent:
            tries = []
            for other in taken:
                attempt = Comparison(self.sender, self.receiver, self.refuses_unknown)
                attempt.seen = set(self.seen)
                attempt.schema(one, other, where)
                if not attempt.found:
                    break
                tries.append(attempt.found)
            else:
                closest = min(tries, key=len, default=[])
                self.found.append(f"{where or 'body'} may be {label(one, self.sender)}, which the other side can't read"
                                  + (f" ({closest[0]})" if closest else ""))

    def kinds(self, sent, taken, where):
        allowed, given = kinds(taken), kinds(sent)
        if allowed and given and (extra := {kind for kind in given if not fits(kind, allowed)}):
            self.found.append(f"{where or 'body'} may be {' or '.join(sorted(extra))}, not only {' or '.join(sorted(allowed))}")

    def words(self, sent, taken, where):
        known, given = words(taken), words(sent)
        if known is None or (given is None and not kinds(sent)):
            return
        if given is None:
            self.found.append(f"{where} may be any {' or '.join(sorted(kinds(sent)))}, not only {len(known)} known words")
        elif extra := sorted(map(str, given - known)):
            self.found.append(f"{where} may be {', '.join(extra)}, which the other side doesn't know")

    def fields(self, sent, taken, where):
        gives, takes = sent.get("properties", {}), taken.get("properties", {})
        if "properties" not in sent or "properties" not in taken:
            return
        always = set(sent.get("required", []))
        for name in taken.get("required", []):
            if name not in gives:
                self.found.append(f"{where}.{name} is needed but never sent")
            elif name not in always:
                self.found.append(f"{where}.{name} is needed but may be left out")
        if self.refuses_unknown and taken.get("additionalProperties") is False:
            self.found += [f"{where}.{name} is refused" for name in gives if name not in takes]
        for name in gives.keys() & takes.keys():
            self.schema(gives[name], takes[name], f"{where}.{name}")


def follow(schema, contract):
    name = None
    while "$ref" in schema:
        name = schema["$ref"].rsplit("/", 1)[1]
        target = contract
        for step in schema["$ref"].removeprefix("#/").split("/"):
            target = target[step]
        schema = target
    if len(schema.get("allOf", [])) == 1:
        inner, inner_name = follow(schema["allOf"][0], contract)
        return inner, name or inner_name
    return schema, name


def choices(schema):
    return schema.get("oneOf") or schema.get("anyOf") or [schema]


def kinds(schema):
    kind = schema.get("type", [])
    return {kind} if isinstance(kind, str) else set(kind)


def fits(kind, allowed):
    return kind in allowed or (kind == "integer" and "number" in allowed)


def words(schema):
    if "const" in schema:
        return {schema["const"]}
    return set(schema["enum"]) if "enum" in schema else None


def label(schema, contract):
    followed, name = follow(schema, contract)
    return name or " or ".join(sorted(kinds(followed))) or "something else"
