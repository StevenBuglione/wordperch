"""Pin an explicit list of public shell assets to this release's worker."""
from base64 import b64encode
from hashlib import sha256
import gzip
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
worker = root / "sw.js"
paths = {
    "index.html", "startup.js", "offline.js", "books.js", "voice.js", "alerts.js",
    "flutter_bootstrap.js", "main.dart.js", "manifest.webmanifest",
    "brand/apple-touch-icon.png", "brand/tab-16.png", "brand/tab-32.png",
    "brand/app-192.png", "brand/app-512.png", "brand/maskable-512.png",
}
paths.update(
    p.relative_to(root).as_posix()
    for p in (root / "assets").rglob("*")
    if p.is_file() and p.suffix in {".ttf", ".otf", ".bin", ".json", ".frag", ".svg"}
)
for variant in ("", "chromium/", "webparagraph/"):
    for extension in ("js", "wasm"):
        name = f"canvaskit/{variant}canvaskit.{extension}"
        if (root / name).is_file():
            paths.add(name)
assets = sorted(paths)
digest = sha256(json.dumps(assets).encode())
for name in assets:
    path = root / name
    raw = path.read_bytes()
    digest.update(sha256(raw).digest())
    # Match the Kotlin release on the existing Ktor preCompressed route.
    # Only the uncompressed URL belongs in the offline manifest. Clients
    # without gzip support must still be able to fetch that representation.
    if path.suffix in {".js", ".wasm", ".ttf", ".otf"}:
        archive = path.with_name(path.name + ".gz")
        archive.write_bytes(gzip.compress(raw, compresslevel=9, mtime=0))
        if gzip.decompress(archive.read_bytes()) != raw:
            raise ValueError(f"Compressed reader asset failed verification: {name}")
index = root / "index.html"
html = index.read_text()
assert html.count("@RELEASE@") == 1
index.write_text(html.replace("@RELEASE@", digest.hexdigest()))

# Installation can overlap an update. Do not activate a mixture of builds.
integrity = {name: "sha256-" + b64encode(sha256((root / name).read_bytes()).digest()).decode()
             for name in assets}
template = worker.read_text()
assert template.count("@DIGEST@") == template.count("/* @ASSETS@ */ {}") == 1
worker.write_text(template.replace("@DIGEST@", digest.hexdigest())
                  .replace("/* @ASSETS@ */ {}", json.dumps(integrity)))
