"""Stump's published HTTP and GraphQL APIs with disposable data and accounts."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import json
import secrets
import sqlite3
import subprocess
from contextlib import closing, contextmanager
from datetime import UTC, datetime, timedelta
from hashlib import sha256
from io import BytesIO
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from urllib.error import URLError
from urllib.parse import urlsplit
from urllib.request import Request
from zipfile import ZIP_STORED, ZipFile

from flutter_folder_library import FIXTURE, reader, upload
from flutter_independent_accounts import standalone
from kavita_contract import OPEN, routed_kavita
from unified_library import add, annotate, link, notes, upstream
from wasm_library import install

IMAGE = "aaronleopold/stump@sha256:d38249b714af1863f2f9b2c8a8bafd8361aadd4516693b97f9cdfe3172ea5d19"
PLUGIN = Path(__file__).resolve().parents[2] / "plugins/shelf/wordperch-stump.wasm"
TITLES = ["Autumn", "Spring", "Summer", "Winter"]


def large_book(data):
    archive = BytesIO(data)
    with (
        ZipFile(archive, "a", compression=ZIP_STORED) as package,
        package.open("appendix.bin", "w") as output,
    ):
        for _ in range(24):
            output.write(bytes(1024 * 1024))
    return archive.getvalue()


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True, timeout=90).strip()


class Stump:
    def __init__(self, container):
        self.container = container
        addr = docker("port", container, "10801/tcp")
        assert addr.startswith("127.0.0.1:")
        self.origin = "http://" + addr

    def request(self, path, data, token=None):
        headers = {
            "Content-Type": "application/json",
            "User-Agent": "WordPerch isolated contract",
        }
        if token:
            headers["Authorization"] = "Bearer " + token
        req = Request(
            self.origin + "/api/" + path,
            data=json.dumps(data).encode(),
            headers=headers,
        )
        with OPEN(req, timeout=15) as response:
            return json.load(response)

    def ask(self, query, token=None, **variables):
        data = self.request(
            "graphql", {"query": query, "variables": variables}, token or self.owner
        )
        assert not data.get("errors"), [
            error.get("message", "")[:90] for error in data["errors"]
        ]
        return data["data"]

    def create(self, name, permissions=None):
        user = {"username": name, "password": secrets.token_urlsafe(32) + "-1!a"}
        if permissions is None:
            self.request("v2/auth/register", user)
        else:
            self.ask(
                "mutation($input:CreateUserInput!){createUser(input:$input){id}}",
                input={**user, "permissions": permissions},
            )
        return self.request(
            "v2/auth/login?generate_token=true&create_session=false", user
        )["accessToken"]

    def key(self, token, ttl=None):
        params = {"name": secrets.token_hex(8), "permissions": {"inherit": "INHERIT"}}
        if ttl is not None:
            params["expiresAt"] = (
                datetime.now(UTC) + timedelta(seconds=ttl)
            ).isoformat()
        reply = self.ask(
            "mutation($input:ApikeyInput!){createApiKey(input:$input){secret apiKey{id}}}",
            token,
            input=params,
        )["createApiKey"]
        return reply["apiKey"]["id"], reply["secret"]

    def setup(self):
        deadline = monotonic() + 50
        while True:
            try:
                if self.request("v2/version", {})["semver"] == "0.1.16":
                    break
            except (ConnectionError, URLError):
                pass
            assert monotonic() < deadline, "Stump startup or version failure"
            sleep(0.4)
        self.owner = self.create("Fixture")
        self.ask(
            'mutation{createLibrary(input:{name:"Seasons",path:"/library",scanAfterPersist:true}){id}}'
        )
        while True:
            media = self.ask(
                "{media(pagination:{none:{unpaginated:true}}){nodes{id name}}}"
            )["media"]["nodes"]
            if len(media) == len(TITLES):
                break
            assert monotonic() < deadline, "Stump scan failure"
            sleep(0.5)
        print("Stump 0.1.16 scanned four synthetic EPUBs")


@contextmanager
def source():
    with TemporaryDirectory() as directory:
        for title in TITLES:
            data = FIXTURE["epub"](
                "urn:book:" + title,
                title,
                title + " Writer",
                cover=FIXTURE["fixture_cover"](),
            )
            folder = Path(directory) / title
            folder.mkdir()
            if title == "Autumn":
                data = large_book(data)
                original = data
            (folder / (title + ".epub")).write_bytes(data)
        container = docker(
            "run",
            "--detach",
            "--rm",
            "--label",
            "wordperch.fixture=library-contract",
            "--publish",
            "127.0.0.1::10801",
            "--mount",
            f"type=bind,source={directory},target=/library,readonly",
            "--memory=1g",
            "--cpus=2",
            IMAGE,
        )
        try:
            service = Stump(container)
            service.setup()
            yield service, original
        finally:
            docker("stop", "-t", "3", container)


def connect(wp, owner, service, origin):
    install(wp, owner, PLUGIN.read_bytes())
    wp.request(
        "admin/plugins/wordperch-stump/approve",
        session=owner,
        body={"permissions": ["library:provide"]},
    )
    body = {
        "provider": "wasm:wordperch-stump",
        "name": "Seasons",
        "location": origin,
        "credential": service.key(service.owner)[1],
        "readerAccounts": True,
    }
    rows = wp.request("admin/libraries", session=owner, body=body, status=201)[0][
        "libraries"
    ]
    return next(row["id"] for row in rows if row["name"] == "Seasons")


def books(wp, reader, titles):
    deadline = monotonic() + 15
    while True:
        first, cards = wp.indexed_books(reader)
        rows = {r["title"]: r["id"] for r in cards}
        if set(rows) == set(titles):
            if len(titles) > 1:
                assert first["nextCursor"] and len(first["books"]) == 1
            return rows
        assert monotonic() < deadline, (rows, titles)
        sleep(0.3)


def check(wp, owner, invitation, service, data, origin, replace, state):
    source_id = connect(wp, owner, service, origin)
    alice = reader(wp, "Alex", invitation)
    user = service.create("Alex", ["ACCESS_API_KEYS", "DOWNLOAD_FILE"])
    key_id, secret = service.key(user)
    link(wp, alice, source_id, secret)
    rows = books(wp, alice, TITLES)
    book = rows["Autumn"]
    path = "books/" + book
    print("All series visible")
    assert wp.request(path + "/cover", session=alice, binary=True)[0]
    opened = wp.request(path + "/prepare", session=alice, body={})[0]
    assert opened["sourceSha256"] == sha256(data).hexdigest()
    progress = annotate(wp, alice, book, "My season", opened["editionId"])
    assert wp.request(progress, session=alice)[0]["offset"] == 35
    print("Cover, large stream, notes and progress passed")

    assert len(wp.request("search?query=Autumn", session=alice)[0]["books"]) == 1
    invitation = wp.request(
        "admin/account-invitations", session=owner, body={"username": "Blair"}
    )[0]["code"]
    blair = reader(wp, "Blair", invitation)
    limited = service.create("Blair", ["ACCESS_API_KEYS"])
    link(wp, blair, source_id, service.key(limited)[1])
    books(wp, blair, TITLES)
    wp.request(path + "/prepare", session=blair, body={}, status=403)
    print("Download restrictions survive cache reuse")
    replace(0)
    wp.request("books", session=alice, status=503)
    replace(urlsplit(service.origin).port)
    assert books(wp, alice, TITLES) == rows
    service.ask("mutation($id:Int!){deleteApiKey(id:$id){id}}", user, id=key_id)
    wp.request("books", session=alice, status=401)
    wp.request("me", session=alice)
    assert books(wp, blair, TITLES) == rows
    _, renew = service.key(user, ttl=4)
    link(wp, alice, source_id, renew)
    books(wp, alice, TITLES)
    sleep(4.5)
    wp.request("books", session=alice, status=401)
    wp.request("me", session=alice)
    link(wp, alice, source_id, service.key(user)[1])
    assert books(wp, alice, TITLES) == rows
    assert notes(wp, alice, book) == {"My season"}
    print("Outage, revocation, expiry, isolation and relinking passed")
    with upstream("Archive") as archive:
        archive.epub = data
        link(wp, alice, add(wp, owner, archive))
        other = books(wp, alice, [*TITLES, "Archive"])["Archive"]
        response = wp.request("books/" + other + "/prepare", session=alice, body={})[0]
        assert response["editionId"] == opened["editionId"]
        assert books(wp, alice, TITLES)["Autumn"] == book
        libraries = wp.request(
            "admin/libraries",
            session=owner,
            body={"name": "Family", "provider": "managed", "location": "Books"},
            status=201,
        )[0]
        family = next(r["id"] for r in libraries["libraries"] if r["name"] == "Family")
        folder = "admin/libraries/" + family
        upload(wp, owner, "Autumn.epub", data)
        item = wp.request("admin/libraries/inbox", session=owner)[0][0]
        wp.request(
            folder + "/file",
            session=owner,
            body={k: item[k] for k in ("name", "stamp")},
        )
        wp.request(folder + "/scan", session=owner, body={})
        listing = wp.indexed_books(alice)[1]
        for card in listing:
            if card["title"] == "Autumn" and card["id"] != book:
                wp.request("books/" + card["id"] + "/prepare", session=alice, body={})
        with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db:
            count = db.execute(
                "select count(distinct c.connection_id) from library_copy c join library_copy_edition e on e.copy_id=c.id where e.edition_id=?",
                (opened["editionId"],),
            ).fetchone()[0]
            assert count == 3, count
        assert len(wp.indexed_books(alice)[1]) == 4
        assert wp.request(progress, session=alice)[0]["offset"] == 35
        print("Native, Stump and Kavita copies share one edition")


if __name__ == "__main__":
    with (
        source() as (service, data),
        routed_kavita(service, True) as (origin, replace),
        standalone(page_size=1) as (wp, invitation, owner, state),
    ):
        check(wp, owner, invitation, service, data, origin, replace, state)
