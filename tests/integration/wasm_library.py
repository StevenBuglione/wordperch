"""Component lifecycle through the production server with two disposable libraries."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import base64
import json
from contextlib import contextmanager
from hashlib import sha256
from http.server import ThreadingHTTPServer
from threading import Thread
from urllib.request import Request

from flutter_folder_library import FIXTURE, reader
from flutter_independent_accounts import standalone
from intelligence_demo import PNG, ComparisonBooks
from kavita_contract import OPEN
from unified_library import add, annotate, books, link, notes, upstream

ID = "hello-library-contract"
PLUGIN = Path(__file__).resolve().parents[2] / "plugins/samples" / ID / (ID + ".wasm")
CREATED = "2026-01-02T00:00:00Z"


class Library(ComparisonBooks):
    def do_GET(self):
        path = self.path.removeprefix("/library/v1/")
        key = self.headers.get("X-Api-Key")
        if key not in ("synthetic-admin", "synthetic-reader", "synthetic-restricted"):
            self.send_error(401)
            return
        assert key not in self.path
        self.server.calls.append((path, key))
        if path == "file/3":
            self.send_response(200)
            self.send_header("Content-Length", str(len(self.server.epub)))
            self.end_headers()
            self.wfile.write(self.server.epub)
            return
        book = {
            "id": "3",
            "title": "Orchard",
            "number": 1,
            "pages": 4,
            "words": 50,
            "language": "en",
        }
        series = {
            "id": "2",
            "section": "1",
            "name": "Orchard",
            "revision": "1",
            "ageRating": 12,
            "createdAt": CREATED,
            "author": {"id": "1", "name": "Orchard Writer"},
            "books": [book],
        }
        account = {
            "id": "4" if key != "synthetic-restricted" else "5",
            "name": "Sam",
            "createdAt": CREATED,
            "canDownload": key != "synthetic-restricted",
            "administrator": key == "synthetic-admin",
        }
        if self.server.restricted and key == "synthetic-restricted":
            account["ageLimit"] = 1
        data = {
            "installation": {"id": "example", "version": "1.2.3"},
            "account": account,
            "sections": [{"id": "1", "name": "Harvest"}],
            "series": [series],
            "position/3": {"pagesRead": 0},
            "cover/2": {"type": "image/png", "bytes": base64.b64encode(PNG).decode()},
            "collections": [],
        }
        if path not in data:
            self.send_error(404)
            return
        self.send_json(data[path])


@contextmanager
def example():
    with ThreadingHTTPServer(("127.0.0.1", 0), Library) as server:
        server.epub = FIXTURE["epub"]("urn:book:orchard", "Orchard", "Orchard Writer")
        server.calls = []
        server.restricted = False
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield server
        finally:
            server.shutdown()


def install(wp, owner, data):
    wp.request("admin/plugin-developer", method="PUT", session=owner, body={"on": True})
    req = Request(
        wp.origin + "/api/v2/admin/plugins",
        data=data,
        headers={
            "Origin": wp.origin,
            "Cookie": owner,
            "Content-Type": "application/wasm",
        },
    )
    with OPEN(req, timeout=30) as response:
        assert response.code == 201
        return json.load(response)


def check(wp, invite, owner, state, service, other):
    def toggle(action):
        params = {"permissions": ["library:provide"]} if action == "approve" else {}
        return wp.request(f"admin/plugins/{ID}/{action}", session=owner, body=params)[0]

    def libraries():
        return wp.request("admin/libraries", session=owner)[0]

    def offered():
        return "wasm:" + ID in (row["id"] for row in libraries()["kinds"])

    data = PLUGIN.read_bytes()
    install(wp, owner, data)
    assert not offered()
    toggle("approve")
    assert offered(), libraries()
    body = {
        "provider": "wasm:" + ID,
        "name": "Harvest",
        "location": f"http://127.0.0.1:{service.server_port}",
        "credential": "synthetic-admin",
        "readerAccounts": True,
    }
    rows = wp.request("admin/libraries", session=owner, body=body, status=201)[0][
        "libraries"
    ]
    source = rows[0]["id"]
    first = add(wp, owner, other)
    alice = reader(wp, "Alex", invite)
    link(wp, alice, source)
    link(wp, alice, first)
    rows = books(wp, alice, ["Orchard", other.name])
    book = rows["Orchard"]
    path = "books/" + book
    assert wp.request(path + "/cover", session=alice, binary=True)[0] == PNG
    opened = wp.request(path + "/prepare", session=alice, body={})[0]
    assert opened["sourceSha256"] == sha256(service.epub).hexdigest()
    progress = annotate(wp, alice, book, "My orchard", opened["editionId"])
    assert ("file/3", "synthetic-reader") in service.calls
    assert ("position/3", "synthetic-reader") in service.calls
    assert all(
        key != "synthetic-admin" or op in ("account", "installation")
        for op, key in service.calls
    )
    print("Approved component supplies catalog, cover, progress and streamed content")
    invitation = wp.request(
        "admin/account-invitations", session=owner, body={"username": "Blair"}
    )[0]["code"]
    limited = reader(wp, "Blair", invitation)
    link(wp, limited, source, "synthetic-restricted")
    assert books(wp, limited, ["Orchard"])["Orchard"] == book
    wp.request(path + "/prepare", session=limited, body={}, status=403)
    assert ("file/3", "synthetic-restricted") not in service.calls
    service.restricted = True
    books(wp, limited, [])
    wp.request(path + "/cover", session=limited, binary=True, status=404)
    wp.request(path + "/prepare", session=limited, body={}, status=404)
    print("Download and age restrictions enforced on the cached copy")
    toggle("disable")
    assert not offered()
    books(wp, alice, [other.name])
    count = len(service.calls)
    kept = wp.request(path + "/prepare", session=alice, body={})[0]
    assert kept["editionId"] == opened["editionId"], "a saved copy opens without the plugin"
    wp.request(path + "/prepare", session=limited, body={}, status=(403, 404, 503))
    assert len(service.calls) == count, "a plugin that is off is never asked"
    toggle("enable")
    assert books(wp, alice, rows.keys()) == rows
    for version in [data + b"\x00\x04\x03v02", data]:
        installed = install(wp, owner, version)
        assert not offered(), installed
        books(wp, alice, [other.name])
        toggle("approve")
        assert books(wp, alice, rows.keys()) == rows
        assert notes(wp, alice, book) == {"My orchard"}
        assert wp.request(progress, session=alice)[0]["offset"] == 35
    print("Disable, re-enable, version change, rollback and continued reading passed")


if __name__ == "__main__":
    with example() as service, upstream("Tide") as other, standalone() as site:
        check(*site, service, other)
