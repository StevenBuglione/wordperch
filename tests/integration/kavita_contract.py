"""Test a new, disposable stock Kavita container through its public HTTP API."""
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from contextlib import closing, contextmanager, suppress
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import runpy
import shutil
import sqlite3
import socket
import ssl
from pathlib import Path
from secrets import token_urlsafe
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread
from time import monotonic, sleep
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

sys.path.insert(0, str(Path(__file__).resolve().parent))
from servers import installed_server, server_kind  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests/fixtures"
PIN = json.loads((FIXTURES / "kavita-image.json").read_text())
IMAGE = PIN["repository"] + "@" + PIN["indexDigest"]


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


OPEN = build_opener(ProxyHandler({}), NoRedirects()).open


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True).strip()


class Kavita:
    def __init__(self, port, base_path=""):
        self.origin = f"http://127.0.0.1:{port}{base_path}"

    def call(self, path, *, method=None, body=None, auth=None, key=None, status=200, query=None, binary=False):
        headers = {"Accept": "application/json"}
        if auth:
            headers["Authorization"] = f"Bearer {auth}"
        if key:
            headers["x-api-key"] = key
        if body is not None:
            headers["Content-Type"] = "application/json"
        route = self.origin + "/api/" + path
        if query:
            route += "?" + urlencode(query)
        request = Request(route, method=method, headers=headers,
                          data=json.dumps(body).encode() if body is not None else None)
        try:
            response = OPEN(request, timeout=10)
        except HTTPError as error:
            response = error
        with response:
            if response.code not in ((status,) if isinstance(status, int) else status):
                raise AssertionError(f"{request.get_method()} /api/{path}: HTTP {response.code}, expected {status}")
            data = response.read()
            if binary:
                return response.code, data
            if data and response.headers.get_content_type() == "application/json":
                return json.loads(data)
            return data.decode()

    def wait(self):
        until = monotonic() + 90
        while monotonic() < until:
            try:
                self.call("Account", status=401)
                return
            except (URLError, ConnectionError, TimeoutError):
                sleep(0.5)
        raise RuntimeError("Stock Kavita did not start within 90 seconds")


def library(api, auth, name):
    return api.call("Library/create", auth=auth, body={
        "id": 0, "name": name, "type": 2, "folders": [f"/books/{name}"],
        "folderWatching": False, "includeInDashboard": True, "includeInSearch": True,
        "manageCollections": False, "manageReadingLists": False, "allowScrobbling": False,
        "allowMetadataMatching": False, "enableMetadata": True, "removePrefixForSortName": False,
        "inheritWebLinksFromFirstChapter": False, "fileGroupTypes": [2], "excludePatterns": [],
        "metadataProvider": 2,
    })["id"]


def create_reader(api, admin, name, libraries, can_download):
    email = f"{name}@wordperch.test"
    roles = ["Login", "Download"] if can_download else ["Login"]
    invitation = api.call("Account/invite", auth=admin, body={
        "email": email, "libraries": libraries, "roles": roles,
        "ageRestriction": {"ageRating": -1, "includeUnknowns": True},
    })
    # Use the stock confirmation mechanism. Extract only the token from the generated link.
    token = parse_qs(urlsplit(invitation["emailLink"]).query)["token"][0]
    response = api.call("Account/confirm-email", body={
        "email": email, "token": token, "username": name, "password": "Wp!Password-9-" + token_urlsafe(24),
    })
    key = api.call("Account/create-auth-key", auth=response["token"], body={"name": "WordPerch integration", "keyLength": 32})["key"]
    return response["id"], key, response["token"]


def series(api, *, key=None, auth=None, page=1, size=100):
    return api.call("Series/v2", key=key, auth=auth, query={"PageNumber": page, "PageSize": size},
                    body={"statements": [], "entityType": 0})


def wait_for_catalog(api, auth, libraries):
    until = monotonic() + 90
    while monotonic() < until:
        rows = series(api, auth=auth)
        if {row["libraryId"] for row in rows} == set(libraries):
            return rows
        sleep(0.5)
    raise RuntimeError("Stock Kavita did not scan all fixture libraries within 90 seconds")


def create_libraries(api, admin):
    library_specs = json.loads((FIXTURES / "library.json").read_text())
    libraries = {}
    for entry in library_specs["libraries"]:
        name = entry["name"]
        libraries[name] = library(api, admin, name)
        # Creating a library during an active stock scan can defer it for three hours.
        wait_for_catalog(api, admin, libraries.values())
        until = monotonic() + 20
        while api.call("Server/is-task-running", auth=admin, query={"methodName": "ScanLibrary"}):
            if monotonic() >= until:
                raise RuntimeError("Kavita did not release the scan slot")
            sleep(0.25)
        sleep(0.65)
    return libraries


def acquire(api, rows, key):
    items = []
    for row in rows:
        volumes = api.call("Series/volumes", key=key, query={"seriesId": row["id"]})
        for volume in volumes:
            for chapter in volume["chapters"]:
                item = {"chapterId": chapter["id"], "volumeId": volume["id"],
                        "seriesId": row["id"], "libraryId": row["libraryId"]}
                _, data = api.call("Download/chapter", key=key, query={"chapterId": chapter["id"]}, binary=True)
                items.append((item, sha256(data).hexdigest()))
    return items


def opt_out_statistics(api, owner):
    settings = api.call("Settings", auth=owner)
    assert isinstance(settings["allowStatCollection"], bool)
    updated = api.call("Settings", auth=owner, body={**settings, "allowStatCollection": False})
    assert updated["allowStatCollection"] is False
    assert api.call("Settings", auth=owner)["allowStatCollection"] is False


def exercise(api, directory, *, wordperch=False, same_origin_replacement=False, private_ca=False):
    api.wait()
    admin = api.call("Account/register", body={
        "username": "fixtureadmin", "email": "admin@wordperch.test", "password": "Wp!Admin-9-" + token_urlsafe(24),
    })["token"]
    admin_key = api.call("Account/create-auth-key", auth=admin, body={"name": "Installation identity probe", "keyLength": 32})["key"]
    install = api.call("Server/server-info-slim", key=admin_key)
    assert isinstance(install["installId"], str) and install["installId"].strip()
    assert api.call("Server/server-info-slim", auth=admin)["installId"] == install["installId"]
    libraries = create_libraries(api, admin)
    alice, alice_key, alice_token = create_reader(api, admin, "alice", [libraries["Shared"], libraries["Alice Private"]], True)
    bob, bob_key, _ = create_reader(api, admin, "bob", [libraries["Shared"], libraries["Bob Private"]], True)
    viewer, viewer_key, _ = create_reader(api, admin, "viewer", [libraries["Shared"]], False)
    assert len({alice, bob, viewer}) == 3
    labels = {value: name for name, value in libraries.items()}
    accounts = [("alice", alice, alice_key, {"Shared", "Alice Private"}),
                ("bob", bob, bob_key, {"Shared", "Bob Private"}),
                ("viewer", viewer, viewer_key, {"Shared"})]
    by_name = {}
    for name, user_id, key, allowed in accounts:
        account = api.call("Account", key=key)
        assert account["id"] == user_id
        assert isinstance(account["createdUtc"], str) and not account["createdUtc"].startswith("0001-")
        assert account["kavitaVersion"].lstrip("v") == PIN["serverVersion"]
        grant = api.call("Library/libraries", key=key)
        assert {entry["name"] for entry in grant} == allowed
        rows = series(api, key=key)
        assert {labels[row["libraryId"]] for row in rows} == allowed, name
        if len(rows) > 1:
            assert series(api, key=key, size=1)[0]["id"] != series(api, key=key, page=2, size=1)[0]["id"]
        by_name[name] = rows
    api.call("Account", key="invalid-" + token_urlsafe(24), status=401)
    api.call("Server/server-info-slim", key=alice_key, status=403)

    expected = json.loads((directory / "sha256.json").read_text())
    original = expected["library/Shared/Harbor/Harbor.epub"]
    collision = expected["library/Alice Private/Harbor Other/Harbor Other.epub"]
    crossing = expected["library/Bob Private/Night Crossing/Night Crossing.epub"]
    alice_items = acquire(api, by_name["alice"], alice_key)
    bob_items = acquire(api, by_name["bob"], bob_key)
    assert {digest for _, digest in alice_items} == {original, collision}
    assert {digest for _, digest in bob_items} == {original, crossing}
    shared = next(item for item, digest in alice_items if digest == original)
    private = next(item for item, digest in alice_items if digest == collision)
    assert shared in [item for item, digest in bob_items if digest == original]

    for key, item in ((viewer_key, shared), (bob_key, private)):
        api.call("Download/chapter", key=key, query={"chapterId": item["chapterId"]}, status=(401, 403, 404), binary=True)
    assert api.call("Image/chapter-cover", key=bob_key, query={"chapterId": private["chapterId"]},
                    status=(401, 403, 404), binary=True)[0] in (401, 403, 404)
    _, private_cover = api.call("Image/series-cover", key=alice_key, query={"seriesId": private["seriesId"]}, binary=True)
    assert len(private_cover) > 64

    progress_query = {"chapterId": shared["chapterId"]}
    progress = api.call("Reader/get-progress", key=alice_key, query=progress_query)
    assert progress["pageNum"] == 0
    markers = []
    for page in (1, 2, 1):
        api.call("Reader/progress", key=alice_key, body={**shared, "pageNum": page})
        markers.append(api.call("Reader/get-progress", key=alice_key, query=progress_query)["pageNum"])
    assert markers == [1, 2, 1]
    assert api.call("Reader/get-progress", key=bob_key, query=progress_query)["pageNum"] == 0
    if wordperch:
        ca_file, tls = create_private_ca(directory) if private_ca else (None, None)
        with routed_kavita(api, same_origin_replacement or private_ca, tls) as (origin, replace):
            verify_wordperch(api, origin, replace if same_origin_replacement else None, directory,
                             alice_key, bob_key, viewer_key, alice_token, admin,
                             libraries["Bob Private"], libraries["Shared"], private_cover, ca_file)
    return {
        "wordperchShelfVerified": wordperch,
        "kavita": PIN["serverVersion"], "sourceRevision": PIN["sourceRevision"],
        "durableInstallationIdVisibleToAdministrator": True, "readerCreatedUtcPresent": True,
        "sameOriginReplacementVerified": same_origin_replacement,
        "privateCaVerified": private_ca,
        "image": IMAGE, "scopedAccounts": [item[0] for item in accounts],
        "separateIdentityAndLibraryGrants": True, "invalidKeyRejected": True,
        "acquisitionDigests": {"alice": sorted(set(d for _, d in alice_items)), "bob": sorted(set(d for _, d in bob_items))},
        "viewerDownloadDenied": True, "bobPrivateDownloadAndCoverDenied": True,
        "rawProgressReadback": markers, "bobProgressAfterAliceWrites": 0,
    }


study_prompt_probe = None


def record_wire(method, url, status, headers, data):
    """Append a JSON reply to WORDPERCH_WIRE_LOG, when set, for apps/flutter/tool/wire_check.dart."""
    log = os.environ.get("WORDPERCH_WIRE_LOG")
    if not log or not (headers.get("Content-Type") or "").startswith("application/json"):
        return
    try:
        body = json.loads(data) if data else None
    except ValueError:
        return
    with open(log, "a", encoding="utf-8") as out:
        out.write(json.dumps({"method": method, "path": urlsplit(url).path, "status": status, "body": body}) + "\n")


PASSPHRASE = "Nine quiet lamps along the quay."


def before_accounts(database, name):
    """Turns a reader into one from before WordPerch accounts, signed in only through Kavita. Every session they have
    stays open, as an earlier server left it."""
    with closing(sqlite3.connect(database, timeout=20)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name=?", (name,)).fetchone()
        db.execute("DELETE FROM account_session WHERE verifier IN (SELECT verifier FROM reader_session WHERE reader_id=?)",
                   (reader,))
        assert db.execute("DELETE FROM reader_account WHERE principal_id=?", (reader,)).rowcount == 1
    return reader


class WordPerch(Kavita):
    owner = None

    def __init__(self, port):
        super().__init__(port)
        self.origin += "/private"

    def request(self, path, *, body=None, session=None, status=200, method=None, extra_headers=None, binary=False, timeout=15):
        request = Request(self.origin + "/api/v2/" + path,
                          method=method, data=json.dumps(body).encode() if body is not None else None,
                          headers={"Origin": self.origin.removesuffix("/private"), "Content-Type": "application/json",
                                   **({"Cookie": session} if session else {}), **(extra_headers or {})})
        try:
            response = OPEN(request, timeout=timeout)
        except HTTPError as error:
            response = error
        with response:
            if response.code not in ((status,) if isinstance(status, int) else status):
                with suppress(ValueError, AttributeError):
                    print("Fixture failure code", json.loads(response.read()).get("code"))
                raise AssertionError(f"WordPerch {request.get_method()} /api/v2/{path}: HTTP {response.code}, expected {status}")
            data = response.read()
            record_wire(request.get_method(), request.full_url, response.code, response.headers, data)
            if binary:
                return data, response.headers
            cookie = (response.headers.get("Set-Cookie") or "").split(";", 1)[0]
            if path == "setup/claim" and cookie:
                self.owner = cookie
            return (json.loads(data) if data else None), cookie

    def invite(self, username, *, owner=None, reader=None):
        """The admin's one-time code for a new reader, or for the reader with the ID [reader]."""
        body = {"username": username, **({"readerId": reader} if reader else {})}
        return self.request("admin/account-invitations", body=body, session=owner or self.owner)[0]["code"]

    def enroll(self, username, code, *, password=PASSPHRASE, **kwargs):
        """Makes a WordPerch account with a code. Returns its recovery code and session."""
        body = {"username": username, "password": password, "invitation": code}
        return self.request("auth/enroll", body=body, **kwargs)

    def connect(self, session, key, **kwargs):
        """Connects the signed-in reader's own Kavita account."""
        return self.request("me/credentials/library/kavita", method="PUT", body={"secret": key}, session=session, **kwargs)[0]

    def join(self, username, key=None, *, owner=None, **kwargs):
        """Invites a reader, makes their account and connects their Kavita account. Returns their profile and session."""
        _, cookie = self.enroll(username, self.invite(username, owner=owner), **kwargs)
        linked = self.connect(cookie, key or "synthetic-" + username)
        assert linked["state"] == "linked", linked
        return self.request("me", session=cookie)[0], cookie

    def sign_in(self, username="reader", **kwargs):
        """Signs in to an account [join] made. Returns the profile and a session of its own."""
        return self.request("auth/wordperch", body={"username": username, "password": PASSPHRASE}, **kwargs)

    def pair(self, session, name="Fixture TV"):
        """Pairs a TV with the signed-in reader. Returns the TV's session."""
        state, _ = self.request("pairings", body={"name": name}, status=201)
        self.request("pairings/" + state["id"] + "/approve", body={"code": state["code"]}, session=session, status=204)
        return self.request("pairings/" + state["id"] + "/exchange", body={"proof": state["proof"]})[1]

    def add_plugin(self, plugin, session):
        items = self.request("admin/marketplace", session=session)[0]["items"]
        item = next(item for item in items if item["id"] == plugin)
        if item["state"] != "INSTALLED":
            body = {"version": item["version"], "permissions": item["permissions"]}
            item, _ = self.request(f"admin/marketplace/{plugin}/get", body=body, session=session, status=202)
        assert item["state"] == "INSTALLED", item

    def indexed_books(self, session, shelf="books"):
        # The initial live list and the indexed shelf have separate sort orders and cursors.
        deadline = monotonic() + 30
        while True:
            initial, _ = self.request(shelf, session=session)
            if initial.get("counts") is not None:
                break
            assert monotonic() < deadline, "The reader catalog did not finish indexing"
            sleep(0.25)
        cards = list(initial["books"])
        cursor = initial["nextCursor"]
        while cursor is not None:
            page, _ = self.request(shelf + "?" + urlencode({"cursor": cursor}), session=session)
            cards.extend(page["books"])
            cursor = page["nextCursor"]
            assert len(cards) <= initial["counts"]["all"]
        return initial, cards


def verify_sync_transition(wp, database, reader_id, cookies):
    # A Kavita series can contain several books. Compare the indexed book counts before and after.
    counts = wp.request("books", session=cookies["alice"])[0]["counts"]
    assert counts["all"] > 1
    # Keep the completed fixture's freshness timestamp so the background job stays idle.
    # A zero series count selects the live Kavita listing until the local index becomes ready.
    # A transaction context does not close SQLite. Release every handle before
    # restarting the service so we cannot keep the previous WAL mapping alive.
    with closing(sqlite3.connect(database)) as db, db:
        total, done = db.execute(
            "SELECT series_total, series_done FROM catalog_sync WHERE principal_id=?", (reader_id,)
        ).fetchone()
        assert total > 0
        db.execute("UPDATE catalog_sync SET series_total=0, series_done=0 WHERE principal_id=?", (reader_id,))
        db.commit()
        try:
            live, _ = wp.request("books", session=cookies["alice"])
            assert live["nextCursor"] and live.get("counts") is None
        finally:
            db.execute("UPDATE catalog_sync SET series_total=?, series_done=? WHERE principal_id=?", (total, done, reader_id))
    path = "books?" + urlencode({"cursor": live["nextCursor"]})
    page, _ = wp.request(path, session=cookies["alice"])
    assert page.get("counts") is None and len(page["books"]) == 1
    assert page["books"][0]["id"] != live["books"][0]["id"]
    wp.request(path, session=cookies["bob"], status=422)
    wp.request(path + "&query=Harbor", session=cookies["alice"], status=422)
    assert wp.request("books", session=cookies["alice"])[0]["counts"] == counts


def create_private_ca(directory):
    openssl = os.environ.get("OPENSSL_BIN") or shutil.which("openssl")
    if openssl is None:
        raise RuntimeError("Install OpenSSL or set OPENSSL_BIN for the private CA fixture.")
    private = directory / "tls"
    private.mkdir(mode=0o700)

    def run(*args):
        subprocess.run([openssl, *args], cwd=private, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True, timeout=15)

    run("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=WordPerch Fixture CA",
        "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign,cRLSign",
        "-keyout", "ca.key", "-out", "ca.pem")
    run("req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=localhost",
        "-keyout", "server.key", "-out", "server.csr")
    (private / "extensions").write_text(
        "basicConstraints=critical,CA:FALSE\nsubjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\n"
    )
    run("x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
        "-days", "1", "-extfile", "extensions", "-out", "server.pem")
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(private / "server.pem", private / "server.key")
    return private / "ca.pem", tls


@contextmanager
def routed_kavita(original, enabled, tls=None):
    if not enabled:
        yield original.origin, None
        return
    original_url = urlsplit(original.origin)
    target_port = original_url.port

    class Relay(BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def forward(self):
            if not target_port:
                self.send_error(503)
                return
            body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            forwarded = {name: value for name, value in self.headers.items()
                         if name.lower() in ("x-api-key", "content-type", "accept", "authorization")}
            upstream = HTTPConnection("127.0.0.1", target_port, timeout=10)
            try:
                upstream.request(self.command, self.path, body=body or None, headers=forwarded)
                reply = upstream.getresponse()
                data = reply.read()
                self.send_response(reply.status)
                for name, value in reply.getheaders():
                    if name.lower() in ("content-type", "pagination"):
                        self.send_header(name, value)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
            finally:
                upstream.close()

        do_GET = do_POST = forward

    def replace(port):
        nonlocal target_port
        target_port = int(port)

    with ThreadingHTTPServer(("127.0.0.1", 0), Relay) as server:
        if tls is not None:
            server.socket = tls.wrap_socket(server.socket, server_side=True)
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            origin = f"http://127.0.0.1:{server.server_port}"
            if tls is not None:
                origin = f"https://localhost:{server.server_port}"
            yield origin + original_url.path, replace
        finally:
            server.shutdown()
            worker.join()


def reader_distribution():
    web = ROOT / "apps/flutter/build/reader"
    runpy.run_path(str(ROOT / "apps/flutter/tool/offline_shell.py"))["verify"](web)
    return web


def verify_wordperch(api, origin, replace, directory, alice_key, bob_key, viewer_key, alice_token, admin,
                     bob_library, shared_library, private_cover, ca_file):
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    wp = WordPerch(port)
    env = {
        **os.environ,
        "WORDPERCH_STATE_DIR": str(directory / "wp-state"),
        "WORDPERCH_ASSETS_DIR": str(directory / "wp-assets"),
        "WORDPERCH_KEY_FILE": str(directory / "wp-key.tink"),
        "WORDPERCH_KAVITA_URL": "",
        "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
        "WORDPERCH_CATALOG_PAGE_SIZE": "1",
        "WORDPERCH_BASE_PATH": "/private",
        "WORDPERCH_WEB_DIR": str(reader_distribution()),
        "WORDPERCH_PLUGINS_DIR": str(directory / "wp-plugins"),
        "WORDPERCH_SHELF_DIR": str(Path(__file__).resolve().parents[2] / "plugins/shelf"),
        "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
        "WORDPERCH_PORT": str(port),
        "WORDPERCH_LOCAL_PORT": str(port),
        "WORDPERCH_PUBLIC_ORIGIN": "",
        "WORDPERCH_KAVITA_CA_FILE": str(ca_file) if ca_file else "",
    }
    # The server WORDPERCH_TEST_SERVER names (#270).
    executable = installed_server(env)
    subprocess.run([str(executable), "admin", "init-key"], check=True, env=env)
    code = subprocess.check_output([str(executable), "admin", "claim"], text=True, env=env).strip()
    def launch():
        return subprocess.Popen([str(executable)], env=env, stderr=subprocess.DEVNULL)

    def wait_for_server(process):
        until = monotonic() + 20
        while monotonic() < until:
            try:
                wp.request("setup/status")
                return
            except (URLError, ConnectionError, TimeoutError):
                if process.poll() is not None:
                    raise RuntimeError("The WordPerch test service exited before readiness")
                sleep(0.2)
        raise RuntimeError("The WordPerch test service did not start")

    with launch() as initial_process:
        process = initial_process
        try:
            wait_for_server(process)
            config = {"origin": origin, "authKey": alice_key}
            wp.request("admin/library", body=config, status=403)
            if ca_file:
                _, trial_owner = wp.request("setup/claim", body={"code": code, "name": "Independent owner"}, status=201)
                wp.add_plugin("wordperch-kavita", trial_owner)
                mismatch, _ = wp.request("admin/library", body={**config, "origin": origin.replace("localhost", "127.0.0.1")},
                                         session=trial_owner, status=503)
                assert mismatch["code"] == "upstream_tls_error", mismatch
                bundle = ca_file.read_bytes()
                try:
                    ca_file.write_bytes(b"invalid fixture CA")
                    invalid, _ = wp.request("admin/library", body=config, session=trial_owner, status=503)
                    assert invalid["code"] == "invalid_kavita_ca"
                finally:
                    ca_file.write_bytes(bundle)
                code = subprocess.check_output([str(executable), "admin", "recover"], text=True, env=env).strip()
            _, initial_owner = wp.request("setup/claim", body={"code": code, "name": "Independent owner"}, status=201)
            wp.add_plugin("wordperch-kavita", initial_owner)
            wp.request("admin/library", body=config, session=initial_owner)
            joined, _ = wp.join("alice", alice_key, owner=initial_owner)
            recovery = subprocess.check_output([str(executable), "admin", "recover"], text=True, env=env).strip()
            _, owner_cookie = wp.request("setup/claim", body={"code": recovery, "name": "Independent owner"}, status=201)
            wp.request("admin/library", body={**config, "authKey": "invalid-verification-key"}, session=owner_cookie, status=401)
            settings, _ = wp.request("admin/library", body=config, session=owner_cookie)
            assert settings["configured"] and settings["version"].lstrip("v") == PIN["serverVersion"]
            assert wp.request("capabilities")[0]["libraryConfigured"]
            assert wp.request("capabilities?displayMajor=2")[0]["displayMajor"] == 2
            assert wp.request("capabilities?displayMajor=3", status=426)[0]["code"] == "display_client_incompatible"
            assert wp.request("pairings", body={"name": "Unsupported fixture", "apiMajor": 3}, status=426)[0]["code"] == "display_client_incompatible"
            wp.request("admin/library", body={**config, "origin": origin + "/other"}, session=owner_cookie, status=409)
            wp.request("books", status=401)
            profiles, cookies = {}, {}
            profiles["alice"], cookies["alice"] = wp.sign_in("alice")
            assert profiles["alice"]["id"] == joined["id"]
            invitation_path = "admin/account-invitations"
            wp.request(invitation_path, body={"username": "bob"}, status=403)
            wp.request(invitation_path, body={"username": "bob"}, session=cookies["alice"], status=403)
            wp.request(invitation_path, body={"username": "bob"}, session=owner_cookie,
                       extra_headers={"Origin": "https://other.example.test"}, status=403)
            # A Kavita key opens nothing, for a reader here or for anyone else.
            for key in (alice_key, bob_key):
                outdated, cookie = wp.request("auth/kavita", body={"key": key}, status=410)
                assert outdated["code"] == "not_in_this_app" and not cookie
            bob_invite = wp.invite("bob", owner=owner_cookie)
            wrong_account, _ = wp.enroll("viewer", bob_invite, status=403)
            assert wrong_account["code"] == "invitation_invalid_or_expired"
            _, cookies["bob"] = wp.enroll("bob", bob_invite)
            wp.enroll("bob", bob_invite, status=403)
            assert wp.request("books", session=cookies["bob"], status=409)[0]["code"] == "no_library"
            refused = wp.connect(cookies["bob"], "synthetic-wrong-key", status=422)
            assert refused["code"] == "invalid_credential"
            taken = wp.connect(cookies["bob"], alice_key, status=409)
            assert taken["code"] == "library_account_in_use"
            wp.connect(cookies["bob"], bob_key)
            viewer_invite = wp.invite("viewer", owner=owner_cookie)
            with ThreadPoolExecutor(max_workers=2) as workers:
                outcomes = list(workers.map(lambda _: wp.enroll("viewer", viewer_invite, status=(200, 403)), range(2)))
            [cookies["viewer"]] = [cookie for _, cookie in outcomes if cookie]
            assert [value["code"] for value, cookie in outcomes if not cookie] == ["invitation_invalid_or_expired"]
            wp.connect(cookies["viewer"], viewer_key)
            for reader in ("bob", "viewer"):
                profiles[reader], _ = wp.request("me", session=cookies[reader])
            for reader, profile in profiles.items():
                assert profile["name"] == reader
                assert cookies[reader].startswith("wordperch-reader=")
            wp.request("reader/capabilities", status=401)
            wp.request("reader/capabilities", session=owner_cookie, status=401)
            state = wp.request("pairings", body={"name": "Fixture TV"}, status=201)[0]
            review_path = "pairings/review"
            exchange = "pairings/" + state["id"] + "/exchange"
            approve = "pairings/" + state["id"] + "/approve"
            wp.request(review_path, body={"code": state["code"]}, session=owner_cookie, status=401)
            wp.request(exchange, body={"proof": state["proof"]}, status=409)
            wp.request(exchange, body={"proof": token_urlsafe(32)}, status=404)
            wp.request(approve, body={"code": state["code"]}, session=cookies["alice"], status=204)
            first, lost_cookie = wp.request(exchange, body={"proof": state["proof"]})
            # The TV lost that answer and asks again: the same TV, with a new credential (#196).
            again, display_cookie = wp.request(exchange, body={"proof": state["proof"]})
            assert display_cookie.startswith("wordperch-display=") and again["id"] == first["id"] and display_cookie != lost_cookie
            wp.request("display", session=lost_cookie, status=401)
            wp.request("display", session=display_cookie)
            wp.request("display", session=display_cookie, method="DELETE", status=204)
            wp.request("display", session=display_cookie, status=401)
            # A TV that signed out can't come back through its pairing.
            wp.request(exchange, body={"proof": state["proof"]}, status=404)
            assert wp.request("reader/capabilities", session=cookies["alice"])[0] == {
                "canBrowse": True, "canRead": True, "reason": None,
            }
            assert wp.request("reader/capabilities", session=cookies["viewer"])[0] == {
                "canBrowse": True, "canRead": False, "reason": "download_denied",
            }
            assert len({profile["id"] for profile in profiles.values()}) == 3
            wp.request("admin/library", body=config, session=cookies["alice"], status=403)

            for reader, allowed in {
                "alice": {"Shared", "Alice Private"}, "bob": {"Shared", "Bob Private"}, "viewer": {"Shared"},
            }.items():
                shelf, books = wp.indexed_books(cookies[reader])
                assert set(shelf["libraries"]) == allowed
                assert {book["library"] for book in books} == allowed
                fields = {"id", "library", "title", "author", "authors", "progressPercent", "series", "seriesId", "number",
                          "year", "firstPublished", "status", "startedIn", "finishedAt", "words", "wordsLeft", "estimate",
                          "rating", "genres", "recording", "coverState"}
                assert all({"id", "library", "title"} <= set(book) <= fields for book in books), books
                assert len(books) == len({book["id"] for book in books}) == shelf["counts"]["all"]
            verify_sync_transition(wp, directory / "wp-state/wordperch.sqlite3", profiles["alice"]["id"], cookies)
            first_page, alice_books = wp.indexed_books(cookies["alice"])
            cursor = first_page["nextCursor"]
            assert cursor and isinstance(cursor, str)
            wp.request("books?" + urlencode({"cursor": cursor}), session=cookies["bob"], status=422)
            wp.request("books?" + urlencode({"query": "Harbor", "cursor": cursor}), session=cookies["alice"], status=422)
            wp.request("books?" + urlencode({"cursor": ("B" if cursor[0] != "B" else "A") + cursor[1:]}), session=cookies["alice"], status=422)
            private_id = next(book["id"] for book in alice_books if book["library"] == "Alice Private")
            wp.request("books/" + private_id, session=cookies["alice"])
            cover, headers = wp.request("books/" + private_id + "/cover", session=cookies["alice"], binary=True)
            assert cover == private_cover
            assert len(cover) > 64 and headers["Cache-Control"] == "no-store"
            assert headers.get_content_type() in ("image/png", "image/jpeg", "image/webp")
            wp.request("books/" + private_id, session=cookies["bob"], status=404)
            wp.request("books/" + private_id + "/cover", session=cookies["bob"], status=404)
            prepared, _ = wp.request("books/" + private_id + "/prepare", body={}, session=cookies["alice"])
            same, _ = wp.request("books/" + private_id + "/prepare", body={}, session=cookies["alice"])
            content_root = ROOT / "tests/fixtures"
            hashes = json.loads((content_root / "sha256.json").read_text())
            assert prepared["sourceSha256"] == hashes["library/Alice Private/Harbor Other/Harbor Other.epub"]
            publication_path = "editions/" + prepared["editionId"] + "/publication"
            publication, _ = wp.request(publication_path, session=cookies["alice"])
            assert publication["title"] == "The Glass Harbor" and publication["creators"] == ["Other Fixture Author"]
            assert publication["languages"] == ["en"]
            wp.request(publication_path, session=cookies["bob"], status=404)
            wp.request(publication_path, status=401)
            exported, export_headers = wp.request(publication_path + "/export", session=cookies["alice"], binary=True)
            assert json.loads(exported) == {
                "format": "wordperch-publication-v1", "sourceSha256": prepared["sourceSha256"],
                "textVersion": prepared["textVersion"], "publication": publication,
            }
            assert export_headers["Content-Disposition"] == "attachment; filename=wordperch-publication.json"
            wp.request(publication_path + "/export", session=cookies["bob"], status=404)
            wp.request(publication_path + "/export", status=401)
            assert prepared["editionId"] == same["editionId"]
            assert "resources" not in prepared
            wp.request("books/" + private_id + "/prepare", body={}, session=cookies["bob"], status=404)
            progress_path = "editions/" + prepared["editionId"] + "/progress"
            manifest_path = "editions/" + prepared["editionId"] + "/manifest"
            content_path = "editions/" + prepared["editionId"] + "/content"
            manifest, _ = wp.request(manifest_path, session=cookies["alice"])
            assert manifest["sourceSha256"] == prepared["sourceSha256"]
            assert manifest["textVersion"] == prepared["textVersion"]
            original, original_headers = wp.request(content_path, session=cookies["alice"], binary=True)
            assert sha256(original).hexdigest() == prepared["sourceSha256"]
            assert original_headers.get_content_type() == "application/epub+zip"
            assert original_headers["ETag"] == '"' + prepared["sourceSha256"] + '"'
            assert original_headers["Cache-Control"] == "no-store"
            partial, headers = wp.request(content_path, session=cookies["alice"], status=206, binary=True,
                                          extra_headers={"Range": "bytes=4-14", "If-Range": original_headers["ETag"]})
            assert partial == original[4:15] and headers["Content-Range"] == f"bytes 4-14/{len(original)}"
            full, _ = wp.request(content_path, session=cookies["alice"], binary=True,
                                 extra_headers={"Range": "bytes=4-14", "If-Range": '"obsolete"'})
            assert full == original
            _, unsatisfied = wp.request(content_path, session=cookies["alice"], status=416, binary=True,
                                        extra_headers={"Range": f"bytes={len(original)}-"})
            assert unsatisfied["Content-Range"] == f"bytes */{len(original)}"
            wp.request(content_path, session=cookies["bob"], status=404, extra_headers={"Range": "bytes=4-14"})
            cached = directory / "wp-assets" / "originals" / (prepared["sourceSha256"] + ".epub")
            with cached.open("r+b") as handle:
                first_byte = handle.read(1)
                handle.seek(0)
                handle.write(bytes([first_byte[0] ^ 1]))
            wp.request(content_path, session=cookies["alice"], status=409)
            recovered, _ = wp.request("books/" + private_id + "/prepare", body={}, session=cookies["alice"])
            assert recovered["editionId"] == prepared["editionId"]
            assert wp.request(content_path, session=cookies["alice"], binary=True)[0] == original
            assert [block["spineIndex"] for block in manifest["blocks"]] == [0, 1, 2]
            block_id = manifest["blocks"][0]["id"]
            block_path = "editions/" + prepared["editionId"] + "/blocks/" + block_id
            block, _ = wp.request(block_path, session=cookies["alice"])
            if study_prompt_probe is not None:
                study_prompt_probe(wp, prepared["editionId"], cookies["alice"], cookies["bob"], owner_cookie, alice_key)
            assert block["text"] == "A📖 red bird\n\nThe bell rang. Don’t turn."
            assert block["descriptor"]["end"] == 40
            assert manifest["blocks"][1]["end"] == 0
            assert sha256(block["text"].encode()).hexdigest() == block["descriptor"]["sha256"]
            wp.request(manifest_path, session=cookies["bob"], status=404)
            wp.request(block_path, session=cookies["bob"], status=404)
            wp.request(progress_path, session=cookies["bob"], status=404)
            wp.request(progress_path, session=cookies["alice"], status=204)
            def checkpoint(offset, *, operation=None, rev=None, status=200, principal=profiles["alice"]["id"],
                           path=progress_path, session=cookies["alice"]):
                headers = {"Idempotency-Key": operation or token_urlsafe(24)}
                if principal is not None:
                    headers["WordPerch-Reader"] = principal
                if rev is None:
                    headers["If-None-Match"] = "*"
                else:
                    headers["If-Match"] = f'"{rev}"'
                return wp.request(path, method="PUT", session=session, status=status,
                                  extra_headers=headers, body={"href": "chapter-1.xhtml", "offset": offset})[0]
            operation = token_urlsafe(24)
            checkpoint(4, status=428, principal=None)
            wrong_reader = checkpoint(4, status=403, principal=profiles["bob"]["id"])
            assert wrong_reader["code"] == "checkpoint_reader_changed"
            wp.request(progress_path, session=cookies["alice"], status=204)
            first = checkpoint(4, operation=operation)
            assert first["revision"] == 1 and first["offset"] == 4
            assert checkpoint(4, operation=operation) == first
            checkpoint(8, operation=operation, status=409)
            checkpoint(2, rev=1, status=422)
            assert checkpoint(8, rev=1)["revision"] == 2
            assert checkpoint(4, rev=1, status=412)["current"]["offset"] == 8
            rewound = checkpoint(4, rev=2)
            assert rewound["revision"] == 3 and rewound["offset"] == 4
            current, _ = wp.request(progress_path, session=cookies["alice"])
            assert current["savedAt"] > 0
            assert all(current[key] == rewound[key] for key in ("href", "offset", "revision"))
            _, bob_books = wp.indexed_books(cookies["bob"])
            shared = next(book["id"] for book in bob_books if book["library"] == "Shared")
            wp.request("books/" + shared + "/prepare", body={}, session=cookies["viewer"], status=403)
            searched, _ = wp.request("books?query=Crossing", session=cookies["bob"])
            assert len(searched["books"]) == 1 and searched["books"][0]["title"] == "Night Crossing", searched
            filtered, _ = wp.request("books?query=Crossing", session=cookies["alice"])
            assert not filtered["books"], filtered
            def stored_key():
                with closing(sqlite3.connect(directory / "wp-state" / "wordperch.sqlite3")) as local:
                    return local.execute("SELECT key_ciphertext FROM library_reader WHERE id=?",
                                         (profiles["alice"]["id"],)).fetchone()[0]
            before_sign_in = stored_key()
            _, another_alice = wp.sign_in("alice")
            assert stored_key() == before_sign_in
            wp.request("me", session=another_alice)
            key_record = next(item for item in api.call("Account/auth-keys", auth=alice_token) if item["key"] == alice_key)
            expired = api.call("Account/create-auth-key", auth=alice_token, body={
                "name": "Expired fixture", "keyLength": 32, "expiresUtc": "2000-01-01T00:00:00Z",
            })["key"]
            api.call("Account", key=expired, status=401)
            rotated = api.call("Account/rotate-auth-key", auth=alice_token, query={"authKeyId": key_record["id"]},
                               body={"name": key_record["name"], "keyLength": 32})["key"]
            api.call("Account", key=alice_key, status=401)
            wp.request("books", session=cookies["alice"], status=401)
            # Kavita refusing the key disconnects the library. It signs nobody out.
            for session in (cookies["alice"], another_alice):
                updated, _ = wp.request("me", session=session)
                assert updated["id"] == profiles["alice"]["id"] and not updated["libraryAvailable"]
            cookie = cookies["alice"]
            wp.connect(cookie, rotated)
            assert stored_key() != before_sign_in
            wp.request("books", session=cookie)
            wp.request("books", session=cookies["bob"])
            # The host owns the fixture bytes. Kavita receives its normal forced scan.
            bob_private = next(book["id"] for book in bob_books if book["library"] == "Bob Private")
            bob_book_path = "books/" + bob_private + "/prepare"
            old_edition, _ = wp.request(bob_book_path, body={}, session=cookies["bob"])
            bob_scope = dict(path="editions/" + old_edition["editionId"] + "/progress",
                             session=cookies["bob"], principal=profiles["bob"]["id"])
            first_bob = checkpoint(4, **bob_scope)
            checkpoint(8, rev=first_bob["revision"], **bob_scope)
            old_progress, _ = wp.request(bob_scope["path"], session=cookies["bob"])
            assert old_progress["revision"] >= 2 and old_progress["href"] == "chapter-1.xhtml"
            replacement = (directory / "revisions/Night Crossing.epub").read_bytes()
            original_file = directory / "library/Bob Private/Night Crossing/Night Crossing.epub"
            replacement_file = original_file.with_suffix(".pending")
            replacement_file.write_bytes(replacement)
            replacement_file.replace(original_file)
            api.call("Library/scan", auth=admin, method="POST", query={"libraryId": bob_library, "force": "true"})
            expected = sha256(replacement).hexdigest()
            until = monotonic() + 40
            while monotonic() < until:
                updated, _ = wp.request(bob_book_path, body={}, session=cookies["bob"])
                if updated["sourceSha256"] == expected:
                    break
                sleep(0.5)
            else:
                raise RuntimeError("Stock rescan did not expose the replaced EPUB")
            assert updated["editionId"] != old_edition["editionId"]
            old_download = "editions/" + old_edition["editionId"] + "/content"
            preserved, _ = wp.request(old_download, session=cookies["bob"], binary=True)
            assert sha256(preserved).hexdigest() == old_edition["sourceSha256"]
            # Chapter 1 is the same text in the new file, so the place follows its words there (#188).
            carried, _ = wp.request("editions/" + updated["editionId"] + "/progress", session=cookies["bob"])
            assert (carried["href"], carried["offset"]) == (old_progress["href"], old_progress["offset"]), carried
            retained, _ = wp.request("editions/" + old_edition["editionId"] + "/progress", session=cookies["bob"])
            assert retained == old_progress
            # A TV shows what the reader it is paired with may see, and nothing of another reader's.
            def on_tv(tv):
                return {(book["title"], book["library"]) for book in wp.indexed_books(tv, "display/books")[1]}

            tv = wp.pair(cookies["bob"])
            bob_on_tv = on_tv(tv)
            assert ("Night Crossing", "Bob Private") in bob_on_tv, bob_on_tv
            assert {library for _, library in bob_on_tv} == {"Shared", "Bob Private"}, bob_on_tv
            wp.request("display/books/" + bob_private, session=tv)
            wp.request("display/books/" + private_id, session=tv, status=404)
            wp.request("display/editions/" + prepared["editionId"] + "/progress", session=tv, status=404)
            tv_edition = "display/editions/" + updated["editionId"] + "/progress"
            wp.request(tv_edition, session=tv)
            bob_account = api.call("Account", key=bob_key)
            grants = {
                "userId": bob_account["id"], "username": bob_account["username"], "roles": bob_account["roles"],
                "identityProvider": bob_account["identityProvider"], "ageRestriction": bob_account["ageRestriction"],
                "libraries": [shared_library],
            }
            api.call("Account/update", auth=admin, body=grants)
            assert [item["id"] for item in api.call("Library/libraries", key=bob_key)] == [shared_library]
            visible = wp.request("books?query=Crossing", session=cookies["bob"])[0]
            assert visible["books"] == []
            for route in ("books/" + bob_private, "books/" + bob_private + "/cover"):
                wp.request(route, session=cookies["bob"], status=404)
            wp.request(bob_book_path, body={}, session=cookies["bob"], status=404)
            old_path = "editions/" + old_edition["editionId"]
            wp.request(old_path + "/manifest", session=cookies["bob"], status=404)
            wp.request(old_download, session=cookies["bob"], status=404)
            wp.request(old_path + "/progress", session=cookies["bob"], status=404)
            assert {library for _, library in on_tv(tv)} == {"Shared"}
            wp.request("display/books/" + bob_private, session=tv, status=404)
            wp.request(tv_edition, session=tv, status=404)
            api.call("Account/update", auth=admin, body={**grants, "libraries": [shared_library, bob_library]})
            assert wp.request(old_path + "/progress", session=cookies["bob"])[0] == retained
            assert on_tv(tv) == bob_on_tv
            wp.request(tv_edition, session=tv)
            # The TV goes to the other reader.
            wp.request("display", session=tv, method="DELETE", status=204)
            handed = wp.pair(cookies["alice"])
            wp.request("display/books", session=tv, status=401)
            assert {library for _, library in on_tv(handed)} == {"Shared", "Alice Private"}
            wp.request("display/books/" + private_id, session=handed)
            wp.request("display/books/" + bob_private, session=handed, status=404)
            wp.request(tv_edition, session=handed, status=404)
            for secret in (alice_key, rotated, bob_key, viewer_key, bob_invite, viewer_invite):
                db_file = directory / "wp-state" / "wordperch.sqlite3"
                for file in db_file.parent.glob("wordperch.sqlite3*"):
                    assert secret.encode() not in file.read_bytes()
            if replace is not None:
                process.terminate()
                process.wait(timeout=10)
                process = launch()
                wait_for_server(process)
                verify_same_origin_replacement(wp, api, replace, directory, origin, admin, owner_cookie,
                                               alice_key=rotated, alice_session=cookie)
            else:
                from contract_reader import verify_reader
                verify_reader(wp.origin, cookie, private_id, prepared["editionId"])
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)


def verify_same_origin_replacement(wp, original, replace, directory, origin, old_admin, owner, *, alice_key, alice_session):
    label = "org.wordperch.fixture=" + token_urlsafe(12)
    second = docker("run", "--rm", "-d", "--label", label, "-p", "127.0.0.1::5000",
                    "--tmpfs", "/kavita/config:rw", "-e", "TZ=UTC",
                    "--mount", f"type=bind,source={directory / 'library'},target=/books,readonly", IMAGE)
    try:
        port = docker("port", second, "5000/tcp").removeprefix("127.0.0.1:")
        assert port.isdecimal()
        incoming = Kavita(port)
        incoming.wait()
        admin = incoming.call("Account/register", body={
            "username": "otheradmin", "email": "otheradmin@wordperch.test",
            "password": "Wp!Admin-9-" + token_urlsafe(24),
        })["token"]
        libraries = create_libraries(incoming, admin)
        shared = libraries["Shared"]
        private = libraries["Alice Private"]
        incoming_id, incoming_key, _ = create_reader(incoming, admin, "alice", [shared, private, libraries["Bob Private"]], True)
        _, another_key, _ = create_reader(incoming, admin, "bob", [private], True)
        old_key = original.call("Account/create-auth-key", auth=old_admin,
                                body={"name": "Original generation review", "keyLength": 32})["key"]
        new_key = incoming.call("Account/create-auth-key", auth=admin,
                                body={"name": "Replacement generation review", "keyLength": 32})["key"]
        wp.request("admin/library", body={"origin": origin, "authKey": old_key}, session=owner)
        old_profile, _ = wp.request("me", session=alice_session)

        def titles(session):
            _, books = wp.indexed_books(session)
            return {(book["title"], book["library"]): book["id"] for book in books}

        before = titles(alice_session)
        old_copy, _ = wp.request("books/" + before[("The Glass Harbor", "Alice Private")] + "/prepare", body={}, session=alice_session)
        old_scope = "editions/" + old_copy["editionId"]
        assert wp.request(old_scope + "/progress", session=alice_session)[0]["offset"] == 4
        first_recovery, _ = wp.request(old_scope + "/checkpoint-recovery/export", body={}, session=alice_session)
        recovery, _ = wp.request(old_scope + "/checkpoint-recovery/export", body={}, session=alice_session)
        wp.request(old_scope + "/checkpoint-recovery/preview", body={"code": recovery["code"]}, session=alice_session, status=404)
        existing = original.call("Account", key=alice_key)
        successor = incoming.call("Account", key=incoming_key)
        assert existing["id"] == incoming_id == successor["id"]
        assert existing["username"] == successor["username"]
        assert existing["createdUtc"] != successor["createdUtc"]
        replace(port)
        error = wp.connect(alice_session, incoming_key, status=409)
        assert error["code"] == "upstream_identity_changed"
        wp.request("books", session=alice_session, status=401)
        assert wp.request("me", session=alice_session)[0]["id"] == old_profile["id"]
        replace(urlsplit(original.origin).port)
        wp.connect(alice_session, alice_key)
        _, before_switch = wp.sign_in("alice")
        preview_path = "admin/library/replacement/preview"
        activate_path = "admin/library/replacement/activate"
        review_body = {"origin": origin, "authKey": new_key}
        wp.request(preview_path, body=review_body, session=before_switch, status=403)
        wp.request(preview_path, body={"origin": origin, "authKey": alice_key}, session=owner, status=403)
        replace(port)
        review, _ = wp.request(preview_path, body=review_body, session=owner)
        assert (review["currentGeneration"], review["nextGeneration"], review["matchesCurrentInstallation"]) == (1, 2, False)
        assert review["archived"]["readers"] >= 2 and review["archived"]["checkpoints"] >= 1
        assert review["availableLibraries"] == 3
        replace(urlsplit(original.origin).port)
        wp.request("books", session=before_switch)
        activate = {"reviewId": review["reviewId"], "authKey": old_key}
        changed, _ = wp.request(activate_path, body=activate, session=owner, status=409)
        assert changed["code"] == "source_review_target_changed"
        wp.request("books", session=before_switch)
        replace(port)
        activate["authKey"] = new_key
        result, _ = wp.request(activate_path, body=activate, session=owner)
        assert result["generation"] == 2
        assert wp.request(activate_path, body=activate, session=owner)[0] == result
        assert wp.request("books", session=before_switch, status=409)[0]["code"] == "no_library"
        assert wp.request("me", session=before_switch)[0]["id"] == old_profile["id"]
        assert wp.connect(before_switch, alice_key, status=422)["code"] == "invalid_credential"
        wp.connect(before_switch, incoming_key)
        cookie = before_switch
        assert wp.request("me", session=cookie)[0]["id"] == old_profile["id"]
        after = titles(cookie)
        assert set(before) & set(after) and set(before.values()).isdisjoint(after.values())
        wp.request("books/" + next(iter(before.values())), session=cookie, status=404)
        copied, _ = wp.request("books/" + after[("The Glass Harbor", "Alice Private")] + "/prepare", body={}, session=cookie)
        assert copied["editionId"] != old_copy["editionId"] and copied["sourceSha256"] == old_copy["sourceSha256"]
        target = "editions/" + copied["editionId"]
        arguments = {"code": recovery["code"]}
        wp.request(target + "/checkpoint-recovery/preview", body={"code": first_recovery["code"]}, session=cookie, status=404)
        wp.request(target + "/checkpoint-recovery/preview", body=arguments, session=owner, status=401)
        collision, _ = wp.request("books/" + after[("Night Crossing", "Bob Private")] + "/prepare", body={}, session=cookie)
        wp.request("editions/" + collision["editionId"] + "/checkpoint-recovery/preview", body=arguments, session=cookie, status=404)
        matched, _ = wp.request(target + "/checkpoint-recovery/preview", body=arguments, session=cookie)
        assert matched == {"sourceGeneration": 1, "href": "chapter-1.xhtml", "offset": 4}
        wp.request(target + "/progress", session=cookie, status=204)
        restored, _ = wp.request(target + "/checkpoint-recovery/restore", body=arguments, session=cookie)
        assert restored["href"] == "chapter-1.xhtml" and restored["offset"] == 4 and restored["revision"] == 1
        assert wp.request(target + "/checkpoint-recovery/restore", body=arguments, session=cookie)[0] == restored
        assert wp.request(target + "/read-ranges?href=chapter-1.xhtml", session=cookie)[0]["ranges"] == []
        _, other_cookie = wp.sign_in("bob")
        wp.connect(other_cookie, another_key)
        wp.request(target + "/checkpoint-recovery/preview", body=arguments, session=other_cookie, status=404)
        wp.request(target + "/progress", session=other_cookie, status=204)
        with closing(sqlite3.connect(directory / "wp-state" / "wordperch.sqlite3")) as database:
            generations = database.execute("""
                SELECT c.generation, a.connection_id IS NOT NULL, m.connection_id IS NOT NULL
                FROM library_connection c LEFT JOIN library_active_source a ON a.connection_id=c.id
                LEFT JOIN library_member m ON m.connection_id=c.id ORDER BY c.generation
            """).fetchall()
            assert generations == [(1, 0, 0), (2, 1, 0)], generations
            assert database.execute("""
                SELECT count(*) FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
                JOIN library_copy l ON l.work_id=e.series_id
                JOIN library_connection s ON l.connection_id=s.id WHERE s.generation=1
            """).fetchone()[0] > 0
            assert not database.execute("PRAGMA foreign_key_check").fetchall()
            assert database.execute("SELECT count(*) FROM installation_audit WHERE action='library-source-replaced'").fetchone() == (1,)
            assert database.execute("SELECT count(*) FROM installation_audit WHERE action='archived-checkpoint-restored'").fetchone() == (1,)
            for code in (first_recovery["code"], recovery["code"]):
                assert code.encode() not in (directory / "wp-state" / "wordperch.sqlite3").read_bytes()
    finally:
        docker("stop", "-t", "5", second)


def run(wordperch, subpath, same_origin_replacement, private_ca):
    with TemporaryDirectory(prefix="wordperch-kavita-contract-") as directory:
        data = Path(directory) / "fixture"
        subprocess.run(["python3", str(FIXTURES / "generate.py"), str(data)], check=True)
        label = "org.wordperch.fixture=" + token_urlsafe(12)
        base_path = "/household/books" if subpath else ""
        if subpath:
            config_dir = Path(directory) / "kavita-config"
            config_dir.mkdir()
            config = json.loads(docker("run", "--rm", "--entrypoint", "cat", IMAGE, "/tmp/config/appsettings.json"))
            config.update(BaseUrl=base_path + "/", TokenKey=token_urlsafe(64))
            (config_dir / "appsettings.json").write_text(json.dumps(config))
            config_mount = ("--mount", f"type=bind,source={config_dir},target=/kavita/config")
        else:
            config_mount = ("--tmpfs", "/kavita/config:rw")
        container = docker("run", "--rm", "-d", "--label", label, "-p", "127.0.0.1::5000",
                           "--mount", f"type=bind,source={data / 'library'},target=/books,readonly",
                           *config_mount, "-e", "TZ=UTC", IMAGE)
        try:
            port = docker("port", container, "5000/tcp").removeprefix("127.0.0.1:")
            if not port.isdecimal():
                raise RuntimeError("The fixture port must be published on loopback")
            result = exercise(Kavita(port, base_path), data, wordperch=wordperch,
                              same_origin_replacement=same_origin_replacement, private_ca=private_ca)
            if wordperch:
                result["server"] = server_kind()
            result["upstreamBasePath"] = base_path or "/"
            result["platform"] = docker("image", "inspect", IMAGE, "--format", "{{.Os}}/{{.Architecture}}")
            print(json.dumps(result, indent=2))
        finally:
            docker("stop", "-t", "5", container)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--wordperch", action="store_true",
                        help="also verify the built WordPerch server WORDPERCH_TEST_SERVER names (rust by default)")
    parser.add_argument("--subpath", action="store_true", help="verify stock Kavita's native BaseUrl setting")
    parser.add_argument("--same-origin-replacement", action="store_true", help="repoint a stable URL to a separate stock server")
    parser.add_argument("--private-ca", action="store_true", help="verify a private CA over HTTPS to a stock upstream")
    arguments = parser.parse_args()
    if arguments.same_origin_replacement and (not arguments.wordperch or arguments.subpath):
        parser.error("--same-origin-replacement requires --wordperch with the default upstream root")
    if arguments.private_ca and (not arguments.wordperch or arguments.same_origin_replacement):
        parser.error("--private-ca requires --wordperch and cannot be combined with --same-origin-replacement")
    run(arguments.wordperch, arguments.subpath, arguments.same_origin_replacement, arguments.private_ca)
