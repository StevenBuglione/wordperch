"""Seal the Flutter reader shell. Verification is read-only, including on rollback."""
from base64 import b64encode
from concurrent.futures import ThreadPoolExecutor
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import sys


REQUIRED = {
    "index.html", "startup.js", "offline.js", "books.js", "voice.js", "alerts.js",
    "flutter_bootstrap.js", "main.dart.js", "assets/AssetManifest.bin.json",
    "assets/FontManifest.json", "canvaskit/canvaskit.js", "canvaskit/canvaskit.wasm",
    "manifest.webmanifest", "brand/tab-16.png", "brand/tab-32.png",
    "brand/apple-touch-icon.png", "brand/app-192.png", "brand/app-512.png", "brand/maskable-512.png",
}
COMPRESSED = {".js", ".wasm", ".ttf", ".otf"}
EXTRA_COMPRESSED = {".mjs", ".json", ".bin", ".webmanifest"}


def compressed(paths):
    # Older rollback artifacts shipped without compressed manifests.
    return COMPRESSED | EXTRA_COMPRESSED if "main.dart.wasm" in paths else COMPRESSED


def assets(root):
    """Derive the same allowlist from files at build and verification time.

    Never interpret a path from a service worker as a local file or a URL.
    """
    paths = REQUIRED.copy()
    paths.update(
        p.relative_to(root).as_posix()
        for p in (root / "assets").rglob("*")
        if p.is_file() and p.suffix in {".ttf", ".otf", ".bin", ".json", ".frag", ".svg"}
    )
    # Builds up to 258 have no typing.js, and stepping back to one of them verifies it with this file.
    index = root / "index.html"
    if index.is_file() and b'src="typing.js"' in index.read_bytes():
        paths.add("typing.js")
    # One script for each opening, in builds that have them.
    paths.update(p.relative_to(root).as_posix() for p in (root / "opening").glob("*.js"))
    for variant in ("chromium", "webparagraph"):
        for extension in ("js", "wasm"):
            name = f"canvaskit/{variant}/canvaskit.{extension}"
            if (root / name).is_file():
                paths.add(name)
    if (root / "main.dart.wasm").is_file() or (root / "main.dart.mjs").is_file():
        paths.update(("main.dart.wasm", "main.dart.mjs"))
        for engine in ("skwasm", "skwasm_heavy"):
            paths.update(f"canvaskit/{engine}.{ext}" for ext in ("js", "wasm"))
    # Only generated application chunks may join the offline shell.
    for path in root.iterdir():
        if re.fullmatch(r"main[.]dart[.]js_[0-9]+[.]part[.]js|(?:main[.]dart_)?module[0-9]+[.]wasm", path.name):
            paths.add(path.name)
    for name in paths:
        path = root / name
        if not re.fullmatch(r"[A-Za-z0-9_./-]+", name) or not path.is_file() or not path.stat().st_size:
            raise ValueError(f"Invalid or missing Flutter reader asset: {name}")
    return sorted(paths)


def fingerprint(root, paths, template):
    digest = sha256(json.dumps(paths).encode())
    for name in paths:
        raw = template if name == "index.html" else (root / name).read_bytes()
        digest.update(sha256(raw).digest())
    return digest.hexdigest()


def pins(root, paths):
    return {name: "sha256-" + b64encode(sha256((root / name).read_bytes()).digest()).decode()
            for name in paths}


def verify(root):
    """Require a production host and one complete, internally consistent release."""
    paths = assets(root)
    html = (root / "index.html").read_bytes()
    pattern = rb'<meta name="wordperch-shell" content="([0-9a-f]{64})">'
    releases = re.findall(pattern, html)
    if (len(releases) != 1 or b'<meta name="wordperch-flutter-reader" content="1">' not in html
            or b"wordperch-flutter-voice-lab" in html
            or b'flutter_bootstrap.js' not in html or b'wordperch.js' in html
            or (root / "wordperch.js").exists()):
        raise ValueError("Unexpected Flutter reader host")
    for name in ("index.html", "main.dart.js", "flutter_bootstrap.js"):
        data = (root / name).read_bytes()
        if any(marker in data for marker in (b"wpSelect", b"wpReview", b"wpVoice")):
            raise ValueError("Private preview detected in Flutter reader")
    release = fingerprint(root, paths, html.replace(releases[0], b"@RELEASE@", 1))
    worker = (root / "sw.js").read_text()
    if (releases[0].decode() != release or worker.count("const release = ") != 1
            or f"const release = '{release}';" not in worker or worker.count("const PATHS = ") != 1
            or f"const PATHS = {json.dumps(pins(root, paths))};" not in worker):
        raise ValueError("Flutter reader, cached assets and worker do not match")
    for name in paths:
        if Path(name).suffix in compressed(paths) and not (root / (name + ".gz")).is_file():
            raise ValueError(f"Missing compressed Flutter reader asset: {name}")
    return paths


def _compress_one(path, cache_dir):
    raw = path.read_bytes()
    archive = path.with_name(path.name + ".gz")
    if cache_dir is not None:
        digest = sha256(raw).hexdigest()
        cached = cache_dir / (digest + ".gz")
        if cached.is_file():
            shutil.copyfile(cached, archive)
            return
        data = gzip.compress(raw, compresslevel=6, mtime=0)
        archive.write_bytes(data)
        tmp = cache_dir / f"{digest}.{os.getpid()}.tmp"
        tmp.write_bytes(data)
        tmp.replace(cached)
        return
    archive.write_bytes(gzip.compress(raw, compresslevel=6, mtime=0))


def seal(root):
    paths = assets(root)
    index = root / "index.html"
    html = index.read_bytes()
    worker = root / "sw.js"
    template = worker.read_text()
    if not (html.count(b"@RELEASE@") == template.count("@DIGEST@") == template.count("/* @ASSETS@ */ {}") == 1):
        raise ValueError("Expected an unsealed Flutter reader")
    release = fingerprint(root, paths, html)
    cache_env = os.environ.get("WORDPERCH_GZIP_CACHE", "").strip()
    cache_dir = Path(cache_env) if cache_env else None
    if cache_dir is not None:
        cache_dir.mkdir(parents=True, exist_ok=True)
    exts = compressed(paths)
    to_compress = [root / name for name in paths if (root / name).suffix in exts]
    with ThreadPoolExecutor(max_workers=min(8, os.cpu_count() or 1)) as pool:
        list(pool.map(lambda p: _compress_one(p, cache_dir), to_compress))
    index.write_bytes(html.replace(b"@RELEASE@", release.encode()))
    worker.write_text(template.replace("@DIGEST@", release)
                      .replace("/* @ASSETS@ */ {}", json.dumps(pins(root, paths))))
    verify(root)


if __name__ == "__main__":
    seal(Path(sys.argv[1]))
