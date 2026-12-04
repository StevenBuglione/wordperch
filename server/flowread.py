"""Private Wordperch gateway. Run on loopback behind an HTTPS proxy or Tailscale Serve."""
import hashlib
import hmac
import io
import json
import math
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import threading
import time
import urllib.parse as url
import urllib.request as http
import xml.etree.ElementTree as ET
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from voice import MAX_CLIP_BYTES, MIN_CLIP_BYTES, transcribe
from widget_art import progress_ring

if config_path := os.environ.get("FLOWREAD_CONFIG"):
    with open(config_path, encoding="utf-8") as configuration:
        os.environ.update(json.load(configuration))

OPDS = os.environ["FLOWREAD_OPDS"]
OPDS_USER = os.environ.get("FLOWREAD_OPDS_USER")
OPDS_PASSWORD = os.environ.get("FLOWREAD_OPDS_PASSWORD", "")
TAILSCALE_LOGIN = os.environ.get("FLOWREAD_TAILSCALE_LOGIN", "").strip()
GATEWAY_TOKEN = os.environ.get("FLOWREAD_GATEWAY_TOKEN", "").strip()
if not TAILSCALE_LOGIN and not GATEWAY_TOKEN:
    raise ValueError("Configure FLOWREAD_TAILSCALE_LOGIN or FLOWREAD_GATEWAY_TOKEN")
ALLOWED_ORIGINS = set(os.environ.get("FLOWREAD_ALLOWED_ORIGINS", "capacitor://localhost").split())
VOICE_EXECUTABLE = os.environ.get("FLOWREAD_VOICE_EXECUTABLE")
VOICE_MODEL = os.environ.get("FLOWREAD_VOICE_MODEL")
DB = os.environ.get("FLOWREAD_DB", "flowread.sqlite3")
ORIGIN = url.urlsplit(OPDS)
SYNC_BASE = os.environ.get("FLOWREAD_KOSYNC_URL")
SYNC_USER = os.environ.get("FLOWREAD_KOSYNC_USER")
SYNC_KEY = os.environ.get("FLOWREAD_KOSYNC_KEY")
ATOM = "{http://www.w3.org/2005/Atom}"
WEB_ROOT = Path(os.environ["FLOWREAD_WEB_ROOT"]) if "FLOWREAD_WEB_ROOT" in os.environ else None
MAX_BOOK = 30 * 1024 * 1024
cache_lock = threading.Lock()
catalog = {}
catalog_time = 0
frames = {}
frame_change = threading.Condition()

def database():
    db = sqlite3.connect(DB)
    db.row_factory = sqlite3.Row
    db.execute("CREATE TABLE IF NOT EXISTS books (id TEXT PRIMARY KEY, sha TEXT, md5 TEXT, spine INTEGER)")
    db.execute("CREATE TABLE IF NOT EXISTS progress (id TEXT PRIMARY KEY, payload TEXT NOT NULL)")
    return db

def widget_label(value, limit):
    label = " ".join(value.split()) if isinstance(value, str) else ""
    return label if len(label) <= limit else label[:limit - 1].rstrip() + "…"

def recent_bookmarks(limit):
    with database() as db:
        rows = db.execute("""
            SELECT progress.id, payload FROM progress JOIN books USING (id)
            WHERE json_extract(payload, '$.edition') = books.sha
            ORDER BY CAST(json_extract(payload, '$.savedAt') AS INTEGER) DESC, progress.id
            LIMIT ?
        """, (limit,)).fetchall()
    return [(row["id"], json.loads(row["payload"])) for row in rows]

def widget_data():
    bookmarks = recent_bookmarks(3)
    if not bookmarks:
        return {"title": "Open a book to begin", "chapter": "", "progress": "", "recent": "",
                "progressCaption": "", "ring": progress_ring(0)}
    titles = catalog
    if any(not bookmark.get("title") for _, bookmark in bookmarks) and not titles:
        try:
            titles = read_catalog()
        except (OSError, ValueError, ET.ParseError):
            pass

    def title(identifier, bookmark, limit):
        return widget_label(bookmark.get("title") or titles.get(identifier, {}).get("title") or "Untitled", limit)

    identifier, current = bookmarks[0]
    recent = [title(book_id, bookmark, 36) for book_id, bookmark in bookmarks[1:]]
    finished = current.get("complete")
    percent = 100 if finished else round(100 * current["fraction"])
    return {"title": title(identifier, current, 54), "chapter": widget_label(current.get("chapter"), 38),
            "progress": "Finished" if finished else f"{percent}% of book",
            "progressCaption": "Finished" if finished else f"{percent}% read", "ring": progress_ring(percent),
            "recent": "\n".join(["Recently read", *recent]) if recent else ""}

def kavita_url(href, base=OPDS):
    target = url.urlsplit(url.urljoin(base, href))
    if target.netloc != ORIGIN.netloc or target.scheme != ORIGIN.scheme:
        raise ValueError("Unexpected library host")
    return target.geturl()

class SameOriginRedirect(http.HTTPRedirectHandler):
    def redirect_request(self, request, fd, code, message, headers, new_url):
        return super().redirect_request(request, fd, code, message, headers, kavita_url(new_url))

auth = http.HTTPPasswordMgrWithDefaultRealm()
if OPDS_USER:
    auth.add_password(None, f"{ORIGIN.scheme}://{ORIGIN.netloc}/", OPDS_USER, OPDS_PASSWORD)
opener = http.build_opener(SameOriginRedirect(), http.HTTPBasicAuthHandler(auth), http.HTTPDigestAuthHandler(auth))

def epub_entry_id(target, entry):
    path = url.urlsplit(target).path
    if match := re.search(r"/chapter/(\d+)(?:/|$)", path):
        return match[1]
    if re.search(r"/get/epub/\d+(?:/[^/]+)?/?$", path):
        # Calibre book numbers are local to each library. Namespace them for the existing numeric API.
        identity = f"{path}:{entry.findtext(ATOM + 'id', '')}"
        return str(int.from_bytes(hashlib.sha256(identity.encode()).digest()[:12], "big"))
    return None

def calibre_title_feed(root):
    # The first branch in a Calibre navigation feed is enough if it is the title index.
    # Its stable route marker is the hex-encoded sort spec, independent of UI language.
    for link in root.findall(ATOM + "entry/" + ATOM + "link"):
        href = link.get("href", "")
        match = re.search(r"/opds/navcatalog/([0-9a-fA-F]+)$", url.urlsplit(href).path)
        if match and match[1].lower() == b"Otitle".hex():
            return href
    return None

def fetch(href, limit, headers=None, body=None, method=None):
    request = http.Request(kavita_url(href), data=body, headers=headers or {}, method=method)
    with opener.open(request, timeout=20) as response:
        data = response.read(limit + 1)
        if len(data) > limit:
            raise ValueError("Download is too large")
        return data, response.headers.get_content_type()

def read_catalog():
    global catalog, catalog_time
    with cache_lock:
        if catalog and time.monotonic() - catalog_time < 60:
            return catalog
        seen, entries = set(), {}
        def walk(href, depth=0, root=None):
            if href in seen or depth > 12 or len(seen) >= 2000:
                return
            seen.add(href)
            if root is None:
                root = ET.fromstring(fetch(href, 3 * 1024 * 1024)[0])
            if root.tag != ATOM + "feed":
                raise ValueError("Unexpected OPDS response")
            for entry in root.findall(ATOM + "entry"):
                links = entry.findall(ATOM + "link")
                acquisition = next((l for l in links if "acquisition" in l.get("rel", "") and
                                    "epub" in l.get("type", "") and l.get("href")), None)
                if acquisition is not None:
                    target = kavita_url(acquisition.get("href"), href)
                    identifier = epub_entry_id(target, entry)
                    if identifier is None:
                        continue
                    cover = next((l for l in links if l.get("rel", "").endswith("/image/thumbnail") and l.get("href")), None)
                    if cover is None:
                        cover = next((l for l in links if l.get("rel", "").endswith("/image") and l.get("href")), None)
                    entries[identifier] = {
                        "id": identifier, "title": entry.findtext(ATOM + "title") or "Untitled",
                        "author": entry.findtext(ATOM + "author/" + ATOM + "name") or "",
                        "download": target,
                        "cover": kavita_url(cover.get("href"), href) if cover is not None else None,
                    }
                else:
                    navigation = next((l for l in links if l.get("href") and
                                       "atom+xml" in l.get("type", "") and
                                       l.get("rel") not in ("up", "self", "search")), None)
                    if navigation is not None:
                        walk(kavita_url(navigation.get("href"), href), depth + 1)
            for l in root.findall(ATOM + "link"):
                if l.get("rel") == "next" and l.get("href"):
                    walk(kavita_url(l.get("href"), href), depth)
        root = ET.fromstring(fetch(OPDS, 3 * 1024 * 1024)[0])
        all_libraries = next((l for l in root.iter(ATOM + "link") if
                              re.search(r"/libraries(?:/|$)", url.urlsplit(l.get("href", "")).path, re.I)), None)
        if all_libraries is not None:
            walk(kavita_url(all_libraries.get("href")))
        elif title_feed := calibre_title_feed(root):
            walk(kavita_url(title_feed), 1)
        else:
            walk(OPDS, root=root)
        catalog, catalog_time = entries, time.monotonic()
        return entries

def partial_md5(data):
    digest = hashlib.md5(usedforsecurity=False)
    for offset in (0, *(1024 << (2 * i) for i in range(11))):
        sample = data[offset:offset + 1024]
        if not sample:
            break
        digest.update(sample)
    return digest.hexdigest().upper()

def epub_spine_count(data):
    with zipfile.ZipFile(io.BytesIO(data)) as epub:
        container = ET.fromstring(epub.read("META-INF/container.xml"))
        root = container.find(".//{*}rootfile")
        if root is None:
            raise ValueError("Missing EPUB package")
        package = epub.getinfo(root.attrib["full-path"])
        if package.file_size > 2 * 1024 * 1024:
            raise ValueError("EPUB package is too large")
        return len(ET.fromstring(epub.read(package)).findall(".//{*}spine/{*}itemref"))

def sync_kavita(entry, locator, previous):
    if not SYNC_BASE or not SYNC_USER or not SYNC_KEY:
        return False
    if previous and previous.get("spine") == locator["spine"] and previous.get("kavitaSynced"):
        return True
    payload = json.dumps({"document": entry["md5"], "progress": f'#_doc_fragment_{locator["spine"]}',
                          "percentage": locator["fraction"], "device": "Wordperch", "device_id": "flowread-ios"}).encode()
    fetch(SYNC_BASE + "/syncs/progress", 1024 * 1024,
          {"x-auth-user": SYNC_USER, "x-auth-key": SYNC_KEY, "Content-Type": "application/json",
           "Accept": "application/vnd.koreader.v1+json"}, payload, "PUT")
    return True

def get_kavita(entry):
    if not SYNC_BASE or not SYNC_USER or not SYNC_KEY:
        return None
    try:
        raw, _ = fetch(SYNC_BASE + "/syncs/progress/" + entry["md5"], 1024 * 1024,
                       {"x-auth-user": SYNC_USER, "x-auth-key": SYNC_KEY,
                        "Accept": "application/vnd.koreader.v1+json"})
        data = json.loads(raw)
        marker = re.search(r"(?:DocFragment\[|#_doc_fragment_?)(\d+)", data.get("progress") or "")
        if marker:
            return {"spine": int(marker[1]), "device": data.get("device"), "timestamp": data.get("timestamp")}
    except (OSError, ValueError):
        pass
    return None

class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def respond(self, status, data=b"", media="application/json", extra=None):
        if isinstance(data, (list, dict)):
            data = json.dumps(data, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", media)
        self.send_header("Content-Length", len(data))
        self.send_header("Cache-Control", "no-store")
        origin = self.headers.get("Origin")
        if origin in ALLOWED_ORIGINS:
            self.send_header("Access-Control-Allow-Origin", origin)
            self.send_header("Access-Control-Allow-Headers", "Authorization, Content-Type")
            self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        self.send_header("Vary", "Origin")
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if data:
            self.wfile.write(data)

    def do_OPTIONS(self):
        if self.headers.get("Origin") in ALLOWED_ORIGINS:
            return self.respond(204)
        self.respond(403, {"error": "This app origin cannot access Wordperch."})

    def do_GET(self):
        self.dispatch("GET")

    def do_POST(self):
        self.dispatch("POST")

    def authorized(self):
        # A trusted Tailscale Serve proxy strips incoming identity headers and sets its own.
        if TAILSCALE_LOGIN and self.headers.get_all("Tailscale-User-Login") == [TAILSCALE_LOGIN]:
            return True
        authorization = self.headers.get_all("Authorization", [])
        return bool(GATEWAY_TOKEN and len(authorization) == 1 and
                    hmac.compare_digest(authorization[0].encode(), ("Bearer " + GATEWAY_TOKEN).encode()))

    def dispatch(self, method):
        try:
            path = url.urlsplit(self.path)
            path = path._replace(path=path.path.removeprefix("/flowread"))
            if method == "GET" and WEB_ROOT is not None and path.path.startswith("/reader/"):
                return self.reader_asset(path.path.removeprefix("/reader/"))
            if path.path == "/health" and method == "GET":
                return self.respond(200, {"ok": True})
            if not self.authorized():
                if GATEWAY_TOKEN:
                    return self.respond(401, {"error": "Enter a valid gateway access key in Wordperch settings."})
                return self.respond(403, {"error": "Connect to Tailscale with your library owner's account."})
            origin = self.headers.get("Origin")
            if (origin is not None and origin not in ALLOWED_ORIGINS) or (
                origin is None and self.headers.get("Sec-Fetch-Site") == "cross-site"
            ):
                return self.respond(403, {"error": "This app origin cannot access Wordperch."})
            if path.path == "/voice-search" and method == "POST":
                return self.voice_search()
            if method == "POST" and self.headers.get_content_type() != "application/json":
                return self.respond(415, {"error": "Send a JSON request."})
            if path.path == "/library" and method == "GET":
                return self.respond(200, [
                    {**{k: book[k] for k in ("id", "title", "author")}, "cover": bool(book["cover"])}
                    for book in sorted(read_catalog().values(), key=lambda b: b["title"].casefold())
                ])
            if path.path == "/widget" and method == "GET":
                return self.respond(200, widget_data())
            if path.path == "/resume" and method == "GET":
                recent = recent_bookmarks(1)
                if not recent:
                    return self.respond(204)
                identifier, position = recent[0]
                return self.respond(200, {**position, "id": identifier})
            matched = re.fullmatch(r"/(books|covers|progress)/(\d+)", path.path)
            if path.path == "/session":
                return self.session(method, path.query)
            if not matched:
                return self.respond(404, {"error": "Unknown library route"})
            kind, identifier = matched.groups()
            if kind == "progress":
                return self.progress(method, identifier)
            book = read_catalog().get(identifier)
            if method != "GET" or not book:
                return self.respond(404, {"error": "Book not found"})
            if kind == "covers":
                if not book["cover"]:
                    return self.respond(404, {"error": "Cover not found"})
                data, media = fetch(book["cover"], 2 * 1024 * 1024)
                if media not in ("image/jpeg", "image/png", "image/webp", "image/gif", "image/avif"):
                    raise ValueError("Unsupported cover format")
                return self.respond(200, data, media)
            data, _ = fetch(book["download"], MAX_BOOK)
            sha = hashlib.sha256(data).hexdigest()
            with database() as db:
                db.execute("INSERT OR REPLACE INTO books VALUES (?, ?, ?, ?)",
                           (identifier, sha, partial_md5(data), epub_spine_count(data)))
            self.respond(200, data, "application/epub+zip", {"X-FlowRead-Edition": sha,
                         "Access-Control-Expose-Headers": "X-FlowRead-Edition"})
        except (BrokenPipeError, ConnectionResetError):
            pass
        except (ValueError, KeyError, TypeError, OverflowError, zipfile.BadZipFile):
            self.respond(400, {"error": "The library returned an unusable book or request"})
        except (OSError, ET.ParseError, sqlite3.Error):
            self.respond(502, {"error": "The library is temporarily unavailable"})

    def voice_search(self):
        if not VOICE_EXECUTABLE or not VOICE_MODEL:
            return self.respond(503, {"error": "Voice search is unavailable."})
        if self.headers.get_content_type() != "application/octet-stream":
            return self.respond(415, {"error": "Expected microphone audio."})
        length = int(self.headers.get("Content-Length", "0"))
        if length % 2 or not MIN_CLIP_BYTES <= length <= MAX_CLIP_BYTES:
            return self.respond(400, {"error": "Say a title or author, then tap to search."})
        try:
            self.connection.settimeout(8)
            pcm = self.rfile.read(length)
            if len(pcm) != length:
                return self.respond(400, {"error": "The microphone clip was incomplete."})
            result = transcribe(pcm, VOICE_EXECUTABLE, VOICE_MODEL)
        except RuntimeError as error:
            return self.respond(429, {"error": str(error)})
        except (OSError, subprocess.SubprocessError):
            return self.respond(503, {"error": "Voice search couldn’t transcribe that clip. Try again."})
        return self.respond(200, {"query": result})

    def reader_asset(self, filename):
        filename = filename or "index.html"
        types = {"html": "text/html", "js": "text/javascript", "css": "text/css",
                 "png": "image/png", "woff2": "font/woff2", "webmanifest": "application/manifest+json"}
        if not re.fullmatch(r"(?:assets/)?[A-Za-z0-9_.-]+\.(?:html|js|css|png|woff2|webmanifest)", filename):
            return self.respond(404, {"error": "Reader asset not found"})
        target = WEB_ROOT / filename
        if not target.is_file():
            return self.respond(404, {"error": "Reader asset not found"})
        data = target.read_bytes()
        if filename == "sw.js":
            index_revision = hashlib.sha256((WEB_ROOT / "index.html").read_bytes()).hexdigest()
            data += f"\n// Reader revision {index_revision}\n".encode()
        self.respond(200, data, types[target.suffix[1:]])

    def payload(self):
        length = int(self.headers.get("Content-Length", "0"))
        if not 0 < length <= 4096:
            raise ValueError
        value = json.loads(self.rfile.read(length))
        if not isinstance(value, dict):
            raise ValueError
        return value

    def progress(self, method, identifier):
        with database() as db:
            entry = db.execute("SELECT * FROM books WHERE id = ?", (identifier,)).fetchone()
            row = db.execute("SELECT payload FROM progress WHERE id = ?", (identifier,)).fetchone()
            previous = json.loads(row["payload"]) if row else None
            if entry is None:
                return self.respond(404, {"error": "Download this edition first"})
            if previous and previous.get("edition") != entry["sha"]:
                previous = None
            if method == "GET":
                return self.respond(200, {"exact": previous, "kavita": get_kavita(entry)})
            value = self.payload()
            if (value["edition"] != entry["sha"] or not 1 <= value["spine"] <= entry["spine"]
                    or not 0 <= value["index"] <= 10_000_000 or not 0 <= value["fraction"] <= 1
                    or not math.isfinite(value["wpm"]) or value["wpm"] < 100):
                raise ValueError
            db.execute("BEGIN IMMEDIATE")
            current = db.execute("SELECT payload FROM progress WHERE id = ?", (identifier,)).fetchone()
            if current:
                current = json.loads(current["payload"])
                if current.get("edition") == value["edition"] and current["savedAt"] > value["savedAt"]:
                    return self.respond(409, {"error": "A newer position is saved", "exact": current})
                previous = current if current.get("edition") == value["edition"] else None
            for field, limit in (("title", 180), ("chapter", 140)):
                label = widget_label(value.get(field), limit)
                if not label and previous and (field == "title" or previous["index"] == value["index"]):
                    label = previous.get(field, "")
                if label:
                    value[field] = label
                else:
                    value.pop(field, None)
            try:
                value["kavitaSynced"] = sync_kavita(entry, value, previous)
            except (OSError, ValueError):
                value["kavitaSynced"] = False
            db.execute("INSERT OR REPLACE INTO progress VALUES (?, ?)", (identifier, json.dumps(value)))
        self.respond(200, value)

    def session(self, method, query):
        with frame_change:
            if method == "POST":
                frame = self.payload()
                if not re.fullmatch(r"\d+", frame["id"]) or not 0 <= frame["index"] <= 10_000_000:
                    raise ValueError
                if not re.fullmatch(r"[0-9a-f]{64}", frame["edition"]):
                    raise ValueError
                frame["time"] = time.time_ns()
                frames["active"] = frame
                frame_change.notify_all()
                return self.respond(200, {"ok": True})
            after = int(url.parse_qs(query).get("after", ["0"])[0])
            frame_change.wait_for(lambda: frames.get("active", {}).get("time", 0) > after, timeout=7)
            frame = frames.get("active")
            if frame and frame["time"] // 10**9 + 20 >= time.time() and frame["time"] > after:
                return self.respond(200, {**frame, "time": str(frame["time"])})
            return self.respond(204)

if __name__ == "__main__":
    database().close()
    ThreadingHTTPServer(("127.0.0.1", int(os.environ.get("FLOWREAD_PORT", 8785))), Handler).serve_forever()
