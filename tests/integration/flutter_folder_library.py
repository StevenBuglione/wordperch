"""Exercise standalone accounts and the built-in library on disposable storage."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import os
import runpy
from hashlib import sha256
from urllib.request import Request

from flutter_independent_accounts import enter, standalone
from flutter_reader import accessible, administration, click, focus_field
from kavita_contract import OPEN
from browser import expect, sync_playwright
from wording import WORDS, pattern

FIXTURE = runpy.run_path(
    str(Path(__file__).resolve().parents[1] / "fixtures/generate.py")
)


def reader(wp, username, invitation):
    credentials = {"username": username, "password": "Reading from the northern shore."}
    wp.request("auth/enroll", body=dict(**credentials, invitation=invitation))
    return wp.request("auth/wordperch", body=credentials)[1]


def upload(wp, owner, name, data):
    req = Request(
        wp.origin + "/api/v2/admin/libraries/inbox?name=" + name,
        data=data,
        headers={
            "Origin": wp.origin,
            "Cookie": owner,
            "Content-Type": "application/octet-stream",
        },
    )
    with OPEN(req, timeout=10) as response:
        assert response.code == 200


def check(wp, invite, owner, state):
    alice = reader(wp, "Alex", invite)
    data = FIXTURE["epub"](
        "urn:example:harbor",
        "The Glass Harbor",
        "Other Fixture Author",
        cover=FIXTURE["fixture_cover"](),
    )
    libraries, _ = wp.request(
        "admin/libraries",
        session=owner,
        body={"name": "Family", "provider": "managed", "location": "Books"},
        status=201,
    )
    family = libraries["libraries"][0]["id"]
    folder = "admin/libraries/" + family
    assert wp.request("me", session=alice)[0].get("libraryAvailable", True)
    upload(wp, owner, "harbor.epub", data)
    inbox, _ = wp.request("admin/libraries/inbox", session=owner)
    assert len(inbox) == 1
    assert not wp.request(folder + "/entries", session=owner)[0]
    wp.request(
        folder + "/file",
        session=owner,
        body={k: inbox[0][k] for k in ("name", "stamp")},
    )
    report, _ = wp.request(folder + "/scan", session=owner, body={})
    assert report["found"] == 1
    assert wp.request(folder + "/scan", session=owner, body={})[0]["unchanged"] == 1
    rows, _ = wp.request(folder + "/entries", session=owner)
    assert rows[0]["metadata"]["title"] == "The Glass Harbor"
    cards, _ = wp.request("books", session=alice)
    assert cards["counts"]["all"] == 1
    assert wp.request("me/shelves", session=alice)[0]["libraries"] == [
        {"id": family, "name": "Family"}
    ]
    book = cards["books"][0]["id"]
    prepared, _ = wp.request("books/" + book + "/prepare", body={}, session=alice)
    assert prepared["sourceSha256"] == sha256(data).hexdigest()
    publication = "editions/" + prepared["editionId"] + "/publication"
    assert wp.request(publication, session=alice)[0]["title"] == "The Glass Harbor"
    assert wp.request("books/" + book + "/cover", session=alice, binary=True)[0]
    profile = wp.request("me", session=alice)[0]
    progress = publication.removesuffix("publication") + "progress"
    wp.request(
        progress,
        method="PUT",
        session=alice,
        body={"href": "chapter-1.xhtml", "offset": 5},
        extra_headers={
            "WordPerch-Reader": profile["id"],
            "Idempotency-Key": "test-progress-operation-key",
            "If-None-Match": "*",
        },
    )
    books = state / "library-files" / "Books"
    (books / "harbor.epub").rename(books / "renamed.epub")
    wp.request(folder + "/scan", session=owner, body={})
    assert wp.request("books", session=alice)[0]["books"][0]["id"] == book
    assert wp.request(progress, session=alice)[0]["offset"] == 5
    shelf = books.parent / "Shelf"
    shelf.mkdir()
    (shelf / "novel.epub").write_bytes(
        FIXTURE["epub"]("urn:test:other", "Night Crossing", "Second Reader")
    )
    shelf.chmod(0o555)
    libraries, _ = wp.request(
        "admin/libraries",
        session=owner,
        body={"name": "Shelf", "provider": "folder", "location": "Shelf"},
        status=201,
    )
    other = libraries["libraries"][-1]["id"]
    wp.request("admin/libraries/" + other + "/scan", session=owner, body={})
    assert len(wp.request("books", session=alice)[0]["books"]) == 2
    invitation = wp.request(
        "admin/account-invitations", session=owner, body={"username": "Blair"}
    )[0]["code"]
    bob = reader(wp, "Blair", invitation)
    principal = wp.request("me", session=bob)[0]["id"]
    permissions = "admin/readers/" + principal + "/permissions"
    wp.request(progress, session=bob, status=204)
    page, _ = wp.request(
        permissions, session=owner, method="PUT", body={"libraries": [other]}
    )
    assert {row["id"] for row in page["libraries"]} == {family, other}
    assert [b["title"] for b in wp.request("books", session=bob)[0]["books"]] == [
        "Night Crossing"
    ]
    wp.request(progress, session=bob, status=404)
    wp.request("books/" + book + "/cover", session=bob, status=404)
    wp.request("books/" + book + "/prepare", session=bob, body={}, status=404)
    assert wp.request(progress, session=alice)[0]["offset"] == 5
    print(
        "Standalone inbox, scan, edition, cover, permissions, rename and two-reader progress passed"
    )


def row(page, name):
    """A row by its first words. Its size or number of books follows."""
    return page.get_by_role("button", name=pattern(name + " ", whole=False))


def browser_import(wp, owner, browser):
    page = browser.new_page(viewport={"width": 1194, "height": 834})
    page.set_default_timeout(16000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)[:110]))
    name, value = owner.split("=", 1)
    page.context.add_cookies(
        [{"url": wp.origin, "name": name, "value": value, "httpOnly": True}]
    )
    page.goto(wp.origin + "/reader/")
    accessible(page)
    click(page, WORDS.setupPhoneLater)
    administration(page)
    click(page, WORDS.adminPlaceLibraries)
    page.get_by_role("button", name=WORDS.ownerLibraryOwn).click()
    for label in [WORDS.clientLibraryName, WORDS.notesExportFolderName]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), "Family")
    click(page, WORDS.adminAddLibrary)
    click(page, WORDS.ownerLibraryWaiting)
    data = FIXTURE["epub"](
        "urn:folder:1",
        "A Cloudless Night",
        "Paul Page",
        cover=FIXTURE["fixture_cover"](),
    )
    transfer = page.evaluate_handle(
        """bytes => {
        const transfer = new DataTransfer();
        transfer.items.add(new File([new Uint8Array(bytes)],'Cloud.epub',{type:'application/epub+zip'}));
        return transfer;
    }""",
        list(data),
    )
    with page.expect_response(
        lambda r: (
            r.url.startswith(wp.origin + "/api/v2/admin/libraries/inbox?name=")
            and r.request.method == "POST"
        )
    ) as response:
        page.dispatch_event("body", "drop", {"dataTransfer": transfer})
    assert response.value.ok
    waiting = row(page, "Cloud.epub")
    waiting.click()
    click(page, "Family")
    expect(waiting).to_have_count(0)
    click(page, WORDS.commonBack)
    row(page, "Family").click()
    click(page, WORDS.ownerLibraryCorrect)
    row(page, "A Cloudless Night").click()
    title = page.get_by_role("textbox", name=WORDS.librarySortTitle, exact=True)
    focus_field(page, title)
    page.keyboard.press("Control+a")
    page.keyboard.insert_text("An evening sky")
    with page.expect_response(
        lambda r: "/entries/" in r.url and r.request.method == "PUT"
    ) as updated:
        click(page, WORDS.commonSave)
    assert updated.value.ok, (updated.value.status, updated.value.request.post_data)
    expect(row(page, "An evening sky")).to_be_visible()
    assert not errors, errors
    page.close()
    print("Compiled web owner flow with browser drop, review and correction passed")


def read_on_phone(wp, invitation, browser):
    session = reader(wp, "Alex", invitation)
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.set_default_timeout(16000)
    failures = []

    def watch(response):
        if "/api/v2/" in response.url and response.status >= 400:
            failures.append(
                (response.status, response.url.split("/api/v2/")[-1].split("?")[0])
            )

    page.on("response", watch)
    name, value = session.split("=", 1)
    page.context.add_cookies(
        [{"url": wp.origin, "name": name, "value": value, "httpOnly": True}]
    )
    page.goto(wp.origin + "/reader/")
    accessible(page)
    click(page, WORDS.libraryStart)
    expect(
        page.get_by_role("button", name="An evening sky", exact=True)
    ).to_be_visible()
    click(page, WORDS.libraryStart)
    expect(page.get_by_role("button", name=WORDS.clientCloseBook, exact=True)).to_be_visible()
    expect(page.get_by_text("The bell rang.", exact=False).first).to_be_visible()
    click(page, WORDS.clientCloseBook)
    expect(page.get_by_role("button", name=WORDS.libraryLibrary, exact=True)).to_be_visible()
    assert not failures, failures
    page.close()
    print("Compiled web reader opened the corrected local book at 402 × 874")


def formats(wp, owner, state):
    destination = state / "library-files" / "Family"
    examples = Path(__file__).resolve().parents[1] / "fixtures"
    books = [
        "ebooks/orchard.kepub.epub",
        "ebooks/lighthouse.fb2",
        "pdf/text.pdf",
        "comics/sky-harbor-1.cbz",
        "comics/sky-harbor-2.cb7",
        "comics/lantern-alley-1.cbr",
    ]
    for book in books:
        path = examples / book
        (destination / path.name).write_bytes(path.read_bytes())
    key = wp.request("admin/libraries", session=owner)[0]["libraries"][0]["id"]
    endpoint = "admin/libraries/" + key
    report = wp.request(endpoint + "/scan", session=owner, body={})[0]
    rows = wp.request(endpoint + "/entries", session=owner)[0]
    found = {item["path"] for item in rows}
    assert all(Path(book).name in found for book in books), (found, report)
    assert (
        next(item for item in rows if item["path"] == "Cloud.epub")["metadata"]["title"]
        == "An evening sky"
    )
    print("EPUB, KEPUB, FB2, PDF, CBZ, CB7 and CBR scan passed")


if __name__ == "__main__":
    with standalone() as context:
        check(*context)
    with standalone() as (wp, invitation, owner, state), sync_playwright() as pw:
        with pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN")
        ) as browser:
            browser_import(wp, owner, browser)
            read_on_phone(wp, invitation, browser)
        formats(wp, owner, state)
