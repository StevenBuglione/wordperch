"""Pin an explicit list of public shell assets to this release's worker."""
from hashlib import sha256
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
worker = root / "sw.js"
paths = {
    "index.html", "startup.js", "offline.js", "books.js", "voice.js", "alerts.js",
    "flutter_bootstrap.js", "main.dart.js",
}
paths.update(
    p.relative_to(root).as_posix()
    for p in (root / "assets").rglob("*")
    if p.is_file() and p.suffix in {".ttf", ".otf", ".bin", ".json", ".frag"}
)
for variant in ("", "chromium/", "webparagraph/"):
    for extension in ("js", "wasm"):
        name = f"canvaskit/{variant}canvaskit.{extension}"
        if (root / name).is_file():
            paths.add(name)
assets = sorted(paths)
digest = sha256(json.dumps(assets).encode())
for name in assets:
    digest.update(sha256((root / name).read_bytes()).digest())
template = worker.read_text()
assert template.count("@DIGEST@") == template.count("/* @ASSETS@ */ []") == 1
worker.write_text(template.replace("@DIGEST@", digest.hexdigest())
                  .replace("/* @ASSETS@ */ []", json.dumps(assets)))
