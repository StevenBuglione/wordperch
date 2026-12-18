#!/usr/bin/env python3
"""Run a disposable WordPerch development stack: stock Kavita plus the real server.

Starts the pinned Kavita image with a small library of original sample books, creates a reader,
starts the packaged WordPerch server on loopback port 18791 (WORDPERCH_DEV_PORT), connects the library, and installs
and approves the Open Library plugin: the Kotlin server's JAR, and beside it the committed WebAssembly package
(plugins/open-library/openlibrary.wasm, #269), which only the Rust plugin host reads and which takes the JAR's id there. Devices reach it through `adb reverse` or an SSH tunnel,
so their requests come from the server's own loopback origin.

  ./gradlew :services:server:installDist :plugins:open-library:jar
  tools/dev/flutter-reader
  python3 -I tools/dev/stack.py --flutter  # runs until Ctrl-C, then removes everything

The stack only serves the verified Flutter reader. The server is the one WORDPERCH_TEST_SERVER names
(tests/integration/servers.py): the Rust server at WORDPERCH_RUST_SERVER by default, running the Kotlin server above as
its child until M10 slice S8, or the Kotlin server alone with `kotlin`. Only the Kotlin server needs the plugin's JAR.

With WORDPERCH_DEV_KAVITA=<origin> it starts only the server, for a Kavita you already run. The owner
claims the server with the code in .dev-stack/claim.code, then connects that Kavita on the owner page
with its key, so the key is typed by its owner and never passes through this script.

Each sample run creates a private temporary directory in .dev-stack-sample/ and prints
the server address and reader key path. Ctrl-C removes only that run's directory.
"""
import argparse
import io
import json
import os
import runpy
import shutil
import signal
import socket
import struct
import subprocess
import sys
import zlib
from html import escape
from pathlib import Path
from secrets import token_urlsafe
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from zipfile import ZIP_STORED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "integration"))
import kavita_contract as fixture  # noqa: E402
from servers import installed_server, server_kind  # noqa: E402

# A second stack can run beside the first with its own port and state, e.g. WORDPERCH_DEV_STATE=.dev-stack-sample.
STATE = ROOT / os.environ.get("WORDPERCH_DEV_STATE", ".dev-stack")
PORT = int(os.environ.get("WORDPERCH_DEV_PORT", "18791"))
# The household installation serves the reader and the paired TV's `adb reverse` tunnel on this port.
# Development never takes it, even while the household server is stopped for an update.
HOUSEHOLD_PORT = 18790
HOUSEHOLD = Path(os.environ.get("WORDPERCH_HOME", Path.home() / "wordperch-stable"))


def port_problem(port, household=HOUSEHOLD):
    """Why a development server must not start on [port], or None when the port is free to use."""
    if port == HOUSEHOLD_PORT and ((household / "start").exists() or (household / "server.env").exists()):
        return (f"Port {port} belongs to the household reader on this computer. "
                "Set WORDPERCH_DEV_PORT to another port, such as 18791.")
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        try:
            probe.bind(("127.0.0.1", port))
        except OSError:
            return f"Port {port} is already in use. Stop that server or set WORDPERCH_DEV_PORT to another port."
    return None

# Original sample books written for this stack: titles, authors and text are not real works.
SAMPLES = [
    ("The Lantern Keeper", "Maren Holt", (32, 58, 92), ("The Lantern Books", 1)),
    ("Salt and Cedar", "Ivo Brandt", (122, 74, 44)),
    ("A Map of Quiet Rooms", "Lena Ardent", (58, 86, 70)),
    ("The Glass Orchard", "Teodor Vane", (96, 52, 98), ("The Orchard Cycle", 1)),
    ("North of the Weir", "Hollis Grey", (40, 72, 104)),
    ("Small Hours", "June Okafor", (110, 90, 40)),
    ("The Cartographer's Daughter", "Ada Wren", (84, 44, 52)),
    ("Weather for Travellers", "Paul Ferris", (46, 96, 104)),
    # Second books, so the library has series of several books, as a real one does.
    ("The Harbour Clock", "Maren Holt", (66, 60, 104), ("The Lantern Books", 2)),
    ("Ember Season", "Teodor Vane", (120, 52, 70), ("The Orchard Cycle", 2)),
]
CHAPTER = [
    "The morning arrived slowly, the way it does in towns that have forgotten to hurry. {who} stood at the window and counted the boats that had not yet left the harbour.",
    "There had been a letter the night before, folded twice and sealed with wax the colour of old brick. It asked for nothing directly, which was how {who} knew it asked for a great deal.",
    "By noon the wind had turned. The market emptied of everything but gulls and the smell of rope, and the clock above the customs house stopped, as it did every spring, at a quarter past two.",
    "“You could stay,” said the woman who kept the lamps. “Most people find a reason.” {who} only smiled, because the reason had already been found, and it was the wrong one.",
    "That evening the lights came on along the quay one by one, and each of them seemed to wait for the next before it would shine properly.",
]


def png(width, height, rgb):
    """A plain cover: a vertical gradient from the book's colour to a darker shade."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = bytearray()
    for y in range(height):
        shade = 1 - 0.55 * y / height
        rows += b"\0" + bytes(int(c * shade) for c in rgb) * width
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))


def cover(title, author, rgb):
    """A typeset cover, title above and author below, when ImageMagick is on the PATH; else a plain one.

    The typeset cover shows in a screenshot that the app drew the server's image: the app's own
    placeholder sets the title alone on grey.
    """
    magick = shutil.which("magick")
    font = ROOT / "apps/flutter/assets/newsreader.ttf"
    if magick and font.exists():
        dark = tuple(int(c * 0.45) for c in rgb)
        try:
            return subprocess.run([
                magick, "-size", "400x600", f"gradient:rgb{rgb}-rgb{dark}",
                "(", "-size", "320x330", "-background", "none", "-fill", "#f4efe4", "-font", str(font), "-pointsize", "46",
                "-gravity", "center", f"caption:{title}", ")", "-gravity", "north", "-geometry", "+0+70", "-composite",
                "-fill", "#f4efe480", "-draw", "rectangle 170,446 230,448",
                "(", "-size", "320x60", "-background", "none", "-fill", "#e9e2d2", "-font", str(font), "-pointsize", "24",
                "-gravity", "center", f"caption:{author}", ")", "-gravity", "south", "-geometry", "+0+70", "-composite",
                "png:-",
            ], check=True, capture_output=True, timeout=60).stdout
        except (subprocess.SubprocessError, OSError):
            pass
    return png(400, 600, rgb)


def sample_epub(index, title, author, rgb, series=None):
    who = ["Edda", "Tomas", "Ilse", "Rafe", "Nell", "Oskar", "Wren", "Sabine"][index % 8]
    # One sample book carries the rich typography a real one has: an epigraph and a footnote (F-11).
    rich = title == "A Map of Quiet Rooms"
    chapters = []
    for number in range(1, 7):
        paragraphs = "".join(f"<p>{escape(p.format(who=who))}</p>" for p in CHAPTER) * 3
        opening = ""
        if rich and number == 1:
            opening = ('<blockquote epub:type="epigraph"><p>Every room keeps the shape of the last voice in it.</p>'
                       "<p>From the house ledger</p></blockquote>")
            first = escape(CHAPTER[0].format(who=who))
            noted = first + '<a epub:type="noteref" href="notes.xhtml#n1"><sup>1</sup></a>'
            paragraphs = paragraphs.replace(f"<p>{first}</p>", f"<p>{noted}</p>", 1)
        chapters.append((f"c{number}.xhtml", f"Chapter {number}",
                         f'<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">'
                         f"<head><title>Chapter {number}</title></head>"
                         f"<body><h1>Chapter {number}</h1>{opening}{paragraphs}</body></html>"))
    manifest = "".join(f'<item id="c{i}" href="{f}" media-type="application/xhtml+xml"/>' for i, (f, _, _) in enumerate(chapters, 1))
    notes = {}
    if rich:
        manifest += '<item id="notes" href="notes.xhtml" media-type="application/xhtml+xml"/>'
        notes["EPUB/notes.xhtml"] = ('<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">'
                                     '<head><title>Notes</title></head><body><aside epub:type="footnote" id="n1">'
                                     "<p>1. The ledger was kept by whoever held the key that year, and nobody kept it for long.</p>"
                                     "</aside></body></html>")
    spine = "".join(f'<itemref idref="c{i}"/>' for i in range(1, len(chapters) + 1))
    nav = "".join(f'<li><a href="{f}">{label}</a></li>' for f, label, _ in chapters)
    files = {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": fixture_container(),
        "EPUB/book.opf": f"""<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:wordperch:sample:{index}</dc:identifier>
<dc:title>{escape(title)}</dc:title><dc:creator>{escape(author)}</dc:creator><dc:language>en</dc:language>{series_meta(series)}
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/>{manifest}</manifest>
<spine>{spine}</spine></package>""",
        "EPUB/nav.xhtml": '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">'
                          f'<head><title>Contents</title></head><body><nav epub:type="toc"><ol>{nav}</ol></nav></body></html>',
        "EPUB/cover.png": cover(title, author, rgb),
        **{f"EPUB/{f}": body for f, _, body in chapters},
        **notes,
    }
    out = io.BytesIO()
    with ZipFile(out, "w", compression=ZIP_STORED) as archive:
        for name, body in files.items():
            entry = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, body.encode() if isinstance(body, str) else body)
    return out.getvalue()


def series_meta(series):
    """The series a sample belongs to, in the two forms readers look for: EPUB 3's collection and Calibre's."""
    if not series:
        return ""
    name, number = series
    return (f'\n<meta property="belongs-to-collection" id="series">{escape(name)}</meta>'
            f'<meta refines="#series" property="collection-type">series</meta>'
            f'<meta refines="#series" property="group-position">{number}</meta>'
            f'<meta name="calibre:series" content="{escape(name)}"/><meta name="calibre:series_index" content="{number}"/>')


def fixture_container():
    return ('<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
            '<rootfiles><rootfile full-path="EPUB/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')


def reader_build(root, *, recover=False):
    web = root / "apps/flutter/build/reader"
    if recover:
        return web  # The owner command runs without serving the reader.
    verify = runpy.run_path(str(root / "apps/flutter/tool/offline_shell.py"))["verify"]
    try:
        verify(web)
    except (OSError, ValueError) as error:
        sys.exit(f"Run tools/dev/flutter-reader first. {error}")
    return web


def server_env(web, state=STATE):
    return {
        **os.environ,
        "WORDPERCH_STATE_DIR": str(state / "state"),
        "WORDPERCH_ASSETS_DIR": str(state / "assets"),
        "WORDPERCH_KEY_FILE": str(state / "key.tink"),
        "WORDPERCH_PLUGINS_DIR": str(state / "plugins"),
        "WORDPERCH_KAVITA_URL": "",
        "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
        "WORDPERCH_ALLOW_READER_ADMISSION": "true",
        "WORDPERCH_BASE_PATH": "",
        "WORDPERCH_WEB_DIR": str(web),
        "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
        "WORDPERCH_PORT": str(PORT),
        "WORDPERCH_LOCAL_PORT": str(PORT),
        "WORDPERCH_PUBLIC_ORIGIN": "",
    }


def external(executable, kavita, web):
    """Only the server, for an existing Kavita: the owner claims it and connects Kavita on the owner page."""
    (STATE / "plugins").mkdir(parents=True)
    env = server_env(web)
    subprocess.run([str(executable), "admin", "init-key"], check=True, env=env)
    code = subprocess.check_output([str(executable), "admin", "claim"], text=True, env=env).strip()
    (STATE / "claim.code").write_text(code)
    os.chmod(STATE / "claim.code", 0o600)
    log = open(STATE / "server.log", "w")
    server = spawn(executable, env, log)
    try:
        info = {"server": f"http://127.0.0.1:{PORT}", "kavita": kavita, "claimCodeFile": str(STATE / "claim.code")}
        (STATE / "stack.json").write_text(json.dumps(info, indent=2))
        print(json.dumps(info, indent=2), flush=True)
        print(f"Server is up. Open http://127.0.0.1:{PORT}/ to claim it and connect {kavita}. Ctrl-C stops it.", flush=True)
        signal.sigwait({signal.SIGINT, signal.SIGTERM})
    finally:
        server.terminate()
        server.wait(10)


def spawn(executable, env, log):
    """Starts the server with SIGINT and SIGTERM unblocked. main() blocks them to wait for one, and a blocked mask
    survives exec: the JVM unblocks its own, but the Rust server would never see the terminate."""
    unblock = lambda: signal.pthread_sigmask(signal.SIG_UNBLOCK, {signal.SIGINT, signal.SIGTERM})  # noqa: E731
    return subprocess.Popen([str(executable)], env=env, stdout=log, stderr=subprocess.STDOUT, preexec_fn=unblock)


def main():
    parser = argparse.ArgumentParser(description="Start a disposable WordPerch development stack.")
    parser.add_argument("--flutter", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("action", nargs="?", choices=["recover"])
    args = parser.parse_args()
    # Recovering an owner code starts no server, so it needs no port.
    problem = None if args.action == "recover" else port_problem(PORT)
    if problem:
        sys.exit(problem)
    kotlin = ROOT / "services/server/build/install/wordperch/bin/wordperch"
    plugin = next((ROOT / "plugins/open-library/build/libs").glob("open-library*.jar"), None)
    if not kotlin.exists() or plugin is None and server_kind() == "kotlin":
        sys.exit("Build first: ./gradlew :services:server:installDist :plugins:open-library:jar")
    # Every server_env inherits the Rust server's WORDPERCH_KOTLIN_SERVER.
    executable = installed_server(os.environ, kotlin)
    web = reader_build(ROOT, recover=args.action == "recover")
    if args.action == "recover":
        # A one-time owner code for this stack, to sign in as the owner at /reader/#/setup.
        sys.exit(subprocess.run([str(executable), "admin", "recover"], env=server_env(web)).returncode)
    kavita = os.environ.get("WORDPERCH_DEV_KAVITA", "").strip().rstrip("/")
    if kavita:
        # Keep the state of an earlier run against the same Kavita, so readers stay signed in.
        previous = STATE / "stack.json"
        if previous.exists() and json.loads(previous.read_text()).get("kavita") == kavita:
            (STATE / "plugins").mkdir(exist_ok=True)
            env = server_env(web)
            log = open(STATE / "server.log", "a")
            server = spawn(executable, env, log)
            print(f"Server is up again for {kavita}. Ctrl-C stops it.", flush=True)
            try:
                signal.sigwait({signal.SIGINT, signal.SIGTERM})
            finally:
                server.terminate()
                server.wait(10)
            return
        if STATE.exists() and any(STATE.iterdir()):
            sys.exit("This development directory contains another installation. Set WORDPERCH_DEV_STATE to a fresh path.")
        return external(executable, kavita, web)

    # Sample data must never replace a personal library or another running stack.
    parent = ROOT / os.environ.get("WORDPERCH_DEV_STATE", ".dev-stack-sample")
    parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="run-", dir=parent) as scratch:
        sample(executable, plugin, web, Path(scratch))


def sample(executable, plugin, web, state):
    library = state / "library" / "Classics"
    for index, (title, author, rgb, *rest) in enumerate(SAMPLES):
        series = rest[0] if rest else None
        # The books of a series share a folder, as Kavita expects.
        path = library / (series[0] if series else title) / f"{title}.epub"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(sample_epub(index, title, author, rgb, series))

    label = "org.wordperch.devstack=" + token_urlsafe(8)
    container = fixture.docker("run", "--rm", "-d", "--label", label, "-p", "127.0.0.1::5000",
                               "--mount", f"type=bind,source={state / 'library'},target=/books,readonly",
                               "--tmpfs", "/kavita/config:rw", "-e", "TZ=UTC", fixture.IMAGE)
    server = None
    try:
        kavita_port = fixture.docker("port", container, "5000/tcp").removeprefix("127.0.0.1:")
        api = fixture.Kavita(kavita_port)
        api.wait()
        admin = api.call("Account/register", body={
            "username": "devadmin", "email": "admin@wordperch.test", "password": "Wp!Admin-9-" + token_urlsafe(24),
        })["token"]
        classics = fixture.library(api, admin, "Classics")
        api.call("Library/scan", auth=admin, method="POST", query={"libraryId": classics, "force": "true"}, status=(200, 204))
        fixture.wait_for_catalog(api, admin, [classics])
        _, reader_key, _ = fixture.create_reader(api, admin, "ada", [classics], True)
        (state / "reader.key").write_text(reader_key)
        os.chmod(state / "reader.key", 0o600)

        env = server_env(web, state)
        (state / "plugins").mkdir(parents=True)
        subprocess.run([str(executable), "admin", "init-key"], check=True, env=env)
        code = subprocess.check_output([str(executable), "admin", "claim"], text=True, env=env).strip()
        log = open(state / "server.log", "w")
        server = spawn(executable, env, log)
        wp = fixture.WordPerch(PORT)
        wp.origin = wp.origin.removesuffix("/private")
        until = monotonic() + 30
        while True:
            try:
                wp.request("setup/status")
                break
            except Exception:
                if monotonic() > until or server.poll() is not None:
                    raise RuntimeError("WordPerch did not start on the sample port")
                sleep(0.3)
        _, owner = wp.request("setup/claim", body={"code": code, "name": "Owner"}, status=201)
        wp.request("admin/library", body={"origin": api.origin, "authKey": reader_key}, session=owner)
        (state / "owner.cookie").write_text(owner)
        os.chmod(state / "owner.cookie", 0o600)

        # The plugin goes in by copying it to the plugins directory, then the owner approves it. Kotlin reads only
        # `*.jar`; the Rust host reads the `.wasm` and keeps the same cache rows.
        if plugin is not None:
            shutil.copy(plugin, state / "plugins" / "openlibrary.jar")
        shutil.copy(ROOT / "plugins/open-library/openlibrary.wasm", state / "plugins" / "openlibrary.wasm")
        until = monotonic() + 15
        while True:
            listed, _ = wp.request("admin/plugins", session=owner)
            # The Rust host also lists the JAR, as FAILED; the plugin to approve is the one awaiting approval.
            found = next((p for p in listed["plugins"] if p["id"] == "openlibrary" and p.get("status") == "AWAITING_APPROVAL"), None)
            if found:
                break
            if monotonic() > until:
                raise RuntimeError("The plugin was not picked up")
            sleep(0.5)
        wp.request("admin/plugins/openlibrary/approve", body={"permissions": found["permissions"]}, session=owner)

        info = {"server": f"http://127.0.0.1:{PORT}", "kavita": api.origin, "readerKeyFile": str(state / "reader.key"),
                "ownerCookieFile": str(state / "owner.cookie"), "books": [s[0] for s in SAMPLES]}
        (state / "stack.json").write_text(json.dumps(info, indent=2))
        print(json.dumps(info, indent=2), flush=True)
        print("Stack is up. Ctrl-C stops it.", flush=True)
        signal.sigwait({signal.SIGINT, signal.SIGTERM})
    finally:
        if server is not None:
            server.terminate()
            server.wait(10)
        fixture.docker("stop", "-t", "5", container)


if __name__ == "__main__":
    signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGINT, signal.SIGTERM})
    main()
