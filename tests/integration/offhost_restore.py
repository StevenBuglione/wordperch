"""Rehearse recovering WordPerch and Kavita on a second Linux host from disposable content (#10).

    tools/dev/flutter-reader
    python3 -I tests/integration/offhost_restore.py rehearse --host NAME

For a recovery rehearsal on the same Linux host, with the pinned image already local:

    tools/dev/flutter-reader
    python3 -I tests/integration/offhost_restore.py local

The server is the one WORDPERCH_TEST_SERVER names (tests/integration/servers.py): the Rust server. A build from a Nix
shell links against the Nix store, so `rehearse` needs a target with the same store paths. To rehearse with what
people install, unpack a release and name its folder. Its programs run on any Linux:

    mkdir RELEASE
    tar xOf wordperch-VERSION-BUILD-linux-x86_64.tar files.tar.zst | tar x --zstd -C RELEASE
    tar xf wordperch-VERSION-BUILD-linux-x86_64.tar -C RELEASE manifest.json
    python3 -I tests/integration/offhost_restore.py rehearse --host NAME --release RELEASE

`rehearse` builds the source side on this computer: the pinned stock Kavita in Docker with two
separate fixture libraries, and the built WordPerch server with an owner, a reader with a WordPerch
account, a reader from before those accounts who only ever signed in through Kavita, saved positions, notes, bookmarks and a paired display. It then takes the recovery set:

  snapshot/         `wordperch backup create-with-originals`: the database and the EPUBs it references
  key/              the installation's encryption key, kept apart from the snapshot
  kavita/config.tar Kavita's stopped config volume: its database, appsettings.json, covers and logs
  kavita/media.tar  the library folders Kavita scans
  kavita/app.tar    the program files of the pinned Kavita image, for a host that runs it without Docker
  release/          the WordPerch server and web reader build the snapshot came from

It copies the set to a new private directory on NAME (a machine in the private inventory,
~/.config/wordperch/machines.toml) with rsync over SSH, runs `target` there, prints one JSON report
and removes the directory again. The target restores into fresh directories, binds everything to
loopback, needs no root and no internet, and never uses Docker. Everything is synthetic: fixture
books, fixture accounts and keys made for this run.
"""
import argparse
import hashlib
import json
import os
import platform
import shlex
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time
import uuid
from pathlib import Path
from secrets import token_urlsafe
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=6"]
LIBRARIES = {"alice": "Alice Private", "bob": "Bob Private"}
PASSPHRASE = "Nine quiet lamps along the quay."


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


OPEN = build_opener(ProxyHandler({}), NoRedirects()).open


# ---------------------------------------------------------------- HTTP helpers used on both hosts

def kavita(origin, path, *, body=None, auth=None, key=None, method=None, status=200, query=None):
    headers = {"Accept": "application/json"}
    if auth:
        headers["Authorization"] = f"Bearer {auth}"
    if key:
        headers["x-api-key"] = key
    if body is not None:
        headers["Content-Type"] = "application/json"
    url = f"{origin}/api/{path}" + ("?" + urlencode(query) if query else "")
    request = Request(url, method=method, headers=headers, data=json.dumps(body).encode() if body is not None else None)
    try:
        response = OPEN(request, timeout=20)
    except HTTPError as error:
        response = error
    with response:
        data = response.read()
        if response.code not in ((status,) if isinstance(status, int) else status):
            raise AssertionError(f"Kavita {request.get_method()} /api/{path}: HTTP {response.code}, expected {status}")
        if data and response.headers.get_content_type() == "application/json":
            return json.loads(data)
        return data.decode()


class WordPerch:
    def __init__(self, port):
        self.origin = f"http://127.0.0.1:{port}"

    def request(self, path, *, body=None, session=None, status=200, method=None, headers=None, binary=False):
        request = Request(self.origin + "/api/v2/" + path, method=method,
                          data=json.dumps(body).encode() if body is not None else None,
                          headers={"Origin": self.origin, "Content-Type": "application/json",
                                   **({"Cookie": session} if session else {}), **(headers or {})})
        try:
            response = OPEN(request, timeout=30)
        except HTTPError as error:
            response = error
        with response:
            data = response.read()
            if response.code not in ((status,) if isinstance(status, int) else status):
                raise AssertionError(f"WordPerch {request.get_method()} /api/v2/{path}: HTTP {response.code}, expected {status}: {data[:200]!r}")
            if binary:
                return data, response.headers
            value = json.loads(data) if data else None
            return value, (response.headers.get("Set-Cookie") or "").split(";", 1)[0]

    def enroll(self, owner, username, reader=None):
        """A reader opens the admin's one-time code and chooses a password."""
        body = {"username": username, **({"readerId": reader} if reader else {})}
        invited, _ = self.request("admin/account-invitations", body=body, session=owner)
        code = {"username": username, "password": PASSPHRASE, "invitation": invited["code"]}
        _, cookie = self.request("auth/enroll", body=code)
        self.request("auth/enroll", body=code, status=403)
        return self.request("me", session=cookie)[0], cookie

    def sign_in(self, username, **kwargs):
        return self.request("auth/wordperch", body={"username": username, "password": PASSPHRASE}, **kwargs)

    def add_plugin(self, plugin, session):
        items = self.request("admin/marketplace", session=session)[0]["items"]
        item = next(item for item in items if item["id"] == plugin)
        if item["state"] != "INSTALLED":
            body = {"version": item["version"], "permissions": item["permissions"]}
            item, _ = self.request(f"admin/marketplace/{plugin}/get", body=body, session=session, status=202)
        assert item["state"] == "INSTALLED", item

    def books(self, session):
        until = time.monotonic() + 60
        while True:
            shelf, _ = self.request("books", session=session)
            if shelf.get("counts") is not None:
                break
            assert time.monotonic() < until, "The reader catalog did not finish indexing"
            time.sleep(0.3)
        cards, cursor = list(shelf["books"]), shelf["nextCursor"]
        while cursor:
            page, _ = self.request("books?" + urlencode({"cursor": cursor}), session=session)
            cards.extend(page["books"])
            cursor = page["nextCursor"]
        return cards

    def wait(self, process, seconds=90):
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            try:
                with OPEN(Request(self.origin + "/health/ready"), timeout=3) as response:
                    if response.code == 200:
                        return
            except (URLError, ConnectionError, TimeoutError, HTTPError):
                pass
            if process.poll() is not None:
                raise RuntimeError(f"WordPerch exited with {process.returncode} before it was ready")
            time.sleep(0.3)
        raise RuntimeError("WordPerch did not become ready")


def wait_for_kavita(origin, process=None, seconds=150):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        try:
            kavita(origin, "Account", status=401)
            return
        except (URLError, ConnectionError, TimeoutError):
            if process is not None and process.poll() is not None:
                raise RuntimeError(f"Kavita exited with {process.returncode} before it was ready")
            time.sleep(0.5)
    raise RuntimeError("Kavita did not start")


def wait_for_series(origin, admin, libraries, seconds=120):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        rows = kavita(origin, "Series/v2", auth=admin, query={"PageNumber": 1, "PageSize": 100},
                      body={"statements": [], "entityType": 0})
        if {row["libraryId"] for row in rows} == set(libraries):
            return rows
        time.sleep(0.5)
    raise RuntimeError("Kavita did not scan the fixture libraries")


def scan_idle(origin, admin, seconds=60):
    until = time.monotonic() + seconds
    while kavita(origin, "Server/is-task-running", auth=admin, query={"methodName": "ScanLibrary"}):
        if time.monotonic() > until:
            raise RuntimeError("Kavita did not release the scan slot")
        time.sleep(0.25)
    time.sleep(0.7)


def kavita_chapters(origin, admin, series):
    """Every chapter id with its files, so a restore that rescans or moves books shows up as a difference."""
    out = {}
    for series_id in sorted(series):
        for volume in kavita(origin, "Series/volumes", auth=admin, query={"seriesId": series_id}):
            for chapter in volume["chapters"]:
                out[str(chapter["id"])] = sorted(f["filePath"] for f in chapter.get("files", []))
    return out


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def listening(port):
    """How [port] is bound, read from /proc so it needs no tools: "loopback", "any" or "other" per socket."""
    kinds = set()
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        try:
            rows = Path(table).read_text().splitlines()[1:]
        except OSError:
            continue
        for row in rows:
            fields = row.split()
            address, hex_port = fields[1].split(":")
            if fields[3] != "0A" or int(hex_port, 16) != port:
                continue
            raw = bytes.fromhex(address)
            # The kernel prints each 32-bit word in host (little-endian) order.
            data = b"".join(raw[i:i + 4][::-1] for i in range(0, len(raw), 4))
            if not any(data):
                kinds.add("any")
            elif data[:1] == b"\x7f" or data == bytes(15) + b"\x01" or data[:12] == bytes(10) + b"\xff\xff" and data[12] == 127:
                kinds.add("loopback")
            else:
                kinds.add("other")
    return sorted(kinds)


def digest(path):
    sha = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            sha.update(chunk)
    return sha.hexdigest()


def utf16(text):
    return len(text.encode("utf-16-le")) // 2


def host_facts():
    release = {}
    for line in Path("/etc/os-release").read_text().splitlines():
        key, _, value = line.partition("=")
        release[key] = value.strip('"')
    memory = next(int(line.split()[1]) for line in Path("/proc/meminfo").read_text().splitlines() if line.startswith("MemTotal"))
    return {"os": release.get("PRETTY_NAME"), "kernel": platform.release(), "arch": platform.machine(),
            "cores": os.cpu_count(), "memoryGb": round(memory / 1048576, 1),
            "python": platform.python_version()}


# ---------------------------------------------------------------- reader state, read the same way on both hosts

def reader_state(wp, session, book, edition, display=None):
    progress, _ = wp.request(f"editions/{edition}/progress", session=session)
    marks, _ = wp.request(f"books/{book}/bookmarks", session=session)
    notes, _ = wp.request(f"books/{book}/notes", session=session)
    content, _ = wp.request(f"editions/{edition}/content", session=session, binary=True)
    state = {"progress": {k: progress[k] for k in ("href", "offset", "revision")},
             "bookmarks": marks["bookmarks"], "notes": notes["notes"] if isinstance(notes, dict) else notes,
             "contentSha256": hashlib.sha256(content).hexdigest()}
    if display:
        shown, _ = wp.request(f"display/books/{book}/bookmarks", session=display)
        state["displayBookmarks"] = shown["bookmarks"]
    return state


def pair_display(wp, approver):
    state, _ = wp.request("pairings", body={"name": "Rehearsal display"}, status=201)
    wp.request(f"pairings/{state['id']}/approve", body={"code": state["code"]}, session=approver, status=204)
    device, cookie = wp.request(f"pairings/{state['id']}/exchange", body={"proof": state["proof"]})
    assert cookie.startswith("wordperch-display="), cookie
    wp.request("display", session=cookie)
    return cookie


def server_env(install, state, assets, key, web, port):
    shelf = next(path for path in (install / "share/wordperch/shelf", install / "rust/share/wordperch/shelf") if path.is_dir())
    return {**os.environ,
            "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(assets), "WORDPERCH_KEY_FILE": str(key),
            "WORDPERCH_PLUGINS_DIR": str(Path(state).parent / "plugins"), "WORDPERCH_KAVITA_URL": "",
            "WORDPERCH_SHELF_DIR": str(shelf),
            "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
            "WORDPERCH_UPDATE_CHECK": "off", "WORDPERCH_OUTSIDE_SOURCES": "off", "WORDPERCH_NIGHTLY_BACKUPS": "off",
            "WORDPERCH_BASE_PATH": "", "WORDPERCH_WEB_DIR": str(web), "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
            "WORDPERCH_PORT": str(port), "WORDPERCH_LOCAL_PORT": str(port), "WORDPERCH_PUBLIC_ORIGIN": ""}


def cli(install, env, *args, check=True):
    run = subprocess.run([str(install / "bin/wordperch"), *map(str, args)], env=env, capture_output=True, text=True, timeout=120)
    if check and run.returncode != 0:
        raise RuntimeError(f"wordperch {' '.join(map(str, args))} failed: {run.stderr.strip()[-400:]}")
    return run


def stop(process):
    if process is not None and process.poll() is None:
        process.terminate()
        try:
            process.wait(20)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(10)


# ---------------------------------------------------------------- source side: this computer, Docker

def docker(*args, **kwargs):
    return subprocess.check_output(["docker", *args], text=True, **kwargs).strip()


def build_source(work, bundle, kavita_port, media_path, packaged=None):
    """[media_path] is where the target will keep the media. Kavita records absolute folders, and a Docker
    recovery mounts the media where it was before, so the source container mounts it at that path too. [packaged] is an
    unpacked release to use instead of this checkout's builds."""
    sys.path.insert(0, str(HERE))
    import kavita_contract as fixture  # noqa: E402 (Docker helpers and the pinned image, source side only)
    import servers  # noqa: E402 (the server WORDPERCH_TEST_SERVER names, source side only)

    started = time.monotonic()
    if packaged:
        web = packaged / "web"
        install = shutil.copytree(packaged, work / "server", ignore=lambda folder, _: {"web"} if Path(folder) == packaged else ())
    else:
        web = fixture.reader_distribution()
        install = servers.packaged_server(work / "server")
    subprocess.run([sys.executable, "-I", str(ROOT / "tests/fixtures/generate.py"), str(work / "fixture")], check=True)
    media = work / "fixture/library"
    volume = "wordperch-offhost-" + token_urlsafe(6).lower().replace("_", "x").replace("-", "x")
    docker("volume", "create", volume)
    container = None
    server = None
    expected = {"kavitaPort": kavita_port, "mediaPath": media_path, "readers": {}}
    try:
        container = docker("run", "-d", "--pull", "never", "--name", volume, "-p", f"127.0.0.1:{kavita_port}:5000",
                           "--mount", f"type=bind,source={media},target={media_path},readonly",
                           "--mount", f"type=volume,source={volume},target=/kavita/config", "-e", "TZ=UTC", fixture.IMAGE)
        origin = f"http://127.0.0.1:{kavita_port}"
        wait_for_kavita(origin)
        password = "Wp!Admin-9-" + token_urlsafe(24)
        admin = kavita(origin, "Account/register", body={"username": "rehearsaladmin", "email": "admin@wordperch.test",
                                                         "password": password})["token"]
        fixture.opt_out_statistics(fixture.Kavita(kavita_port), admin)
        libraries = {}
        for reader, name in LIBRARIES.items():
            libraries[name] = kavita(origin, "Library/create", auth=admin, body={
                "id": 0, "name": name, "type": 2, "folders": [f"{media_path}/{name}"], "folderWatching": False,
                "includeInDashboard": True, "includeInSearch": True, "manageCollections": False, "manageReadingLists": False,
                "allowScrobbling": False, "allowMetadataMatching": False, "enableMetadata": True,
                "removePrefixForSortName": False, "inheritWebLinksFromFirstChapter": False, "fileGroupTypes": [2],
                "excludePatterns": [], "metadataProvider": 2})["id"]
            wait_for_series(origin, admin, libraries.values())
            scan_idle(origin, admin)
        series = {row["id"]: row["libraryId"] for row in wait_for_series(origin, admin, libraries.values())}
        chapters = kavita_chapters(origin, admin, series)
        api = fixture.Kavita(kavita_port)
        keys = {}
        for reader, name in LIBRARIES.items():
            _, keys[reader], _ = fixture.create_reader(api, admin, reader, [libraries[name]], True)
        # Carol may read Alice's library in Kavita, but has no WordPerch account.
        _, keys["carol"], _ = fixture.create_reader(api, admin, "carol", [libraries["Alice Private"]], True)
        install_id = kavita(origin, "Server/server-info-slim", auth=admin)["installId"]
        version = kavita(origin, "Account", key=keys["alice"])["kavitaVersion"]
        expected["kavita"] = {"admin": "rehearsaladmin", "password": password, "installId": install_id,
                              "version": version, "libraries": libraries, "series": series, "chapters": chapters,
                              "carolKey": keys["carol"]}

        wp_dir = work / "wordperch"
        (wp_dir / "plugins").mkdir(parents=True)
        port = free_port()
        env = server_env(install, wp_dir / "state", wp_dir / "assets", wp_dir / "key.tink", web, port)
        cli(install, env, "admin", "init-key")
        code = cli(install, env, "admin", "claim").stdout.strip()
        server = subprocess.Popen([str(install / "bin/wordperch")], env=env, stdout=open(work / "source-server.log", "w"),
                                  stderr=subprocess.STDOUT)
        wp = WordPerch(port)
        wp.wait(server)
        _, owner = wp.request("setup/claim", body={"code": code, "name": "Rehearsal owner"}, status=201)
        wp.add_plugin("wordperch-kavita", owner)
        library, _ = wp.request("admin/library", body={"origin": origin, "authKey": keys["alice"]}, session=owner)
        assert library["configured"], library
        refused, _ = wp.request("auth/kavita", body={"key": keys["carol"]}, status=410)
        expected["carolRefusal"] = refused["code"]
        cookies = {}
        for reader, name in LIBRARIES.items():
            profile, cookies[reader] = wp.enroll(owner, reader)
            wp.request("me/credentials/library/kavita", method="PUT", body={"secret": keys[reader]}, session=cookies[reader])
            books = wp.books(cookies[reader])
            assert {b["library"] for b in books} == {name}, (reader, books)
            [book] = [b["id"] for b in books]
            prepared, _ = wp.request(f"books/{book}/prepare", body={}, session=cookies[reader])
            edition = prepared["editionId"]
            manifest, _ = wp.request(f"editions/{edition}/manifest", session=cookies[reader])
            block, _ = wp.request(f"editions/{edition}/blocks/{manifest['blocks'][0]['id']}", session=cookies[reader])
            href = block["descriptor"].get("href", "chapter-1.xhtml")
            text = block["text"]
            offset = utf16(text[:9]) if reader == "alice" else utf16(text[:14])
            saved, _ = wp.request(f"editions/{edition}/progress", method="PUT", session=cookies[reader],
                                  body={"href": href, "offset": offset},
                                  headers={"WordPerch-Reader": profile["id"], "If-None-Match": "*",
                                           "Idempotency-Key": token_urlsafe(20)})
            assert saved["revision"] == 1, saved
            wp.request(f"books/{book}/bookmarks", session=cookies[reader], status=201,
                       body={"href": href, "offset": offset, "excerpt": text[:20].strip() or "Bookmark"})
            quote = text[:8]
            wp.request(f"books/{book}/notes", session=cookies[reader], status=201,
                       body={"id": str(uuid.uuid4()), "href": href, "start": 0, "end": utf16(quote), "quote": quote,
                             "body": f"Synthetic note by {reader} before the snapshot."})
            expected["readers"][reader] = {"key": keys[reader], "id": profile["id"], "book": book, "edition": edition,
                                           "library": name, "sourceSha256": prepared["sourceSha256"], "cookie": cookies[reader],
                                           "href": href, "text": text}
        display = pair_display(wp, cookies["alice"])
        for reader, info in expected["readers"].items():
            info["state"] = reader_state(wp, cookies[reader], info["book"], info["edition"],
                                         display if reader == "alice" else None)
            assert info["state"]["contentSha256"] == info["sourceSha256"]
        expected["displayCookie"] = display

        # Bob is in the backup as an earlier server left him: signed in through Kavita, with no account of his own.
        assert fixture.before_accounts(wp_dir / "state/wordperch.sqlite3", "bob") == expected["readers"]["bob"]["id"]
        assert wp.request("me", session=cookies["bob"])[0]["finishAccount"]

        snapshot = bundle / "snapshot"
        manifest = json.loads(cli(install, env, "backup", "create-with-originals", snapshot).stdout.strip().splitlines()[-1])
        verified = json.loads(cli(install, env, "backup", "verify", snapshot).stdout.strip().splitlines()[-1])
        assert manifest == verified and manifest["format"] == 2 and len(manifest["originals"]) == 2, manifest
        expected["snapshot"] = {"schema": manifest["schema"], "sha256": manifest["sha256"], "bytes": manifest["bytes"],
                                "originals": len(manifest["originals"])}
        # A write after the snapshot boundary, which the restored installation must not have.
        alice = expected["readers"]["alice"]
        late, _ = wp.request(f"books/{alice['book']}/bookmarks", session=cookies["alice"], status=201,
                             body={"href": alice["href"], "offset": 1, "excerpt": "Written after the snapshot"})
        expected["lateBookmark"] = late["id"]
        stop(server)
        server = None

        docker("stop", "-t", "10", container)
        kavita_dir = bundle / "kavita"
        kavita_dir.mkdir()
        with open(kavita_dir / "config.tar", "wb") as out:
            subprocess.run(["docker", "run", "--rm", "--pull", "never", "--entrypoint", "tar", "--mount",
                            f"type=volume,source={volume},target=/config,readonly", fixture.IMAGE, "-C", "/config", "-cf", "-", "."],
                           stdout=out, check=True)
        with tarfile.open(kavita_dir / "media.tar", "w") as tar:
            for name in LIBRARIES.values():
                tar.add(media / name, arcname=name)
        program = docker("create", "--pull", "never", fixture.IMAGE)
        try:
            with open(kavita_dir / "app.tar", "wb") as out:
                subprocess.run(["docker", "cp", f"{program}:/kavita", "-"], stdout=out, check=True)
        finally:
            docker("rm", program)
        (bundle / "key").mkdir(mode=0o700)
        shutil.copy2(wp_dir / "key.tink", bundle / "key/key.tink")
        release = bundle / "release"
        release.mkdir()
        with tarfile.open(release / "server.tar", "w") as tar:
            tar.add(install, arcname="wordperch")
        with tarfile.open(release / "web.tar", "w") as tar:
            tar.add(web, arcname="web")
        expected["image"] = fixture.IMAGE
        expected["imagePlatform"] = docker("image", "inspect", fixture.IMAGE, "--format", "{{.Os}}/{{.Architecture}}")
    finally:
        stop(server)
        if container:
            subprocess.run(["docker", "rm", "-f", container], capture_output=True)
        subprocess.run(["docker", "volume", "rm", "-f", volume], capture_output=True)

    built = json.loads((packaged / "manifest.json").read_text()) if packaged else None
    commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = bool(subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=ROOT,
                                capture_output=True, text=True).stdout.strip())
    expected["source"] = {**host_facts(), "wordperch": (ROOT / "VERSION").read_text().strip(),
                          "commit": built["commit"] if built else commit + ("-dirty" if dirty else ""),
                          "release": built and built["build"], "server": servers.server_kind(),
                          "docker": docker("version", "--format", "{{.Server.Version}}"),
                          "kavita": expected["kavita"]["version"], "schema": expected["snapshot"]["schema"],
                          "seconds": round(time.monotonic() - started, 1)}
    (bundle / "expected.json").write_text(json.dumps(expected, indent=1))
    files = {str(p.relative_to(bundle)): {"sha256": digest(p), "bytes": p.stat().st_size}
             for p in sorted(bundle.rglob("*")) if p.is_file()}
    (bundle / "recovery.json").write_text(json.dumps({"files": files}, indent=1))
    for path in bundle.rglob("*"):
        path.chmod(0o700 if path.is_dir() else 0o600)
    return expected


# ---------------------------------------------------------------- target side: the second host, no Docker or root

def extract(archive, into):
    into.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive) as tar:
        tar.extractall(into, filter="tar")


def check_recovery_set(bundle):
    listed = json.loads((bundle / "recovery.json").read_text())["files"]
    present = {str(p.relative_to(bundle)) for p in bundle.rglob("*") if p.is_file()} - {"recovery.json"}
    missing = sorted(set(listed) - present)
    changed = sorted(name for name in set(listed) & present if digest(bundle / name) != listed[name]["sha256"])
    if missing or changed:
        raise RuntimeError(f"The recovery set is incomplete: missing {missing}, changed {changed}")
    return len(listed), sum(item["bytes"] for item in listed.values())


def start_kavita(app, log):
    env = {**os.environ, "TZ": "UTC", "DOTNET_RUNNING_IN_CONTAINER": "false"}
    jemalloc = next((p for p in ("/usr/lib/x86_64-linux-gnu/libjemalloc.so.2", "/usr/lib/aarch64-linux-gnu/libjemalloc.so.2")
                     if Path(p).exists()), None)
    if jemalloc:
        env["LD_PRELOAD"] = jemalloc
    return subprocess.Popen([str(app / "Kavita")], cwd=app, env=env, stdout=open(log, "w"), stderr=subprocess.STDOUT,
                            start_new_session=True)


def restore_kavita(bundle, root, expected, timings):
    """Stock Kavita from the pinned image's files, its restored config, and the media at a new path."""
    app = root / "kavita/app"
    extract(bundle / "kavita/app.tar", root / "kavita")
    (root / "kavita/kavita").rename(app)
    shutil.rmtree(app / "config")
    extract(bundle / "kavita/config.tar", app / "config")
    media = root / "kavita/media"
    if str(media) != expected["mediaPath"]:
        raise RuntimeError(f"Restore into {Path(expected['mediaPath']).parents[2]}: Kavita's libraries point at {expected['mediaPath']}")
    extract(bundle / "kavita/media.tar", media)
    settings = json.loads((app / "config/appsettings.json").read_text())
    # The library connection names this origin, so Kavita answers on the same loopback port as before.
    settings.update(Port=expected["kavitaPort"], IpAddresses="127.0.0.1")
    (app / "config/appsettings.json").write_text(json.dumps(settings, indent=2))
    timings["kavitaFilesRestored"] = time.monotonic()
    process = start_kavita(app, root / "kavita.log")
    origin = f"http://127.0.0.1:{expected['kavitaPort']}"
    wait_for_kavita(origin, process)
    timings["kavitaReady"] = time.monotonic()
    bound = listening(expected["kavitaPort"])
    assert bound == ["loopback"], f"Kavita listens on {bound}"
    info = expected["kavita"]
    admin = kavita(origin, "Account/login", body={"username": info["admin"], "password": info["password"]})["token"]
    assert kavita(origin, "Server/server-info-slim", auth=admin)["installId"] == info["installId"]
    version = kavita(origin, "Account", key=expected["readers"]["alice"]["key"])["kavitaVersion"]
    series = {row["id"]: row["libraryId"] for row in wait_for_series(origin, admin, info["libraries"].values())}
    assert {int(k): v for k, v in info["series"].items()} == series, (info["series"], series)
    assert kavita_chapters(origin, admin, series) == info["chapters"], "Kavita's chapters or files changed"
    for reader, data in expected["readers"].items():
        granted = {lib["name"] for lib in kavita(origin, "Library/libraries", key=data["key"])}
        assert granted == {data["library"]}, (reader, granted)
    # Each reader can still fetch their book from Kavita itself: the media came back where Kavita expects it.
    downloads = 0
    for chapter, files in info["chapters"].items():
        reader = next(r for r, d in expected["readers"].items() if any(f"/{d['library']}/" in f for f in files))
        request = Request(f"{origin}/api/Download/chapter?chapterId={chapter}",
                          headers={"x-api-key": expected["readers"][reader]["key"]})
        with OPEN(request, timeout=30) as response:
            assert hashlib.sha256(response.read()).hexdigest() == expected["readers"][reader]["sourceSha256"]
        downloads += 1
    timings["kavitaVerified"] = time.monotonic()
    return process, {"version": version, "installIdKept": True, "bound": bound, "seriesAndChaptersKept": True,
                     "readerGrantsKept": True, "readerDownloadsMatch": downloads}


def restore_wordperch(bundle, root, expected, timings):
    extract(bundle / "release/server.tar", root / "release")
    extract(bundle / "release/web.tar", root / "release")
    install, web = root / "release/wordperch", root / "release/web"
    key = root / "wordperch/key.tink"
    key.parent.mkdir(mode=0o700)
    shutil.copyfile(bundle / "key/key.tink", key)
    key.chmod(0o600)
    state = root / "wordperch/state"
    port = free_port()
    env = server_env(install, state, state, key, web, port)
    (root / "wordperch/plugins").mkdir()
    verified = json.loads(cli(install, env, "backup", "verify", bundle / "snapshot").stdout.strip().splitlines()[-1])
    restored = json.loads(cli(install, env, "backup", "restore", bundle / "snapshot", state).stdout.strip().splitlines()[-1])
    assert verified == restored and restored["sha256"] == expected["snapshot"]["sha256"], restored
    with sqlite3.connect(f"file:{state / 'wordperch.sqlite3'}?mode=ro", uri=True) as db:
        integrity = db.execute("PRAGMA integrity_check").fetchone()[0]
        foreign = db.execute("PRAGMA foreign_key_check").fetchall()
    assert integrity == "ok" and not foreign
    originals = sorted(p.name for p in (state / "originals").iterdir())
    assert all(digest(state / "originals" / name) == name.removesuffix(".epub") for name in originals)
    timings["wordperchRestored"] = time.monotonic()
    process = subprocess.Popen([str(install / "bin/wordperch")], env=env, stdout=open(root / "wordperch.log", "w"),
                               stderr=subprocess.STDOUT, start_new_session=True)
    wp = WordPerch(port)
    wp.wait(process)
    assert listening(port) == ["loopback"], listening(port)
    timings["wordperchReady"] = time.monotonic()
    return wp, process, install, env, {"schema": restored["schema"], "integrity": integrity, "foreignKeyErrors": len(foreign),
                                       "originals": len(originals), "originalsMatchDigests": True}


def verify_readers(wp, install, env, expected):
    checks = {}
    web = Path(env["WORDPERCH_WEB_DIR"])
    files = ["index.html", "manifest.webmanifest", "sw.js",
             "startup.js", "flutter_bootstrap.js", "main.dart.js", "canvaskit/canvaskit.wasm"]
    for name in files:
        url = wp.origin + "/reader/" + ("" if name == "index.html" else name)
        with OPEN(url, timeout=20) as response:
            assert response.status == 200 and response.read() == (web / name).read_bytes(), name
    checks["readerFilesRestored"] = len(files)
    # Restore ends every old session. The admin uses the recovery command. A reader signs in with their account, and one
    # without an account opens the admin's one-time code.
    code = cli(install, env, "admin", "recover").stdout.strip()
    _, owner = wp.request("setup/claim", body={"code": code, "name": "Rehearsal owner"}, status=201)
    me, _ = wp.request("me", session=owner)
    checks["ownerRecovered"] = me["name"] == "Rehearsal owner"
    capabilities, _ = wp.request("capabilities")
    checks["libraryConfigured"] = capabilities["libraryConfigured"]
    sessions = {}
    for reader, data in expected["readers"].items():
        wp.request("books", session=data["cookie"], status=401)
        if reader == "alice":
            profile, sessions[reader] = wp.sign_in(reader)
        else:
            wp.sign_in(reader, status=401)
            profile, sessions[reader] = wp.enroll(owner, reader, data["id"])
        assert profile["id"] == data["id"], (reader, profile)
        books = wp.books(sessions[reader])
        assert {b["library"] for b in books} == {data["library"]}, (reader, books)
        assert [b["id"] for b in books] == [data["book"]], (reader, books)
    checks["oldReaderSessionsRejected"] = True
    checks["readerSignedInWithTheirAccount"] = True
    checks["readerWithoutAnAccountUsedTheAdminsCode"] = True
    checks["eachReaderSeesOnlyOwnLibrary"] = True
    refused, _ = wp.request("auth/kavita", body={"key": expected["kavita"]["carolKey"]}, status=410)
    assert refused["code"] == expected["carolRefusal"], refused
    checks["kavitaSignInRefused"] = refused["code"]
    # The other reader's book is not found, even by its id.
    alice, bob = expected["readers"]["alice"], expected["readers"]["bob"]
    wp.request(f"books/{bob['book']}/bookmarks", session=sessions["alice"], status=404)
    wp.request(f"editions/{alice['edition']}/progress", session=sessions["bob"], status=404)
    checks["crossReaderAccessDenied"] = True

    wp.request("display", session=expected["displayCookie"], status=401)
    checks["oldDisplayRejected"] = True
    display = pair_display(wp, sessions["alice"])
    checks["newDisplayPaired"] = True
    for reader, data in expected["readers"].items():
        state = reader_state(wp, sessions[reader], data["book"], data["edition"], display if reader == "alice" else None)
        before = data["state"]
        assert state["contentSha256"] == data["sourceSha256"] == before["contentSha256"], reader
        assert state["progress"] == before["progress"], (reader, state["progress"], before["progress"])
        assert state["bookmarks"] == before["bookmarks"], (reader, state["bookmarks"], before["bookmarks"])
        assert state["notes"] == before["notes"], (reader, state["notes"], before["notes"])
        if reader == "alice":
            assert state["displayBookmarks"] == before["displayBookmarks"]
            assert expected["lateBookmark"] not in {m["id"] for m in state["bookmarks"]}
    checks["positionsKept"] = checks["bookmarksKept"] = checks["notesKept"] = True
    checks["originalsServedIntact"] = True
    checks["displaySeesReaderBookmarks"] = True
    checks["writeAfterSnapshotAbsent"] = True
    # The restored installation keeps working: a new note and a moved position are saved.
    progress, _ = wp.request(f"editions/{bob['edition']}/progress", session=sessions["bob"])
    moved, _ = wp.request(f"editions/{bob['edition']}/progress", method="PUT", session=sessions["bob"],
                          body={"href": progress["href"], "offset": progress["offset"] + 1},
                          headers={"WordPerch-Reader": bob["id"], "If-Match": f'"{progress["revision"]}"',
                                   "Idempotency-Key": token_urlsafe(20)})
    assert moved["revision"] == progress["revision"] + 1
    checks["newWritesAccepted"] = True
    return checks


def failure_cases(bundle, root, install, expected):
    """What an incomplete or damaged recovery set does. Nothing here touches the restored installation."""
    out = {}
    cases = root / "cases"
    cases.mkdir()

    def env_for(name, key):
        return server_env(install, cases / name / "state", cases / name / "state", key, root / "release/web", free_port())

    def attempt(name, mutate):
        copy = cases / name / "snapshot"
        shutil.copytree(bundle / "snapshot", copy)
        mutate(copy)
        env = env_for(name, root / "wordperch/key.tink")
        check = cli(install, env, "backup", "verify", copy, check=False)
        restore = cli(install, env, "backup", "restore", copy, cases / name / "restored", check=False)
        out[name] = {"verifyExit": check.returncode, "restoreExit": restore.returncode,
                     "destinationCreated": (cases / name / "restored").exists(),
                     "message": (restore.stderr.strip().splitlines() or [""])[-1][-160:]}
        assert check.returncode != 0 and restore.returncode != 0 and not out[name]["destinationCreated"], out[name]

    attempt("missingOriginal", lambda s: next((s / "originals").iterdir()).unlink())
    attempt("damagedOriginal", lambda s: next((s / "originals").iterdir()).write_bytes(b"not the original"))
    attempt("truncatedDatabase", lambda s: os.truncate(s / "wordperch.sqlite3", (s / "wordperch.sqlite3").stat().st_size // 2))
    attempt("missingManifest", lambda s: (s / "manifest.json").unlink())

    # A recovery set copied without one of its parts is caught before anything is restored.
    partial = cases / "partialSet"
    shutil.copytree(bundle, partial, ignore=shutil.ignore_patterns("media.tar"))
    try:
        check_recovery_set(partial)
        out["missingKavitaMedia"] = {"refused": False}
    except RuntimeError as error:
        out["missingKavitaMedia"] = {"refused": True, "message": str(error)[:160]}
    assert out["missingKavitaMedia"]["refused"]

    # The snapshot without its key, then with a different key.
    for name, key in (("missingKey", cases / "absent.tink"), ("differentKey", cases / "other.tink")):
        env = env_for(name, key)
        (cases / name / "plugins").mkdir(parents=True)
        cli(install, env, "backup", "restore", bundle / "snapshot", cases / name / "state")
        if name == "differentKey":
            cli(install, env, "admin", "init-key")
        log = cases / name / "server.log"
        process = subprocess.Popen([str(install / "bin/wordperch")], env=env, stdout=open(log, "w"),
                                   stderr=subprocess.STDOUT, start_new_session=True)
        wp = WordPerch(env["WORDPERCH_PORT"])
        result = {}
        try:
            wp.wait(process, 60)
            result["serverStarted"] = True
            reply, cookie = wp.sign_in("alice", status=(200, 401, 403, 409, 500, 503))
            result["readerSignIn"] = "accepted" if cookie else (reply or {}).get("code", "refused")
            if cookie:
                alice = expected["readers"]["alice"]
                place = f"editions/{alice['edition']}/progress"
                refusals = (200, 204, 400, 401, 403, 404, 409, 410, 422, 500, 503)

                def position():
                    state, _ = wp.request(place, session=cookie, status=refusals)
                    if state and state.get("offset") == alice["state"]["progress"]["offset"]:
                        return "kept"
                    return (state or {}).get("code") or "missing"

                result["positionAfterSignIn"] = position()
                linked, _ = wp.request("me/credentials/library/kavita", method="PUT", body={"secret": alice["key"]},
                                       session=cookie, status=refusals)
                result["connectingKavitaAgain"] = (linked or {}).get("code") or "accepted"
                result["positionAfterConnecting"] = position()
            with sqlite3.connect(f"file:{env['WORDPERCH_STATE_DIR']}/wordperch.sqlite3?mode=ro", uri=True) as db:
                kept = dict(db.execute("SELECT principal_id, max(utf16_offset) FROM reading_checkpoint GROUP BY 1"))
                result["positionsInTheDatabase"] = all(
                    kept.get(one["id"]) == one["state"]["progress"]["offset"] for one in expected["readers"].values())
            capabilities, _ = wp.request("capabilities")
            result["libraryConfigured"] = capabilities["libraryConfigured"]
        except RuntimeError as error:
            result["serverStarted"] = False
            result["message"] = str(error)
        finally:
            stop(process)
            lines = [line for line in log.read_text().splitlines() if line.strip()]
            if lines and not result.get("serverStarted"):
                result["log"] = lines[-1][-200:]
        out[name] = result

    changed = out["differentKey"]
    assert changed.get("positionsInTheDatabase"), changed
    assert changed.get("connectingKavitaAgain") == "accepted" and changed.get("positionAfterConnecting") == "kept", changed

    # The right key comes back after a reader connected again under the other one.
    env, log = env_for("differentKey", root / "wordperch/key.tink"), cases / "differentKey/right-key.log"
    process = subprocess.Popen([str(install / "bin/wordperch")], env=env, stdout=open(log, "w"),
                               stderr=subprocess.STDOUT, start_new_session=True)
    wp, alice, bob = WordPerch(env["WORDPERCH_PORT"]), expected["readers"]["alice"], expected["readers"]["bob"]

    def place(reader, session):
        state, _ = wp.request(f"editions/{reader['edition']}/progress", session=session, status=(200, 204, 401, 403, 404, 409, 503))
        return "kept" if (state or {}).get("offset") == reader["state"]["progress"]["offset"] else (state or {}).get("code") or "missing"

    try:
        wp.wait(process, 60)
        _, owner = wp.request("setup/claim", body={"code": cli(install, env, "admin", "recover").stdout.strip(),
                                                   "name": "Rehearsal owner"}, status=201)
        _, session = wp.enroll(owner, "bob", bob["id"])
        back = out["rightKeyBack"] = {"readerWhoChangedNothing": place(bob, session)}
        _, session = wp.sign_in("alice")
        back["readerWhoConnectedAgain"] = place(alice, session)
        wp.request("me/credentials/library/kavita", method="PUT", body={"secret": alice["key"]}, session=session)
        back["afterConnectingOnceMore"] = place(alice, session)
        assert back == {"readerWhoChangedNothing": "kept", "readerWhoConnectedAgain": "sign_in_required",
                        "afterConnectingOnceMore": "kept"}, back
    finally:
        stop(process)
    return out


def run_target(bundle, root):
    timings = {"start": time.monotonic()}
    expected = json.loads((bundle / "expected.json").read_text())
    files, size = check_recovery_set(bundle)
    timings["setChecked"] = time.monotonic()
    report = {"target": host_facts(), "recoverySet": {"files": files, "bytes": size}}
    processes = []
    try:
        kavita_process, report["kavita"] = restore_kavita(bundle, root, expected, timings)
        processes.append(kavita_process)
        wp, wp_process, install, env, report["wordperch"] = restore_wordperch(bundle, root, expected, timings)
        processes.append(wp_process)
        report["checks"] = verify_readers(wp, install, env, expected)
        timings["recovered"] = time.monotonic()
        report["target"]["kavita"] = report["kavita"]["version"]
        report["target"]["wordperchSchema"] = report["wordperch"]["schema"]
        stop(wp_process)
        report["incompleteBackups"] = failure_cases(bundle, root, install, expected)
    finally:
        for process in reversed(processes):
            stop(process)
    start = timings["start"]
    report["seconds"] = {name: round(value - start, 1) for name, value in timings.items() if name != "start"}
    return report


# ---------------------------------------------------------------- orchestration from this computer

def inventory(name):
    import tomllib
    path = Path(os.environ.get("WORDPERCH_MACHINES", Path.home() / ".config/wordperch/machines.toml"))
    machine = tomllib.loads(path.read_text()).get("machines", {}).get(name)
    if not machine:
        sys.exit(f"{name} isn't in {path}")
    if "no-dev" in machine.get("roles", []):
        sys.exit(f"{name} is marked no-dev.")
    return machine["ssh"]


def remote_ports(target):
    tables = subprocess.run([*SSH, target, "cat /proc/net/tcp /proc/net/tcp6"], capture_output=True, text=True, check=True).stdout
    return {int(row.split()[1].rsplit(":", 1)[1], 16) for row in tables.splitlines() if row.split()[3:4] == ["0A"]}


def local_rehearsal():
    with tempfile.TemporaryDirectory(prefix="wordperch-restore-") as scratch:
        root = Path(scratch)
        bundle = root / "bundle"
        target = root / "work"
        bundle.mkdir(mode=0o700)
        target.mkdir(mode=0o700)
        build_source(root / "source", bundle, free_port(), str(target / "kavita/media"))
        report = run_target(bundle, target)
        print(json.dumps({"checks": report["checks"],
                          "wordperch": report["wordperch"], "failureCases": sorted(report["incompleteBackups"])},
                         indent=2))


def rehearse(name, keep_local, packaged):
    target = inventory(name)
    busy = remote_ports(target)
    for _ in range(50):
        port = free_port()
        if port not in busy:
            break
    else:
        sys.exit("No loopback port is free on both hosts")
    run_id = token_urlsafe(6).lower().replace("-", "x").replace("_", "x")
    home = subprocess.run([*SSH, target, "printf %s \"$HOME\""], capture_output=True, text=True, check=True).stdout
    remote = f"{home}/wordperch-restore-{run_id}"
    report = {}
    with tempfile.TemporaryDirectory(prefix="wordperch-offhost-") as scratch:
        scratch = Path(scratch)
        os.chmod(scratch, 0o700)
        bundle = scratch / "bundle"
        bundle.mkdir(mode=0o700)
        expected = build_source(scratch / "source", bundle, port, f"{remote}/work/kavita/media", packaged)
        report["source"] = expected["source"]
        report["image"] = {"reference": expected["image"], "platform": expected["imagePlatform"]}
        report["snapshot"] = expected["snapshot"]
        try:
            subprocess.run([*SSH, target, f"mkdir -m 700 {shlex.quote(remote)}"], check=True)
            began = time.monotonic()
            subprocess.run(["rsync", "-a", "--chmod=Du=rwx,Dgo=,Fu=rw,Fgo=", "-e", " ".join(SSH), f"{bundle}/",
                            f"{target}:{remote}/bundle/"], check=True)
            subprocess.run(["rsync", "-a", "-e", " ".join(SSH), str(Path(__file__)), f"{target}:{remote}/offhost_restore.py"],
                           check=True)
            report["transferSeconds"] = round(time.monotonic() - began, 1)
            tools = '[ -f "$HOME/wordperch-tools/env.sh" ] && . "$HOME/wordperch-tools/env.sh"; '
            command = f"{tools}cd {shlex.quote(remote)} && python3 -I offhost_restore.py target bundle work"
            began = time.monotonic()
            ran = subprocess.run([*SSH, target, f"bash -lc {shlex.quote(command)}"], capture_output=True, text=True)
            report["targetWallSeconds"] = round(time.monotonic() - began, 1)
            if ran.returncode != 0:
                logs = subprocess.run([*SSH, target, f"tail -n 30 {remote}/work/kavita.log {remote}/work/wordperch.log 2>/dev/null"],
                                      capture_output=True, text=True).stdout
                print(ran.stdout[-4000:], ran.stderr[-4000:], logs[-4000:], sep="\n", file=sys.stderr)
                raise SystemExit(f"The restore on {name} failed (exit {ran.returncode})")
            report.update(json.loads(ran.stdout.strip().splitlines()[-1]))
        finally:
            if not keep_local:
                # The bracket keeps pkill from matching the shell that runs it.
                pattern = "[" + remote[0] + "]" + remote[1:] + "/"
                subprocess.run([*SSH, target, f"pkill -f {shlex.quote(pattern)}; rm -rf {shlex.quote(remote)}"],
                               capture_output=True)
                left = subprocess.run([*SSH, target, f"test -e {shlex.quote(remote)} && echo left || echo clean"],
                                      capture_output=True, text=True).stdout.strip()
                report["targetCleanedUp"] = left == "clean"
    report["source"].pop("seconds", None)
    print(json.dumps(report, indent=1))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="action", required=True)
    r = sub.add_parser("rehearse", help="Build the source here, restore on another host, then clean up")
    r.add_argument("--host", required=True, help="Machine name in the private inventory")
    r.add_argument("--keep", action="store_true", help="Leave the target directory in place for inspection")
    r.add_argument("--release", type=lambda path: Path(path).resolve(), help="An unpacked release to rehearse with, instead of this checkout's builds")
    sub.add_parser("local", help="Restore into a new temporary folder without contacting a second host")
    t = sub.add_parser("target", help="Restore a copied recovery set (runs on the target host)")
    t.add_argument("bundle", type=Path)
    t.add_argument("work", type=Path)
    arg = parser.parse_args()
    if arg.action == "rehearse":
        if not os.environ.get("WORDPERCH_OFFHOST_LOCKED"):
            # One restore per machine at a time, and never alongside a build holding the same machine.
            os.environ["WORDPERCH_OFFHOST_LOCKED"] = "1"
            os.execv(str(ROOT / "tools/dev/lock"), [str(ROOT / "tools/dev/lock"), f"machine-{arg.host}", "--",
                                                    sys.executable, "-I", *sys.argv])
        rehearse(arg.host, arg.keep, arg.release)
    elif arg.action == "local":
        local_rehearsal()
    else:
        bundle, work = arg.bundle.resolve(), arg.work.resolve()
        work.mkdir(mode=0o700)
        print(json.dumps(run_target(bundle, work)))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This rehearsal requires Python assertions")
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    main()
