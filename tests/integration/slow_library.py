"""What a reader is told while a library takes 4 seconds for each answer (#363)."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
from time import monotonic, sleep

from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from unified_library import add, link, upstream

EACH_ANSWER = 4
# The app gives up on a request after 30 seconds.
APP_PATIENCE = 30
# A library known to be silent holds a page up for a second at most (#388).
BESIDE_A_SILENT_ONE = 2.5


def look(wp, session, path):
    begun = monotonic()
    page = wp.request(path, session=session, timeout=APP_PATIENCE)[0]
    print(
        f"{path}: {monotonic() - begun:.1f}s",
        page.get("arriving"),
        page.get("syncing"),
        len(page["books"]),
    )
    return page


def held_up(wp, session, path):
    begun = monotonic()
    page = look(wp, session, path)
    return page, monotonic() - begun


def titles(page):
    return {book["title"] for book in page["books"]}


def until_shown(wp, session, path, title, patience):
    """Looks as the open page does. An empty answer always says why it's empty."""
    begun, told = monotonic(), []
    while True:
        page = look(wp, session, path)
        if title in titles(page):
            return told, page
        told.append(page.get("arriving"))
        assert told[-1], f"{path} was empty and gave no reason"
        assert monotonic() - begun < patience, told
        sleep(1)


def settled(wp, session, path, patience=40):
    begun = monotonic()
    while (page := look(wp, session, path)).get("arriving"):
        assert monotonic() - begun < patience, page
        sleep(1)
    return page


def linked(wp, invite, owner, library):
    session = reader(wp, "Alex", invite)
    source = add(wp, owner, library)
    library.wait = EACH_ANSWER
    link(wp, session, source)
    return session


def one_library(library, wp, invite, owner, _state):
    session = linked(wp, invite, owner, library)
    for path in ("home", "books"):
        page = look(wp, session, path)
        assert titles(page) == {library.name}, page
    assert titles(settled(wp, session, "books")) == {library.name}
    print("The only library's books show at the first look")


def beside_an_empty_library(library, wp, invite, owner, _state):
    empty = {"name": "Family", "provider": "managed", "location": "Books"}
    wp.request("admin/libraries", session=owner, body=empty, status=201)
    session = linked(wp, invite, owner, library)
    told, _ = until_shown(wp, session, "books", library.name, 60)
    assert told and set(told) == {"loading"}, told
    for path in ("home", "books"):
        page = settled(wp, session, path)
        assert titles(page) == {library.name} and "arriving" not in page, page
    print("A library beside an empty one says it's loading, then its books show")


def not_answering(library, wp, invite, owner, _state):
    empty = {"name": "Family", "provider": "managed", "location": "Books"}
    wp.request("admin/libraries", session=owner, body=empty, status=201)
    session = linked(wp, invite, owner, library)
    # Longer than the server waits for one answer.
    library.wait = 12
    for path in ("home", "books"):
        page = look(wp, session, path)
        assert not page["books"] and page["arriving"] == "slow", page
        assert page["arrivingFrom"] == [library.name], page
    library.wait = EACH_ANSWER
    # The server asked again long before the 120 seconds it used to wait.
    until_shown(wp, session, "books", library.name, 60)
    page = settled(wp, session, "home")
    assert titles(page) == {library.name}, page
    print("A library that doesn't answer says so, and its books show once it does")


def silent_after_its_first_sync(library, wp, invite, owner, _state):
    empty = {"name": "Family", "provider": "managed", "location": "Books"}
    wp.request("admin/libraries", session=owner, body=empty, status=201)
    session = reader(wp, "Alex", invite)
    link(wp, session, add(wp, owner, library))
    until_shown(wp, session, "books", library.name, 30)
    settled(wp, session, "books")
    library.wait = 12
    for path in ("home", "books"):
        page = look(wp, session, path)
        assert page["books"] or page["arriving"] in ("loading", "slow"), page
    # The server gives up on the library after 10 seconds, in the background.
    sleep(10)
    for path in ("home", "books") * 4:
        page, took = held_up(wp, session, path)
        assert page["arriving"] == "slow", page
        assert took < BESIDE_A_SILENT_ONE, (path, took)
        sleep(1)
    library.wait = 0
    until_shown(wp, session, "books", library.name, 30)
    print("A library that stops answering is called slow, never empty")


def one_of_two_silent(library, wp, invite, owner, _state):
    with upstream("South") as other:
        session = reader(wp, "Alex", invite)
        link(wp, session, add(wp, owner, other))
        north = add(wp, owner, library)
        link(wp, session, north)
        library.wait = 12
        for path in ("home", "books"):
            told, page = until_shown(wp, session, path, other.name, 40)
            assert set(told) <= {"loading", "slow"}, told
        while page["arriving"] == "loading":
            page = look(wp, session, "books")
        for path in ("home", "books"):
            page = look(wp, session, path)
            assert titles(page) == {other.name}, page
            assert page["arriving"] == "slow", page
            assert page["arrivingFrom"] == [library.name], page
        for path in ("home", "books") * 6:
            page, took = held_up(wp, session, path)
            assert titles(page) == {other.name}, page
            assert took < BESIDE_A_SILENT_ONE, (path, took)
            sleep(1)
        library.wait = EACH_ANSWER
        until_shown(wp, session, "books", library.name, 60)
        for path in ("home", "books"):
            page = settled(wp, session, path)
            assert titles(page) == {library.name, other.name}, page
            assert "arrivingFrom" not in page, page
    print("One silent library is named, and the other's books still show")


if __name__ == "__main__":
    for case in (
        one_library,
        beside_an_empty_library,
        not_answering,
        silent_after_its_first_sync,
        one_of_two_silent,
    ):
        with standalone() as context, upstream("North") as source:
            case(source, *context)
