"""What a voice service was given to read aloud, on a server that goes to a newer version and back (#80).

server_trip.py listens with this in each version. From build 299 on, the server writes down every stretch of listening for
its reader: which book, to whom, when and how many characters. An older one has no place for that list. The voice
service is a stand-in on the machine itself, and what it was sent decides how long a receipt has to be.
"""
import json
from uuid import uuid4

from server_nights import call, done

KEEPS_RECEIPTS = 299
KIND = "receipts for reading aloud"
MONTH = 30 * 86_400


class Aloud:
    def __init__(self, machine, wp, books):
        """`books` has each reader's cookie jar with the edition, the section and the name of the book they hear."""
        self.m, self.wp, self.books = machine, wp, books
        self.listed = {jar: {} for jar in books}
        self.service = json.loads(machine.run("cat trip.voice; cat trip.wrong >&2"))
        done(machine, "jar", "PUT", "admin/speech", self.service)
        for jar in books:
            speaker, = done(machine, jar, "GET", "me/speech")["speakers"]
            self.speaker, self.destination = speaker["id"], speaker["destination"]
            done(machine, jar, "PUT", f"me/speech/{self.speaker}", {"allowed": True, "destination": self.destination})

    def keeps(self):
        return self.wp.sql("SELECT count(*) FROM pragma_table_info('speech_receipt')") != [[0]]

    def sent(self):
        return [json.loads(line)["input"] for line in self.m.run("cat trip.spoken").splitlines()]

    def shown(self, jar):
        rows = [row for row in done(self.m, jar, "GET", "me/intelligence/usage") if row["task"] == "read_aloud"]
        return {row["id"]: row for row in rows}

    def hears(self, jar, start, length=30):
        """One passage. It joins the receipt of the last half hour, or begins the reader's first."""
        edition, href, title = self.books[jar]
        sent, before = self.sent(), self.shown(jar)
        done(self.m, jar, "POST", f"me/speech/{self.speaker}/readings", {
            "edition": edition, "href": href, "start": start, "end": start + length, "voice": "alto", "speedPercent": 100})
        new = self.sent()[len(sent):]
        assert len(new) == 1 and new[0].strip(), new
        now = self.shown(jar)
        if not self.keeps():
            assert not now, now
            return
        changed = [row for name, row in now.items() if before.get(name) != row]
        assert len(changed) == 1 and len(now) == max(1, len(before)), (before, now)
        row, = changed
        earlier = before.get(row["id"], {"aloud": {"characters": 0}})["aloud"]["characters"]
        assert row["aloud"]["characters"] == earlier + len(new[0]), (row, earlier, new)
        assert (row["destination"], row["aloud"]["book"], row["aloud"]["paidBy"]) == (self.destination, title, "OWNER"), row
        assert new[0].strip() not in json.dumps(row), "the receipt has the book's text"
        self.listed[jar] = now

    def one_is_too_old(self, reader, jar="jar"):
        """A receipt of 31 days ago, as one that ran out while the server was away. Nobody may see it again."""
        self.wp.sql("INSERT INTO speech_receipt SELECT principal_id,'" + str(uuid4()) + "',book_id,speaker,name,destination,"
                    f"paid_by,1,7,started_at-{MONTH + 86_400},last_at-{MONTH + 86_400} FROM speech_receipt WHERE principal_id='{reader}'")
        assert self.shown(jar) == self.listed[jar]

    def clears(self, jar):
        """The reader clears their AI history. A version with no place for receipts has none to clear and can't note that
        it did, so what was written before going back is there again after the next update."""
        done(self.m, jar, "DELETE", "me/ask-history")
        if self.keeps():
            self.listed[jar] = {}

    def whole(self):
        """Every reader finds exactly their own receipts, or none where the version has no place for them."""
        keeps = self.keeps()
        for jar, receipts in self.listed.items():
            shown = self.shown(jar)
            assert shown == (receipts if keeps else {}), f"{jar} finds {shown}, not {receipts}"
            speaker, = done(self.m, jar, "GET", "me/speech")["speakers"]
            assert speaker["allowed"], f"{jar} has to agree to the voice service again"
        assert call(self.m, "jar", "GET", "admin/speech")[1]["hasKey"], "the voice service lost its key"
        return sum(map(len, self.listed.values())) if keeps else None
