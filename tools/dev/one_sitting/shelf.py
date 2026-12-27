"""Fills a new server: libraries, two readers, what they have read, noted and asked, music and films. It uses the server's
own calls, and its database only for what no call can make, such as past dates. Nothing here asks an AI."""
from datetime import datetime, timedelta
import re
import secrets
import time

from . import almanac, chat, place, words
from .books import BEES, LAMPS, LANTERN, STAIR
from .sounds import LONG, SERIES, SHOW

ALEX, BLAIR = "Alex", "Blair"
MUSIC, FILMS = "wordperch-music-files", "wordperch-video-files"
ALMANAC, HIDDEN, LOW = almanac.TITLE, "The Orchard Clock", "Low Water"
# Home shows "Catch me up" for the book read last, after three weeks away and an hour of reading. So Alex has read nothing since.
AWAY = 23
# Due at once. The owner's list answers three on the iPhone, one each in Safari and on the Home Screen, and three on an Android phone.
CARDS = (
    ("pale as straw", "What was odd about the spare rope?", "It was new, and tied by someone who didn’t know the harbour."),
    ("two books", "How many books does the harbour master keep?", "Two. One is open to everyone."),
    ("thirty-one of them", "How many steps go down to the water?", "Thirty-one. When Mara was a child there were thirty."),
    ("flour on his sleeves", "What does Jory do for a living?", "He bakes."),
    ("eleven years", "How long had the lock on the gate been shut?", "Eleven years."),
    ("nine names in the book", "What stands beside each name in the second book?", "A date. The last one is tomorrow’s."),
    ("full of maps", "What do all the maps in the kitchen show?", "The same short piece of river."),
    ("They did this forty times", "How often did they measure the river?", "Forty times, and Mara wrote each number down."),
)
# What Explain would have said about a sentence of the first chapter, on the words of a card. Written by hand.
EXPLAINED = ("thirty-one of them", "There is one step more than Mara remembers. She counted them as a child, holding someone’s sleeve, and there had been thirty.")


def password():
    """Five words of the story, about 40 bits: easy to type on a phone and long enough for one afternoon."""
    known = sorted({word for text in words.NIGHT for word in re.findall(r"\b[a-z]{4,7}\b", text)})
    return "-".join(secrets.choice(known) for _ in range(5))


def utf16(text):
    return len(text.encode("utf-16-le")) // 2


def libraries(site, admin, made):
    """Two folder libraries. The files go into the server's own folder and are read from there."""
    for name, folder in (("Books", "books"), ("Audiobooks", "recordings")):
        found = site.ask("admin/libraries", admin, dict(name=name, provider="managed", location=name))
        library = next(one["id"] for one in found["libraries"] if one["name"] == name)
        site.put_library(made / folder, name)
        site.ask(f"admin/libraries/{library}/scan", admin, {})


def invite(site, admin, name, key):
    who, given = {}, password()
    code = site.ask("admin/account-invitations", admin, dict(username=name))["code"]
    site.ask("auth/enroll", who, dict(username=name, password=given, invitation=code))
    site.keep_account(key, name, given)
    return who, given


def claim(site, code):
    """The box's first person: what the setup page does for the administrator."""
    opening = {}
    site.ask("setup/claim", opening, dict(code=code, name=ALEX))
    enrolled, given = invite(site, opening, ALEX, "owner")
    who = {**opening, **enrolled}
    site.ask("admin/link", who, dict(password=given, deviceSecret=False))
    return who


class Desk:
    """One reader at the server, and the books by title."""

    def __init__(self, site, who):
        self.site, self.who, self.books, self.numbers = site, who, {}, {}
        self.id = self.ask("me")["id"]

    def ask(self, path, body=None, **more):
        return self.site.ask(path, self.who, body, **more)

    def find(self, wanted):
        def look():
            rows, cursor = [], ""
            while cursor is not None:
                page = self.ask(f"books?limit=100{cursor}")
                rows += page["books"]
                cursor = f"&cursor={page['nextCursor']}" if page.get("nextCursor") else None
            self.books = {one["title"]: one["id"] for one in rows}
            self.numbers = {one["title"]: one.get("number") for one in rows}
            return wanted <= set(self.books)
        self.site.until("listed every book", look)

    def text(self, title):
        """A book's chapters in order, as (href, text), once it is ready to read."""
        book = self.books[title]
        edition = self.site.until(f"prepared {title}", lambda: (self.ask(f"books/{book}/prepare", {}) or {}).get("editionId"))
        rows = self.site.rows("SELECT href, text FROM reading_resource WHERE edition_id=?", edition)
        return edition, sorted(rows, key=lambda row: [int(n) for n in re.findall(r"\d+", row[0])])

    def read(self, title, chapters, into=.4, *, days, minutes=40):
        """Has read [chapters] whole and stands [into] the next one, since [days] ago, after [minutes] of reading."""
        edition, parts = self.text(title)
        steps, ended = [], int(time.time() - days * 86_400)
        for n, (href, text) in enumerate(parts[:chapters + 1]):
            if end := utf16(text) if n < chapters else int(utf16(text) * into):
                steps.append(("INSERT INTO confirmed_reading_range VALUES(?,?,?,0,?)", (self.id, edition, href, end)))
        href, text = parts[min(chapters, len(parts) - 1)]
        offset = int(utf16(text) * into) if chapters < len(parts) else utf16(text)
        self.ask(f"editions/{edition}/progress", dict(href=href, offset=offset), method="PUT",
                 headers={"WordPerch-Reader": self.id, "Idempotency-Key": secrets.token_urlsafe(24), "If-None-Match": "*"})
        steps.append(("UPDATE reading_checkpoint SET saved_at=? WHERE principal_id=? AND edition_id=?", (ended, self.id, edition)))
        for n in range(-(-minutes // 30)):
            steps.append(("INSERT INTO reader_reading_time VALUES(?,?,?,?,?)",
                          (self.id, self.books[title], ended // 3600 - 1 - n * 24, min(30, minutes - n * 30) * 60_000, min(30, minutes - n * 30) * 230)))
        self.site.steps(steps)

    def spot(self, title, quote, chapter=None):
        """Where the words stand, as (href, chapter, start, end)."""
        for n, (href, text) in enumerate(self.text(title)[1], 1):
            if quote in text and chapter in (None, n):
                begins = text.index(quote)
                return href, n, utf16(text[:begins]), utf16(text[:begins + len(quote)])
        raise RuntimeError(f"{title} has no {quote!r}")

    def note(self, title, quote, body="", chapter=None):
        href, chapter, start, end = self.spot(title, quote, chapter)
        self.ask(f"books/{self.books[title]}/notes", dict(href=href, start=start, end=end, quote=quote, body=body, chapter=chapter))

    def bookmark(self, title, quote):
        href, _, start, _ = self.spot(title, quote)
        self.ask(f"books/{self.books[title]}/bookmarks", dict(href=href, offset=start, excerpt=quote))

    def page(self, title, blocks, book):
        made = self.ask("me/notebook/pages", dict(operationId=secrets.token_hex(12), title=title, blocks=blocks, book=self.books[book]))
        return (made.get("page") or made)["id"]


def finished(desk):
    desk.read(LAMPS, 12, days=AWAY + 5, minutes=30)
    book, ended = desk.books[LAMPS], int((datetime.now() - timedelta(days=AWAY + 5)).timestamp())
    desk.ask(f"me/books/{book}/marks", dict(finished=True), method="PUT")
    told = desk.site.rows("SELECT at FROM reader_finish_event WHERE principal_id=? AND book_id=?", desk.id, book)[0][0]
    desk.ask("me/stats/finishes", dict(bookId=book, at=told, to=ended))
    desk.site.rows("UPDATE reader_book_mark SET at=? WHERE principal_id=? AND book_id=?", ended, desk.id, book)
    desk.note(LAMPS, words.chapters_of_night(1, 6)[0][1][0].split(".")[0], "The first sentence says it all.", 1)


def gate(desk):
    """The book with music, cards, a saved explanation and a page with a table."""
    desk.read(LANTERN, 4, days=AWAY + 3)
    first = words.chapters_of_night(1)[0][1]
    desk.note(LANTERN, "found one more than there should have been", "She counts to feel safe. Who tied it?", 1)
    desk.note(LANTERN, first[2].split("”")[0].split("“")[1], chapter=1)
    desk.note(LANTERN, words.chapters_of_night(2)[1][1][0].split(".")[0], chapter=2)
    for quote, front, back in CARDS:
        desk.note(LANTERN, quote, f"{front}\n\n{back}\n\n#flashcard")
    desk.note(LANTERN, EXPLAINED[0], f"{EXPLAINED[1]}\n\n#explanation")
    desk.page("The river gate", [
        dict(kind="heading", text="What I know so far"),
        dict(kind="paragraph", text="Somebody oils the gate at night. The harbour master knows, and he won’t say who it is."),
        dict(kind="list", text="The rope is new."), dict(kind="list", text="The lantern was still warm."),
        dict(kind="checklist", text="Look again at the second book", fields=dict(checked=True)), dict(kind="checklist", text="Find out who bakes on Tuesdays"),
        dict(kind="table", fields=dict(cells=[["Who", "Where", "What they carry"], ["Mara", "The quay", "The lantern"], ["Jory", "The bakery", "Bread"]])),
        dict(kind="callout", text="The number of steps changes.")], LANTERN)


def bees(desk):
    """The book for the notes: read to the middle, with highlights, bookmarks and two notes written by hand."""
    desk.read(BEES, 3, days=AWAY + 2)
    for quote, body in (("an hour spent watching it will tell you more than a whole afternoon with the lid off", "Watch first, open later. Is that true for people too?"),
                        ("Work slowly, and from the side, never across the entrance.", ""), ("A hive is not improved by being looked at.", ""),
                        ("The queen lays faster than you would believe", ""), ("A colony without room will make plans of its own.", "This is why they swarm. Compare with the chapter after this one.")):
        desk.note(BEES, quote, body)
    for quote in ("Choose a place that gets the morning sun", "Look for three things and then close up"):
        desk.bookmark(BEES, quote)
    desk.page("Bees in spring", [dict(kind="paragraph", text="Give them room before they ask for it."),
                                 dict(kind="ordered", text="Eggs"), dict(kind="ordered", text="Food"), dict(kind="ordered", text="Room")], BEES)


def main_book(desk):
    """The book for the steps with an AI. It was read last, so Home offers to catch the reader up."""
    chapters, into = almanac.STANDS
    found = next(one for one in desk.ask("me/audiobooks")["audiobooks"] if one["title"] == ALMANAC)
    recording, length = found["id"], found["lengthMs"]
    # The recording stands at the same place. The text was used after it, so Home goes on with the text.
    found = desk.ask(f"me/audiobooks/{recording}")
    here, after = (found["chapters"][n]["startMs"] for n in (chapters, chapters + 1))
    stands = int(here + (after - here) * into)
    if length - stands < 10 * 60_000:
        raise RuntimeError(f"less than ten minutes of {ALMANAC} are left to hear")
    desk.ask(f"me/audiobooks/{recording}/place", dict(version=found["version"], part=0, atMs=stands), method="PUT",
             headers={"WordPerch-Reader": desk.id, "Idempotency-Key": secrets.token_urlsafe(24), "If-None-Match": "*"})
    desk.site.rows("UPDATE audiobook_place SET saved_at=? WHERE principal_id=?", int(time.time() - (AWAY + 1) * 86_400), desk.id)
    desk.read(ALMANAC, chapters, into, days=AWAY, minutes=95)
    desk.note(ALMANAC, almanac.OPEN, "Why eleven? Nobody on the island knows.")
    desk.note(ALMANAC, "The page for the ninth of March had been cut out.")
    aunt = desk.page("Perpetua", [dict(kind="paragraph", text="Linnet’s aunt, and Casimir’s sister. She rang the tide bell for nine years."),
                                  dict(kind="paragraph", text="She was going to marry Doctor Voss. After the ninth of March she sent the ring back.")], ALMANAC)
    desk.page("The ninth of March", [dict(kind="paragraph", text="The day Casimir didn’t come back. The boat did."),
                                     dict(kind="list", text="The page is missing from the almanac."), dict(kind="list", text="Aldo says he was at the lock, and says it twice."),
                                     dict(kind="link", text="Perpetua", fields=dict(id=aunt))], ALMANAC)
    desk.page("The clocks", [dict(kind="paragraph", text="All nine are eleven minutes slow. Perpetua does it herself, every Sunday."),
                             dict(kind="paragraph", text="Has it to do with the tide bell?")], ALMANAC)
    chat.talk(desk, ALMANAC, "Who is who on Hallin", almanac.TALK, minutes=AWAY * 24 * 60)


def alex(desk):
    settings = desk.ask("me/intelligence")
    # Until the owner turns it on in part C, no note asks a model by itself.
    desk.ask("me/intelligence", dict(revision=settings["revision"], settings={**settings["settings"], "keepNotes": False, "askAboutChapters": False}), method="PATCH")
    finished(desk)
    desk.read(HIDDEN, 1, days=AWAY + 4, minutes=10)
    desk.ask(f"me/books/{desk.books[HIDDEN]}/intelligence", dict(revision=0, private=True), method="PUT")
    gate(desk)
    bees(desk)
    desk.read(STAIR, 3, days=AWAY + 1)
    chat.prepare(desk, STAIR)
    main_book(desk)
    # "Test me" makes its questions from the book itself, so there is nothing to prepare but a place far enough in.
    for title in (LANTERN, ALMANAC):
        asked = desk.ask(f"books/{desk.books[title]}/test-me")["questions"]
        if len(asked) < 2:
            raise RuntimeError(f"Test me found {len(asked)} questions in {title}")


def blair(desk):
    desk.read(LOW, 2, days=1)
    first = words.chapters_of_night(1, 5)[0][1][0].split(".")[0]
    desk.note(LOW, first, "Blair’s own note.", 1)
    desk.page("Blair’s own page", [dict(kind="paragraph", text="Only Blair can see this.")], LOW)
    chat.talk(desk, LOW, "Blair’s own question", (("Is the ferry late in every chapter?", "It is late in the first one, and nobody on the quay seems to mind."),), minutes=24 * 60)


def joined(site, admin, desk):
    """Says that the almanac and its recording are one book. Without an ISBN only an administrator can."""
    def alike():
        return next((one for one in site.ask("admin/works/matches", admin)["suggestions"] if {one["a"]["title"], one["b"]["title"]} == {ALMANAC}), None)
    pair = site.until(f"saw that there are two of {ALMANAC}", alike)
    site.ask("admin/works/decisions", admin, dict(same=True, a=pair["a"]["work"], b=pair["b"]["work"]))
    desk.find({ALMANAC})


def numbered(desk):
    """Gives the recordings their numbers in the series, as the Details page does. Their files say them too, but builds before
    290 don't read that."""
    for title, book in desk.books.items():
        if title.startswith(SERIES) and desk.numbers[title] is None:
            desk.ask(f"books/{book}/details/number", dict(value=int(title[-1])), method="PUT")


def plugin(site, admin, desks, name, directory, readers_at):
    """Gets a plugin from the shelf the release brings along and shows it one folder."""
    offered = next(one for one in site.ask("admin/marketplace", admin)["items"] if one["id"] == name)
    site.ask(f"admin/marketplace/{name}/get", admin, dict(version=offered["version"], permissions=offered["permissions"], allow=True))
    site.until(f"started {name}", lambda: any(one["id"] == name for one in site.ask("admin/plugins", admin)["plugins"]))
    site.ask(f"admin/plugins/{name}/folders", admin, dict(directory=directory))
    wanted = [one.id for one in desks]

    def given():
        """Until the server knows the plugin's folder it answers this with 200 and keeps nobody."""
        sources = site.ask(f"admin/{readers_at}/sources/{name}/readers", admin, dict(readers=wanted), method="PUT")["sources"]
        return any(one["id"] == name and set(wanted) <= set(one["readers"]) for one in sources)
    site.until(f"offered {directory} to the readers", given)


def music(site, admin, desks):
    plugin(site, admin, desks, MUSIC, "Music", "music")
    desk = desks[0]
    items = site.until("found the music", lambda: desk.ask(f"me/music/{MUSIC}/items?view=playlists").get("items"))
    recording = next(one["id"] for one in desk.ask("me/audiobooks")["audiobooks"] if one["title"] == f"{SERIES} 1")
    for book in (desk.books[LANTERN], recording):
        desk.ask(f"me/books/{book}/music", dict(on=True, set="music", source=MUSIC, item=items[0]["id"]), method="PUT")


def films(site, admin, desks):
    plugin(site, admin, desks, FILMS, "Films", "video")

    def measured():
        works = desks[0].ask("me/video")["works"]
        seasons = desks[0].ask(f"me/video/works/{works[0]['work']}")["seasons"] if works else []
        return [one for season in seasons for one in season["episodes"] if one.get("durationMs")][1:]
    site.until(f"measured both episodes of {SHOW}", measured)


def ai_requests(site):
    """How often anything asked an AI: everything the server writes down about it."""
    return sum(row[0] for rows in site.steps([(f"SELECT COUNT(*) FROM {table}", ()) for table in ("ai_task", "ai_operation")]) for row in rows)


def fill(site, admin, made, say):
    """[made] holds books, recordings, Music and Films. The server has an administrator and nothing else."""
    if site.ask("admin/libraries", admin)["libraries"]:
        raise place.Refused("the server has a library already. Only a new one is filled.")
    say("Adding the books, the recordings and Blair…")
    libraries(site, admin, made)
    desks = [Desk(site, admin), Desk(site, invite(site, admin, BLAIR, BLAIR)[0])]
    for desk in desks:
        desk.find({LANTERN, STAIR, BEES, LAMPS, HIDDEN, LOW, ALMANAC})
    wanted = {ALMANAC, *(f"{SERIES} {n}" for n in (1, 2)), *([LONG] if (made / "recordings" / LONG).is_dir() else [])}
    site.until("listed the recordings", lambda: wanted <= {one["title"] for one in desks[0].ask("me/audiobooks")["audiobooks"]})
    joined(site, admin, desks[0])
    numbered(desks[0])
    say("Preparing what Alex and Blair have read, noted and asked…")
    alex(desks[0])
    blair(desks[1])
    say("Adding the music and the films…")
    for name in ("Music", "Films"):
        site.put_shared(made / name, name)
    music(site, admin, desks)
    films(site, admin, desks)
    if asked := ai_requests(site):
        raise RuntimeError(f"something asked an AI {asked} times")
    say(f"Nothing has asked an AI. For Explain: {ALMANAC}, chapter 3, “{almanac.OPEN} …”. The reason comes in chapter 8, Alex stands in chapter {almanac.STANDS[0] + 1}.")
