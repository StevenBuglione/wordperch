"""One server goes to a newer version, back, and to the newer one again, with everything looked at after each step (#80).

tests/integration/server_manager.py runs this with --trip-only in each of its virtual machines. --bundle and --newer are
real bundles, from build 292 on. Two people read, write notes, link accounts and get messages, all through the calls the
apps make. It takes about five minutes, and no app, no browser and no provider takes part: --mixed-only has the apps.
Every person, key and push service is made up and stays in the machine.
"""
import json
from pathlib import Path
import shlex
import time
from uuid import uuid4

from intelligence_demo import sample_publication
from server_journey import FOLDER, Reader, begins
from server_nights import call, done, opens_book
from server_setup import PASSWORD
from server_trip_aloud import KEEPS_RECEIPTS, KIND, Aloud

# Their images have the Python package that opens stored keys and notifications. Fedora's doesn't.
SYSTEMS = "debian", "ubuntu"
KEY = f"{FOLDER}/data/key.tink"
ROUTER, AGAIN, LAST = ("sk-or-v1-" + pair * 32 for pair in ("5e", "a7", "3c"))
OPENAI, BOBS = "sk-made-up-" + "1a" * 20, "sk-made-up-" + "2b" * 20
SPANISH = "es-MX, en;q=0.5"
NEW_CODE, NUEVO = "New sign-in code for your account", "Nuevo código para entrar en tu cuenta"
# What a build from here on does. An older one is only told apart, never excused for losing something.
KEEPS_NAMES, KEEPS_KEYS, SAYS_THE_LANGUAGE = 295, 295, 296


def say(*words):
    print(time.strftime("%H:%M:%S"), *words, flush=True)


class Trip:
    def __init__(self, machine, wp, old, new, changes, folder):
        self.m, self.wp, self.old, self.new = machine, wp, old, new
        self.place, self.bobs, self.notes, self.marks = 40, 25, {}, {}
        self.jars, self.gone, self.keys, self.told = ["jar", "phone", "tablet", "bob"], [], {}, {}
        self.language, self.changes = None, changes
        self.settle_in(folder)

    def there(self, *words):
        return self.m.run("python3 trip.py " + " ".join(words))

    def settle_in(self, folder):
        done(self.m, "jar", "POST", "admin/link", {"password": PASSWORD, "deviceSecret": False})
        self.reader = Reader(self.m, self.wp)
        lantern = folder / "lantern.epub"
        lantern.write_bytes(sample_publication(["The lantern by the quay glowed steadily. " * 120] * 12))
        self.m.send(lantern, "Novels/lantern.epub")
        end = time.monotonic() + 300
        while len(books := done(self.m, "jar", "GET", "books")["books"]) != 2:
            assert time.monotonic() < end, books
            time.sleep(3)
        self.book, = self.wp.sql(f"SELECT series_id FROM reading_edition WHERE id='{self.reader.edition.split('/')[1]}'")[0]
        invited = done(self.m, "jar", "POST", "admin/account-invitations", {"username": "bob"})
        done(self.m, "bob", "POST", "auth/enroll", {"username": "bob", "password": PASSWORD, "invitation": invited["code"]})
        self.bob, self.bob_edition = done(self.m, "bob", "GET", "me")["id"], opens_book(self.m, self.wp, "bob")
        blocks = done(self.m, "bob", "GET", f"{self.bob_edition}/manifest")["blocks"]
        self.bob_href = max(blocks, key=lambda block: block["end"] - block["start"])["href"]
        self.signs_in("phone", "phone", "Ada phone")
        self.signs_in("tablet", "tablet", "Ada tablet")
        titles = {book["id"]: book["title"] for book in books}
        ours, theirs = self.reader.edition.split("/")[1], self.bob_edition.split("/")[1]
        bobs, = self.wp.sql(f"SELECT series_id FROM reading_edition WHERE id='{theirs}'")[0]
        self.aloud = Aloud(self.m, self.wp, {"jar": (ours, self.reader.block["href"], titles[self.book]),
                                             "bob": (theirs, self.bob_href, titles[bobs])})

    def signs_in(self, jar, kind, name, left=None):
        head = [f"X-WordPerch-Device-Kind: {kind}", f"X-WordPerch-Device-Name: {name.replace(' ', '%20')}"]
        done(self.m, jar, "POST", "auth/wordperch", {"username": "ada", "password": PASSWORD},
             head + ([f"X-WordPerch-Left: {left}"] if left else []))

    def listed(self, jar="tablet"):
        return {d["id"]: (d["kind"], d["name"]) for d in done(self.m, jar, "GET", "me/devices")["devices"]}

    def this_phone(self):
        return next(d for d in done(self.m, "phone", "GET", "me/devices")["devices"] if d["current"])

    def names_phone(self, name):
        done(self.m, "tablet", "PUT", f"me/devices/{self.this_phone()['id']}", {"name": name})
        self.devices = self.listed()

    def reads(self, ada, bob):
        self.reader.reads_to(ada)
        status, saved = call(self.m, "bob", "GET", f"{self.bob_edition}/progress")
        known = f'If-Match: "{saved["revision"]}"' if status == 200 else "If-None-Match: *"
        done(self.m, "bob", "PUT", f"{self.bob_edition}/progress", {"href": self.bob_href, "offset": bob},
             (f"WordPerch-Reader: {self.bob}", f"Idempotency-Key: {uuid4()}", known))
        self.place, self.bobs = ada, bob

    def writes(self, title, start):
        line = f"{title}: the first line."
        done(self.m, "phone", "POST", "me/notebook/pages", {
            "operationId": str(uuid4()), "id": str(uuid4()), "title": title,
            "blocks": [{"id": "line-1", "kind": "paragraph", "text": line}]})
        words = self.reader.page[start:start + 20]
        made = done(self.m, "phone", "POST", f"books/{self.book}/notes", {
            "id": str(uuid4()), "href": self.reader.block["href"], "start": start, "end": start + 20, "quote": words,
            "body": title})
        self.notes[title], self.marks[title] = [line], made.get("quote", words)

    def links(self, jar, provider, secret):
        done(self.m, jar, "PUT", f"me/credentials/intelligence/{provider}", {"secret": secret})

    def opened(self):
        answer = json.loads(self.there("keys", KEY))
        who = {self.reader.name: "ada", self.bob: "bob"}
        named = ((*name.split(), secret) for name, secret in answer["opened"].items())
        return {f"{who[reader]} {provider}": secret for reader, provider, secret in named}, answer["aside"]

    def speaks(self):
        """Whether this version keeps the language of a device and what a message is about."""
        return self.wp.sql("SELECT count(*) FROM pragma_table_info('push_device') WHERE name='language'") == [[1]]

    def news(self, language="en"):
        items = done(self.m, "bob", "GET", "me/inbox", headers=[f"Accept-Language: {language}"])["items"]
        return {item["id"]: {part: item.get(part) for part in ("kind", "title", "body", "at", "unread")} for item in items}

    def bobs_app_starts(self):
        """The app registers for notifications at every start, whether something changed or not."""
        done(self.m, "bob", "PUT", "me/push/phone-of-bob",
             {"name": "Bob phone", "transport": "webpush", "form": "phone", "utcOffsetMinutes": 0, **self.service},
             [f"Accept-Language: {SPANISH}"])
        self.language = "es" if self.speaks() else None

    def tells_bob(self):
        """The owner makes a sign-in code for Bob: a message in the inbox that stays, and one to the phone."""
        before, heard = self.news(), self.heard()
        done(self.m, "jar", "POST", "admin/account-invitations", {"readerId": self.bob})
        made = {name: item for name, item in self.news().items() if name not in before}
        assert len(made) == 1, made
        spoken = self.news(SPANISH)[next(iter(made))]["title"]
        self.told |= {name: (item, spoken) for name, item in made.items()}
        assert spoken == (NUEVO if self.speaks() else NEW_CODE), spoken
        end = time.monotonic() + 60
        while len(now := self.heard()) == len(heard):
            assert time.monotonic() < end, "the phone was never told"
            time.sleep(1)
        assert len(now) == len(heard) + 1 and now[-1]["title"] == (NUEVO if self.language == "es" else NEW_CODE), now
        say(f"   Bob's phone was told: {now[-1]['title']!r}")

    def heard(self):
        return [json.loads(line) for line in self.m.run("cat trip.heard").splitlines()]

    def whole(self, build):
        self.reader.finds(build, self.place, self.changes and build == self.new)
        assert done(self.m, "bob", "GET", f"{self.bob_edition}/progress")["offset"] == self.bobs
        for jar, wanted in [*((jar, 200) for jar in self.jars), *((jar, 401) for jar in self.gone)]:
            status, _ = call(self.m, jar, "GET", "me")
            assert status == wanted, f"{jar} answers {status}, not {wanted}"
        assert done(self.m, "jar", "GET", "me/admin")["linked"], "the owner has to confirm again"
        assert self.listed() == self.devices, (self.listed(), self.devices)
        assert len(self.listed("bob")) == 1
        found = {page["title"]: [block["text"] for block in done(self.m, "phone", "GET", "me/notebook/pages/" + page["id"])["blocks"]]
                 for page in done(self.m, "phone", "GET", "me/notebook/pages")["pages"]}
        assert all(found.get(title) == lines for title, lines in self.notes.items()), (found, self.notes)
        held = {note["body"]: note["quote"] for note in done(self.m, "phone", "GET", f"books/{self.book}/notes")["notes"]}
        assert all(held.get(title) == quote for title, quote in self.marks.items()), (held, self.marks)
        assert len(done(self.m, "phone", "GET", "books")["books"]) == 2
        done(self.m, "jar", "GET", "admin/server-update")
        plain, spanish, speaks = self.news(), self.news(SPANISH), self.speaks()
        for name, (item, spoken) in self.told.items():
            assert plain[name] == item, (plain[name], item)
            assert spanish[name]["title"] == (spoken if speaks else NEW_CODE), (spanish[name], spoken)
        phones = self.wp.sql(f"SELECT device_id{', language' if speaks else ''} FROM push_device")
        assert phones == [["phone-of-bob", self.language] if speaks else ["phone-of-bob"]], phones
        opened, aside = self.opened()
        assert opened == self.keys, "stored keys don't open: " + str({name: bool(secret) for name, secret in opened.items()})
        aloud = self.aloud.whole()
        assert self.wp.sql("SELECT integrity_check FROM pragma_integrity_check") == [["ok"]]
        say(f"   build {build} has everything: {len(self.notes)} notes, {len(self.told)} messages, {len(self.devices)} devices, "
            f"{'no place for' if aloud is None else aloud} receipts for reading aloud, "
            f"{len(opened)} keys, {aside or 0} set aside; the language of notifications is {self.language}")

    def moves(self, words, build):
        before, began = json.loads(self.there("counts")), time.monotonic()
        answer = self.wp.ask(words)
        took, after = time.monotonic() - began, json.loads(self.there("counts"))
        less = {name: (count, after.get(name)) for name, count in before.items() if count and after.get(name, 0) < count}
        kept = answer.get("kept") or {}
        say(f"{words.split()[0]} to {build} in {took:.0f} s. Came along: {kept.get('brought')}. Left out: {kept.get('leftOut')}. "
            f"Notes: {[note['message'] for note in answer.get('notes', [])]}. Tables with fewer rows: {less or 'none'}")
        return kept, [note["message"] for note in answer.get("notes", [])]

    def leaves_and_returns(self, build, tag):
        """The app left a server that didn't answer: it kept only the mark of its sign-in, and signs in again."""
        shown, before = self.this_phone()["name"], len(self.listed())
        left = self.there("mark", "phone").strip()
        self.m.run(f"mv phone phone-{tag}")
        self.signs_in("phone", "phone", "Ada phone", left)
        now, after = self.this_phone()["name"], len(self.listed())
        assert (now, after) == (shown if build >= KEEPS_NAMES else "Ada phone", before), (shown, now, before, after)
        self.gone.append(f"phone-{tag}")
        self.devices = self.listed()

    def another_key_file(self):
        """The server runs with another key file, somebody links again, and the right file comes back."""
        self.wp.ask("stop")
        self.m.run(f"mv {KEY} right.tink && WORDPERCH_KEY_FILE={KEY} {FOLDER}/current/bin/wordperch admin init-key")
        self.wp.ask("start", expected=None)
        self.wp.settle()
        self.links("phone", "openrouter", AGAIN)
        assert self.opened()[0] == {"ada openrouter": AGAIN, "ada openai": None, "bob openai": None}
        self.wp.ask("stop")
        self.m.run(f"mv {KEY} wrong.tink && mv right.tink {KEY}")
        self.wp.ask("start")
        self.wp.settle()
        assert self.opened() == ({"ada openrouter": None, "ada openai": OPENAI, "bob openai": BOBS}, 1)
        self.links("phone", "openrouter", LAST)
        self.keys["ada openrouter"] = LAST
        say("   another key file came and went: the earlier keys open again")

    def begins_to_read(self):
        self.reads(40, 25)
        self.names_phone("Hall phone")
        self.writes("Before the update", 5)
        self.links("phone", "openrouter", ROUTER)
        self.links("phone", "openai", OPENAI)
        self.links("bob", "openai", BOBS)
        self.keys = {"ada openrouter": ROUTER, "ada openai": OPENAI, "bob openai": BOBS}
        self.bobs_app_starts()
        self.tells_bob()
        self.aloud.hears("jar", 0)

    def goes_back(self):
        """The rollback takes along what was written since, and names a language that has no place."""
        spoke, language = self.speaks(), self.language
        kept, _ = self.moves("rollback", self.old)
        if not kept:
            return
        assert kept["brought"] and not kept["addBack"], kept
        lost = spoke and not self.speaks()
        self.language = None if lost else language
        named = [line for line in kept["leftOut"] if line.startswith("the language of notifications: ")]
        assert self.new < SAYS_THE_LANGUAGE or len(named) == bool(lost and language), kept["leftOut"]
        receipts = [line for line in kept["leftOut"] if line.startswith(KIND)]
        lost = self.new >= KEEPS_RECEIPTS and not self.aloud.keeps()
        assert len(receipts) == lost, kept["leftOut"]
        said = json.loads(self.m.run(f"{self.wp.command} backup import-writes {shlex.quote(kept['file'])}").splitlines()[-1])
        assert not said["applied"] and not said["removed"], said


def check(machine, wp, files, book, changes, folder):
    old, new = files["one"][1], files["three"][1]
    machine.send(Path(__file__).with_name("server_trip_there.py"), "trip.py")
    begins(machine, wp, book)
    machine.run(f"umask 077; printf 'WORDPERCH_PUSH_ALLOW_PRIVATE=true\\nWORDPERCH_PUSH_ROUND_SECONDS=2\\n' >> {FOLDER}/settings.env")
    machine.run("nohup python3 trip.py listen > trip.service 2> trip.wrong < /dev/null & "
                "nohup python3 trip.py speak > trip.voice 2>> trip.wrong < /dev/null & sleep 2")
    wp.ask("stop")
    wp.ask("start")
    trip = Trip(machine, wp, old, new, changes, folder)
    trip.service = json.loads(machine.run("cat trip.service; cat trip.wrong >&2"))
    trip.begins_to_read()
    trip.whole(old)
    at_first = dict(trip.keys)

    trip.moves("update --file three.tar --unsigned", new)
    trip.whole(new)
    for jar, start in (("jar", 0), ("jar", 30), ("bob", 10)):
        trip.aloud.hears(jar, start)
    trip.leaves_and_returns(new, "first")
    trip.names_phone("Porch phone")
    trip.reads(90, 60)
    trip.writes(f"Written on {new}", 40)
    trip.tells_bob()
    trip.bobs_app_starts()
    trip.tells_bob()
    if new >= KEEPS_KEYS:
        trip.another_key_file()
    if trip.aloud.keeps():
        trip.aloud.one_is_too_old(trip.reader.name)
    trip.whole(new)

    trip.goes_back()
    if changes:
        # Stored keys go back to what they were at the backup. Everything else that readers wrote comes along.
        trip.keys = at_first
    trip.whole(old)
    trip.leaves_and_returns(old, "second")
    trip.names_phone("Garden phone")
    trip.reads(120, 60)
    trip.writes(f"Written on {old} again", 70)
    trip.tells_bob()
    trip.aloud.hears("jar", 60)
    trip.aloud.clears("bob")
    trip.whole(old)

    _, notes = trip.moves("update --file three.tar --unsigned", new)
    if new >= KEEPS_RECEIPTS and changes:
        assert any(KIND in note for note in notes), notes
    trip.whole(new)
    trip.aloud.hears("jar", 90)
    trip.aloud.clears("bob")
    trip.aloud.hears("bob", 40)
    trip.tells_bob()
    trip.bobs_app_starts()
    trip.tells_bob()
    trip.leaves_and_returns(new, "third")
    trip.writes(f"Written on {new} again", 100)
    machine.run("systemctl --user restart wordperch")
    wp.settle()
    trip.whole(new)
    wrong = machine.run("journalctl --user -u wordperch --no-pager -q | grep -E ' (WARN|ERROR) |panicked' | grep -v 'nobody signed' || true")
    say("   the server's log has no other warning" if not wrong.strip() else f"   from the server's log:\n{wrong.strip()[-1500:]}")
