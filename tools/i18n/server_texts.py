#!/usr/bin/env python3
"""Count the sentences the server writes only in English. The number may only go down.

    python3 tools/i18n/server_texts.py            check the count against server_texts.json
    python3 tools/i18n/server_texts.py --list     print every counted sentence with its file and line
    python3 tools/i18n/server_texts.py --lower    write the lower numbers after translating some

A sentence is a string of at least two words that begins with a capital letter or a value. One that stands in both languages,
in `language.pick("English", "Español")`, in an arm of `match language` or in the table of a `words.rs`, isn't counted. Tests, log lines, panics and
SQL aren't either. server_texts.json gives every other file with sentences a place: `english` with its count, or
`apart` with the reason why its sentences aren't counted. A file in neither list fails the check.
"""
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
KNOWN = Path(__file__).with_name("server_texts.json")
TOKEN = re.compile(
    r"""//[^\n]*"""
    r"""|b?r(?P<hashes>\#*)"(?P<raw>(?:.|\n)*?)"(?P=hashes)"""
    r"""|b?"(?P<text>(?:\\(?:.|\n)|[^"\\])*)\""""
    r"""|'(?:\\[^'\n]{1,9}|[^\\'\n])'"""
    r"""|(?P<name>[A-Za-z_][A-Za-z0-9_]*!?)"""
    r"""|(?P<sign>=>|\S)"""
)
SENTENCE = re.compile(r"""[A-Z][^\n]*?[a-z’'"”}] [A-Za-z“\\"{(]|\{\w*\}(?:['’]s)? [a-z]+(?: [a-z]+|\.$)""")
SQL = re.compile(r"\s*(?:SELECT|INSERT|UPDATE|DELETE|WITH|CREATE|PRAGMA|ALTER|DROP|FROM|AND|EXISTS|NOT|CASE|COALESCE)\b")
UNSEEN = {
    "trace!", "debug!", "info!", "warn!", "error!", "assert!", "assert_eq!", "assert_ne!", "panic!", "unreachable!",
    "todo!", "unimplemented!", "matches!", "expect", "starts_with", "ends_with", "contains", "strip_prefix",
    "Internal", "pick",
}
TESTS = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\n]*\n\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")


class Place:
    def __init__(self, opened, called, spoken):
        self.opened, self.called, self.spoken = opened, called, spoken


PAIR = re.compile(r'''\(\s*"((?:\\.|[^"\\])*)",\s*"(?:\\.|[^"\\])*",?\s*\)''')
TABLE = re.compile(r"const SAID: [^=]*= &\[(.*?)\n\];", re.DOTALL)
VALUE = re.compile(r"\{[^{}]*\}")


def paired(root):
    """The sentences a table of kept sentences says in Spanish when they are read."""
    return {VALUE.sub("{}", pair[1]) for path in root.glob("crates/*/src/words.rs")
            for table in TABLE.findall(path.read_text()) for pair in PAIR.finditer(table)}


def sentences(code):
    """The line and text of each sentence that only stands in English."""
    code = TESTS.split(code)[0]
    places, last, found = [Place("", "", False)], [""] * 4, []
    for token in TOKEN.finditer(code):
        text = token["raw"] if token["raw"] is not None else token["text"]
        if text is not None:
            text = re.sub(r"\\\n\s*", "", text)
            hidden = any(place.spoken or place.called in UNSEEN or place.called == "#" for place in places)
            if not hidden and SENTENCE.match(text) and not SQL.match(text):
                found.append((code.count("\n", 0, token.start()) + 1, text))
            last = [*last[1:], '"']
            continue
        word = token["name"] or token["sign"]
        if word is None:
            continue
        here = places[-1]
        if word in ("(", "[", "{"):
            called = last[-1] if re.match(r"[\w#]", last[-1]) else ""
            places.append(Place(word, called, False))
        elif word in (")", "]", "}"):
            if len(places) > 1:
                places.pop()
            if word == "}" and places[-1].opened == "{":
                places[-1].spoken = False
        elif word == "=>":
            here.spoken = last[-4:-1] == ["Language", ":", ":"]
        elif word == ",":
            here.spoken = False
        last = [*last[1:], word]
    return found


def read(root):
    found, said = {}, paired(root)
    for path in sorted(root.glob("crates/*/src/**/*.rs")):
        name = path.relative_to(root).as_posix()
        if re.search(r"/tests(/|\.rs$)|-api/src/contract(/|\.rs$)", name):
            continue
        lines = [(line, text) for line, text in sentences(TABLE.sub("", path.read_text())) if VALUE.sub("{}", text) not in said]
        if lines:
            found[name] = lines
    return found


def compare(found, known):
    """What is wrong with the known numbers, one line each."""
    english, apart = known["english"], known["apart"]
    wrong = []
    for name, lines in found.items():
        if any(name.startswith(prefix) for prefix in apart):
            continue
        before = english.get(name, 0)
        if len(lines) > before:
            wrong.append(f"{name}: {len(lines)} sentences only in English, {before} known. Say the new ones in Spanish too.")
        elif len(lines) < before:
            wrong.append(f"{name}: {len(lines)} left of {before}. Run tools/i18n/server_texts.py --lower.")
    gone = [name for name in english if name not in found]
    wrong += [f"{name}: none left. Run tools/i18n/server_texts.py --lower." for name in gone]
    wrong += [f"{prefix}: no sentences there any more. Take it out of `apart`."
              for prefix in apart if not any(name.startswith(prefix) for name in found)]
    return wrong


def lowered(found, known):
    english = {name: min(count, len(found.get(name, []))) for name, count in known["english"].items()}
    return {**known, "english": {name: count for name, count in english.items() if count}}


def main():
    known, found = json.loads(KNOWN.read_text()), read(ROOT)
    if "--lower" in sys.argv:
        known = lowered(found, known)
        KNOWN.write_text(json.dumps(known, indent=2, ensure_ascii=False) + "\n")
    if "--list" in sys.argv:
        for name in known["english"]:
            for line, text in found.get(name, []):
                print(f"{name}:{line}: {text[:160]}")
    wrong = compare(found, known)
    print("\n".join(wrong), file=sys.stderr)
    print(f"{sum(known['english'].values())} server sentences in {len(known['english'])} files are still only in English.")
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main())
