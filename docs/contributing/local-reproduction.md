# Reproduce without private books or devices

> V1 reference for migration. For the current Compose apps and web checks, see [WordPerch 2.0](README.md#wordperch-20).

The examples use a fictional EPUB and separate loopback ports. Run from the repository root on a development machine. Keep the fixture database and browser storage separate from a personal library.

## Build a disposable EPUB and OPDS feed

Run in a terminal and keep it open. The script writes a three-chapter EPUB, its OPDS entry, and a gateway config in a new temporary directory. It asks you to copy the directory path to the next terminal. The access key is for this loopback example.

```sh
wp_demo_dir="$(mktemp -d)"
python3 - "$wp_demo_dir" <<'PY'
import json
from shutil import copyfile
import sys
import zipfile
from pathlib import Path

root = Path(sys.argv[1])
paragraph = "Mara kept a chart at the pier. Ada counted seven boats before dusk. The last boat carried the lamp home."
chapters = ["The Harbor", "The Chart", "The Return"]
book = root / "harbor-fixture.epub"
with zipfile.ZipFile(book, "w") as epub:
    epub.writestr("mimetype", "application/epub+zip")
    epub.writestr("META-INF/container.xml", '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    items = '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>'
    items += "".join(f'<item id="c{i}" href="chapter-{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(1, 4))
    spine = "".join(f'<itemref idref="c{i}"/>' for i in range(1, 4))
    metadata = '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="book-id">urn:wordperch:harbor-fixture</dc:identifier><dc:title>The Harbor Fixture</dc:title><dc:creator>Wordperch Test</dc:creator><dc:language>en</dc:language><meta property="dcterms:modified">2026-12-07T00:00:00Z</meta></metadata>'
    epub.writestr("book.opf", f'<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id">{metadata}<manifest>{items}</manifest><spine>{spine}</spine></package>')
    links = "".join(f'<li><a href="chapter-{i}.xhtml">{title}</a></li>' for i, title in enumerate(chapters, 1))
    epub.writestr("nav.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol>{links}</ol></nav></body></html>')
    for i, title in enumerate(chapters, 1):
        text = f'<p>{paragraph}</p>' * 12
        epub.writestr(f"chapter-{i}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title></head><body><h1>{title}</h1>{text}</body></html>')

acquisition = root / "chapter" / "21" / "download"
acquisition.parent.mkdir(parents=True)
copyfile(book, acquisition)

(root / "opds.xml").write_text(
    '<feed xmlns="http://www.w3.org/2005/Atom"><title>Wordperch demo</title>'
    '<entry><id>urn:wordperch:harbor-fixture</id><title>The Harbor Fixture</title>'
    '<author><name>Wordperch Test</name></author><category term="Fiction"/>'
    '<link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="/chapter/21/download"/>'
    '</entry></feed>', encoding="utf-8")
(root / "gateway.json").write_text(json.dumps({
    "FLOWREAD_OPDS": "http://127.0.0.1:8794/opds.xml",
    "FLOWREAD_DB": str(root / "demo.sqlite"),
    "FLOWREAD_PORT": "8795",
    "FLOWREAD_GATEWAY_TOKEN": "wordperch-loopback-demo",
    "FLOWREAD_TAILSCALE_LOGIN": "",
    "FLOWREAD_ALLOWED_ORIGINS": "http://127.0.0.1:5173",
}), encoding="utf-8")
print(root)
PY
python3 -m http.server 8794 --bind 127.0.0.1 --directory "$wp_demo_dir"
```

In another terminal, use the printed path. Run the reader in a third terminal.

```sh
FLOWREAD_CONFIG=/path/from/first/terminal/gateway.json python3 server/flowread.py
```

```sh
npm run dev -- --host 127.0.0.1 --strictPort
```

Open [the local reader](http://127.0.0.1:5173/?phone=1) in a separate profile. You can import the EPUB from the temp directory or choose a server source and connect to `http://127.0.0.1:8795` using the access key in the example. Confirm that **The Harbor Fixture** appears, download and turn a page, then pause and reopen at the saved point. Stop the test gateway and reopen the downloaded book while the Vite server is still running. To verify an offline reload of the shell itself, use the hosted service worker workflow in the [Surface guides](surfaces.md#browser-home-screen-and-standalone-iphone).

Inspect the gateway without relying on the UI:

```sh
wp_demo_gateway=http://127.0.0.1:8795
curl -fsS "$wp_demo_gateway/health"
curl -fsS -H 'Authorization: Bearer wordperch-loopback-demo' "$wp_demo_gateway/library"
```

The portable gateway tests in [test_flowread.py](../../server/test_flowread.py) exercise the same interface with stronger assertions, including range download, stale progress, origin checks, mirror and a simulated KOReader service. They are the better entry point when changing the API. The disposable demo has no AI credentials, prepared TV edition or speech model. Use the TV sample review or automated fixtures for those cases.

## Troubleshoot Even Simulator prerequisites on NixOS

The Linux simulator distributed with npm needs GTK 3, WebKitGTK 4.1 and related shared libraries. If it exits with `libgdk-3.so.0` or another missing soname, check the system loader and resolve the dependency before debugging Wordperch. On NixOS with a nixpkgs channel configured, this command supplies the libraries to one invocation. It does not change the system setup.

```sh
wp_sim_libs="$(nix-build --no-out-link -E 'with import <nixpkgs> {}; [ gtk3 gdk-pixbuf cairo glib webkitgtk_4_1 libsoup_3 alsa-lib ]' |
  awk '{ print $0 "/lib" }' | paste -sd: -)"
LD_LIBRARY_PATH="$wp_sim_libs${NIX_LD_LIBRARY_PATH:+:$NIX_LD_LIBRARY_PATH}" \
  npx --no-install evenhub-simulator --help
```

Keep the same command-scoped library prefix and replace `--help` with your Vite URL to start the GUI. Use port 5173 with the default `npm run simulate` entry. The browser-only harness works without the official binary. For the separate TV review and emulator see [Surface guides](surfaces.md#android-tv).

To check the Perch menu with the Even renderer, start the simulator at `http://127.0.0.1:5173/simulator/glasses/perch-menu.html` with `--automation-port 5415`, then run `python3 simulator/glasses/check-perch-menu.py --port 5415`. The script uses ImageMagick and Tesseract and writes captures under `build/perch-menu/`. Its fictional reader drives the shared Perch web host. It verifies eight menu, library and playback states, with Bluetooth and audio outside this fixture.
