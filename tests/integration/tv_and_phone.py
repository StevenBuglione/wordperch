"""A reader's phone and TV against a real server: how fast each sees the other, and who may see or ask what (#111)."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import json
from concurrent.futures import ThreadPoolExecutor
from statistics import median
from time import monotonic, sleep

from flutter_folder_library import FIXTURE, reader, upload
from flutter_independent_accounts import standalone

ROUNDS = 40
# What a person may wait between a press on one screen and the change on the other. The usual round must keep it. Each
# press is saved to disk on its way, so a machine whose disk is busy with other work holds up single rounds.
SOON = 0.5
CHAPTER = "chapter-1.xhtml"


class Tv:
    """A paired TV that shows one book, as TvLink in the app does."""

    def __init__(self, wp, phone, name, edition, book):
        self.wp, self.name, self.after = wp, name, None
        offer, _ = wp.request("pairings", body={"name": name, "apiMajor": 2}, status=201)
        code = {"code": offer["code"]}
        found, _ = wp.request("pairings/review", body=code, session=phone)
        wp.request(f"pairings/{found['id']}/approve", body=code, session=phone, status=204)
        _, self.session = wp.request(f"pairings/{offer['id']}/exchange", body={"proof": offer["proof"]})
        self.state = {
            "mode": "listen", "bookId": book, "editionId": edition, "title": "The Glass Harbor",
            "chapter": "Chapter 1, The Quay", "section": 0, "href": CHAPTER, "offset": 0, "playing": False,
            "speed": 100, "slowest": 50, "fastest": 300, "saved": True, "bookmarked": False,
            "can": ["open", "settle", "back", "forward", "speed", "mode", "place"],
        }  # fmt: skip

    def tells(self, **change):
        self.state |= change
        self.wp.request("display/state", method="PUT", body=self.state, session=self.session, status=204)

    def waits(self, seconds=15, status=200):
        after = f"&after={self.after}" if self.after else ""
        path = f"display/commands?wait={seconds}{after}"
        reply, _ = self.wp.request(path, session=self.session, status=status, timeout=30)
        if status != 200:
            return None
        if reply["commands"]:
            self.after = reply["commands"][-1]["id"]
        return [command["action"] for command in reply["commands"]]


class Phone:
    def __init__(self, wp, session):
        self.wp, self.session, self.version = wp, session, None

    def sees(self, seconds=0):
        after = f"&after={self.version}" if self.version else ""
        reply, _ = self.wp.request(f"devices/now?wait={seconds}{after}", session=self.session, timeout=40)
        self.version = reply["version"]
        return {tv["device"]: tv for tv in reply["devices"]}

    def asks(self, tv, action, status=202):
        path = f"devices/{tv['deviceId']}/commands"
        self.wp.request(path, body={"action": action}, session=self.session, status=status)


def shelved(wp, invite, owner):
    alex = reader(wp, "Alex", invite)
    made = {"name": "Family", "provider": "managed", "location": "Books"}
    libraries, _ = wp.request("admin/libraries", session=owner, body=made, status=201)
    folder = "admin/libraries/" + libraries["libraries"][0]["id"]
    upload(wp, owner, "harbor.epub", FIXTURE["epub"]("urn:example:harbor", "The Glass Harbor", "Other Fixture Author"))
    inbox, _ = wp.request("admin/libraries/inbox", session=owner)
    wp.request(folder + "/file", session=owner, body={k: inbox[0][k] for k in ("name", "stamp")})
    wp.request(folder + "/scan", session=owner, body={})
    book = wp.request("books", session=alex)[0]["books"][0]["id"]
    edition = wp.request(f"books/{book}/prepare", body={}, session=alex)[0]["editionId"]
    return alex, book, edition


def summary(name, took):
    line = {
        "median_ms": round(median(took) * 1000, 1),
        "nine_of_ten_ms": round(sorted(took)[len(took) * 9 // 10] * 1000, 1),
        "slowest_ms": round(max(took) * 1000, 1),
        "rounds": len(took),
    }
    print(f"{name}: {json.dumps(line)}")
    assert line["median_ms"] < SOON * 1000, f"{name}: {line}"


def delays(pool, phone, tv):
    """Listening first, then Focus, then turning pages: the order in which people use the TV."""
    shown = phone.sees()[tv.name]
    asked = {
        "listen": ["play", "pause", "back", "forward", "speed:125", "mode:focus"],
        "focus": ["play", "pause", "back", "forward", "speed:350", "mode:listen"],
        "pages": ["next", "previous"],
    }
    for mode, actions in asked.items():
        tv.tells(mode=mode, playing=None if mode == "pages" else False)
        phone.sees()
        there, back, whole = [], [], []
        for turn in range(ROUNDS):
            action = actions[turn % len(actions)]

            def carried_out(turn=turn):
                got = tv.waits()
                heard = monotonic()
                tv.tells(offset=turn + 1)
                return got, heard

            def seen(turn=turn):
                while True:
                    now = phone.sees(25)[tv.name]
                    if now.get("offset") == turn + 1:
                        return monotonic()

            answer, view = pool.submit(carried_out), pool.submit(seen)
            sleep(0.03)
            pressed = monotonic()
            phone.asks(shown, action)
            got, heard = answer.result(30)
            assert got == [action], (action, got)
            there.append(heard - pressed)
            whole.append(view.result(30) - pressed)
            back.append(whole[-1] - there[-1])
        summary(f"{mode}: phone to TV", there)
        summary(f"{mode}: TV to phone", back)
        summary(f"{mode}: press to the phone showing it done", whole)


def places(wp, alex, tv, edition):
    """One rule: a save must know the newest place. So nothing old overwrites it, and going back on purpose counts."""
    own, theirs = f"editions/{edition}/progress", f"display/editions/{edition}/progress"
    me = wp.request("me", session=alex)[0]["id"]

    def save(path, session, offset, match, key, status=200):
        rule = {"If-Match": match} if match else {"If-None-Match": "*"}
        headers = {"WordPerch-Reader": me, "Idempotency-Key": f"tv-and-phone-{key}-operation", **rule}
        body = {"href": CHAPTER, "offset": offset}
        return wp.request(
            path, method="PUT", session=session, body=body, extra_headers=headers, status=status
        )[0]

    def at(path, session):
        place, headers = wp.request(path, session=session, binary=True)
        return json.loads(place), headers["ETag"]

    save(own, alex, 5, None, "first")
    place, known = at(theirs, tv.session)
    assert place["offset"] == 5, place
    save(theirs, tv.session, 30, known, "tv-reads-on")
    place, newest = at(own, alex)
    assert place["offset"] == 30, place
    save(own, alex, 6, known, "phone-was-offline", status=(409, 412))
    assert at(own, alex)[0]["offset"] == 30
    save(own, alex, 3, newest, "back-on-purpose")
    assert at(theirs, tv.session)[0]["offset"] == 3
    print("The newest real place wins, whichever screen it comes from")


def late(phone, tv):
    tv.tells(mode="pages", playing=None)
    shown = phone.sees()[tv.name]
    phone.asks(shown, "next")
    sleep(5)
    assert tv.waits(0) == [], "a page turned long after it was asked for"
    phone.asks(shown, "next")
    assert tv.waits(1) == ["next"]
    assert tv.waits(0) == [], "a page turned twice"
    phone.asks(shown, "size:up", status=409)
    phone.asks(shown, "text:search-1:harbor", status=409)
    print("A late page turn is dropped, and a TV is only asked for what it can do")


def strangers(wp, owner, phone, tv, other):
    code = wp.invite("Blair", owner=owner)
    blair = Phone(wp, reader(wp, "Blair", code))
    shown = phone.sees()
    assert set(shown) == {tv.name, other.name}, shown
    assert shown[tv.name]["deviceId"] != shown[other.name]["deviceId"]
    assert blair.sees() == {}
    blair.asks(shown[tv.name], "pause", status=404)
    wp.request(f"devices/{shown[tv.name]['deviceId']}/now", session=blair.session, status=404)
    wp.request("devices/now", session=tv.session, status=401)
    wp.request("display/commands", session=phone.session, status=401)
    phone.asks(shown[other.name], "forward")
    assert other.waits(1) == ["forward"]
    assert tv.waits(0) == [], "the wrong TV was asked"
    print("Two TVs are told apart, and another reader's phone sees neither")


def removed(pool, wp, phone, tv, other):
    shown = phone.sees()
    waiting = pool.submit(tv.waits, 15, 401)
    sleep(0.3)
    asked = monotonic()
    wp.request(f"devices/{shown[tv.name]['deviceId']}", method="DELETE", session=phone.session, status=204)
    waiting.result(20)
    took = monotonic() - asked
    assert took < 2, f"the removed TV was signed out after {took:.1f}s"
    wp.request("display/commands", session=tv.session, status=401)
    wp.request("display/state", method="PUT", body=tv.state, session=tv.session, status=401)
    assert set(phone.sees()) == {other.name}
    print(f"A removed TV is signed out after {took * 1000:.0f} ms")


def main():
    with standalone() as (wp, invite, owner, _), ThreadPoolExecutor(4) as pool:
        alex, book, edition = shelved(wp, invite, owner)
        phone = Phone(wp, alex)
        tv = Tv(wp, alex, "Living room", edition, book)
        other = Tv(wp, alex, "Bedroom", edition, book)
        tv.tells()
        other.tells()
        delays(pool, phone, tv)
        places(wp, alex, tv, edition)
        late(phone, tv)
        other.tells()
        strangers(wp, owner, phone, tv, other)
        removed(pool, wp, phone, tv, other)


if __name__ == "__main__":
    main()
