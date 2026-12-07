"""Private Wordperch gateway. Run on loopback behind an HTTPS proxy or Tailscale Serve."""
from base64 import b64decode, b64encode
from concurrent.futures import ThreadPoolExecutor, TimeoutError as FutureTimeout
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
import sys
import threading
import time
import uuid
import urllib.parse as url
import tv_editions
import diagnostics
from perch_link import PerchLink
from reader_tools import ReaderTools
from ai_cli import CliError
import urllib.request as http
import xml.etree.ElementTree as ET
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from voice import MAX_ASSISTANT_BYTES, MAX_CLIP_BYTES, MIN_CLIP_BYTES, conversation_transcript, transcribe
from widget_art import EMPTY_COVER, cover_payload, embedded_jacket, progress_ring
from reader_epub import ReaderCopies, chapter_excerpt
from notebook import Vault, assistant, assistant_options, chapter_quiz, AssistantError
from dictations import Dictations, MAX_PCM, MAX_HEADER
from live_voice import VoiceError, append_voice, begin_voice, end_voice, keep_voice
from live_voice_relay import issue_media, media_bytes
from perch_speech import prewarm, stream_reply
from assistant_stt_vosk import StreamingRecognition
from voice_receiver import receivers, device_scope
from tv_workspace import Workspace, TVError
from tv_live import LiveError

if config_path := os.environ.get("FLOWREAD_CONFIG"):
    with open(config_path, encoding="utf-8") as configuration:
        config = json.load(configuration)
        if isinstance(config.get("WORDPERCH_AI_CLI_PROFILES"), dict):
            config["WORDPERCH_AI_CLI_PROFILES"] = json.dumps(config["WORDPERCH_AI_CLI_PROFILES"])
        os.environ.update(config)

OPDS = os.environ["FLOWREAD_OPDS"]
OPDS_USER = os.environ.get("FLOWREAD_OPDS_USER")
OPDS_PASSWORD = os.environ.get("FLOWREAD_OPDS_PASSWORD", "")
TAILSCALE_LOGIN = os.environ.get("FLOWREAD_TAILSCALE_LOGIN", "").strip()
GATEWAY_TOKEN = os.environ.get("FLOWREAD_GATEWAY_TOKEN", "").strip()
if not TAILSCALE_LOGIN and not GATEWAY_TOKEN:
    raise ValueError("Configure FLOWREAD_TAILSCALE_LOGIN or FLOWREAD_GATEWAY_TOKEN")
ALLOWED_ORIGINS = set(os.environ.get("FLOWREAD_ALLOWED_ORIGINS", "capacitor://localhost").split())
LOG_DENIED_ORIGINS = os.environ.get("FLOWREAD_LOG_DENIED_ORIGINS") == "1"
VOICE_EXECUTABLE = os.environ.get("FLOWREAD_VOICE_EXECUTABLE")
VOICE_MODEL = os.environ.get("FLOWREAD_VOICE_MODEL")
ASSISTANT_VOICE_MODEL = os.environ.get("WORDPERCH_ASSISTANT_VOICE_MODEL") or VOICE_MODEL
ASSISTANT_STT_COMMAND = os.environ.get("WORDPERCH_ASSISTANT_STT_COMMAND")
ASSISTANT_VOSK = (path, os.environ.get("WORDPERCH_VOSK_PACKAGES")) if (path := os.environ.get("WORDPERCH_VOSK_MODEL")) else None
streaming_recognition = StreamingRecognition()
DB = os.environ.get("FLOWREAD_DB", "flowread.sqlite3")
vault = Vault(os.environ.get("WORDPERCH_VAULT", Path(DB).parent / "Wordperch Vault"), DB)
dictations = Dictations(DB, vault, VOICE_EXECUTABLE, VOICE_MODEL)
ORIGIN = url.urlsplit(OPDS)
SYNC_BASE = os.environ.get("FLOWREAD_KOSYNC_URL")
SYNC_USER = os.environ.get("FLOWREAD_KOSYNC_USER")
SYNC_KEY = os.environ.get("FLOWREAD_KOSYNC_KEY")
ATOM = "{http://www.w3.org/2005/Atom}"
WEB_ROOT = Path(os.environ["FLOWREAD_WEB_ROOT"]) if "FLOWREAD_WEB_ROOT" in os.environ else None
reader_copies = ReaderCopies()
MAX_BOOK = 30 * 1024 * 1024
cache_lock = threading.Lock()
catalog = {}
catalog_time = 0
perch_link = PerchLink()
reader_tools = ReaderTools()
frames = {}
frame_change = threading.Condition()

def database():
    db = sqlite3.connect(DB)
    db.row_factory = sqlite3.Row
    db.execute("CREATE TABLE IF NOT EXISTS books (id TEXT PRIMARY KEY, sha TEXT, md5 TEXT, spine INTEGER)")
    db.execute("CREATE TABLE IF NOT EXISTS widget_covers (id TEXT PRIMARY KEY, edition TEXT NOT NULL, revision TEXT NOT NULL, image BLOB NOT NULL)")
    db.execute("CREATE TABLE IF NOT EXISTS widget_reading (id TEXT PRIMARY KEY, edition TEXT NOT NULL, opened INTEGER NOT NULL, saved INTEGER NOT NULL, payload TEXT NOT NULL)")
    db.execute("CREATE TABLE IF NOT EXISTS progress (id TEXT PRIMARY KEY, payload TEXT NOT NULL)")
    db.execute("CREATE TABLE IF NOT EXISTS reader_preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
    db.execute("""CREATE TABLE IF NOT EXISTS reading_conversations (
        id TEXT PRIMARY KEY, created INTEGER NOT NULL, question TEXT NOT NULL, reply TEXT NOT NULL,
        title TEXT NOT NULL, chapter TEXT NOT NULL)""")
    db.execute("CREATE INDEX IF NOT EXISTS reading_conversations_recent ON reading_conversations(created DESC,id DESC)")
    return db

def voice_trace(event, **fields):
    try:
        diagnostics.write(database,[{"id":str(uuid.uuid4()),"run":"gateway","version":"0.2.23",
            "at":int(time.time()*1000),"event":"gateway.voice-"+event,"data":fields}])
    except (OSError,sqlite3.Error,ValueError):
        pass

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

# The Even dashboard discards slow responses. A slow OPDS server must never
# prevent the current title, chapter and progress from reaching the display.
cover_pool = ThreadPoolExecutor(max_workers=2, thread_name_prefix="widget-cover")
cover_jobs = {}
cover_lock = threading.Lock()

def fetch_widget_cover(identifier, edition, revision):
    entry = read_catalog().get(identifier) or {}
    if not entry.get("cover") or entry["coverRevision"] == revision:
        return None
    image = cover_payload(fetch(entry["cover"], 2 * 1024 * 1024)[0])
    if image:
        with database() as db:
            db.execute("""INSERT INTO widget_covers SELECT ?,?,?,? WHERE EXISTS
                (SELECT 1 FROM books WHERE id=? AND sha=?)
                ON CONFLICT(id) DO UPDATE SET edition=excluded.edition,revision=excluded.revision,image=excluded.image
                WHERE widget_covers.edition!=excluded.edition OR widget_covers.revision!='epub'""",
                (identifier,edition,entry["coverRevision"],image,identifier,edition))
    return image

def widget_cover(identifier, edition):
    with database() as db:
        row = db.execute("SELECT revision,image FROM widget_covers WHERE id=? AND edition=?",(identifier,edition)).fetchone()
    fallback = b64encode(row["image"]).decode("ascii") if row else EMPTY_COVER
    if identifier.startswith("local:") or row and row["revision"]=="epub":
        return fallback
    revision = row["revision"] if row else None
    cached = catalog.get(identifier)
    if cached and time.monotonic()-catalog_time < 60 and (not cached["cover"] or cached["coverRevision"]==revision):
        return fallback
    key = (identifier,edition)
    with cover_lock:
        for old in [old for old, job in cover_jobs.items() if job.done()]:
            del cover_jobs[old]
        job = cover_jobs.get(key)
        if not job and len(cover_jobs)<2:
            job = cover_pool.submit(fetch_widget_cover,identifier,edition,revision)
            cover_jobs[key] = job
    if not row and job:
        try:
            # A local catalog typically supplies the first jacket in this window.
            # Otherwise the next scheduled widget request gets the completed image.
            image = job.result(timeout=.4)
            if image:
                return b64encode(image).decode("ascii")
        except (FutureTimeout,OSError,ValueError,ET.ParseError,sqlite3.Error):
            pass
    return fallback


def record_widget_reading(value):
    identifier = value.get("id")
    edition = value.get("edition")
    if (not isinstance(identifier,str) or not re.fullmatch(r"(?:\d{1,32}|local:(?:[a-f0-9]{64}|fnv-[a-f0-9]{1,8}))",identifier)
        or not isinstance(edition,str) or not re.fullmatch(r"(?:[a-f0-9]{64}|fnv-[a-f0-9]{1,8})",edition)):
        raise ValueError("Invalid edition")
    opened,saved = value.get("openedAt"),value.get("savedAt")
    if not all(type(stamp) is int and 0 < stamp <= 2**53-1 for stamp in (opened,saved)) or saved<opened:
        raise ValueError("Invalid reading time")
    fraction=value.get("fraction")
    if type(fraction) not in (int,float) or not 0<=fraction<=1 or type(value.get("complete")) is not bool:
        raise ValueError("Invalid progress")
    summary={"title":widget_label(value.get("title"),180),"chapter":widget_label(value.get("chapter"),140),
             "fraction":fraction,"complete":value["complete"],"edition":edition}
    for field,low,high in (("index",0,10_000_000),("textOffset",0,256_000_000),("spine",1,1_000_000)):
        if field in value:
            if type(value[field]) is not int or not low<=value[field]<=high:
                raise ValueError("Invalid reader location")
            summary[field]=value[field]
    if "wpm" in value:
        if type(value["wpm"]) not in (int,float) or not math.isfinite(value["wpm"]) or value["wpm"]<100:raise ValueError("Invalid reading speed")
        summary["wpm"]=value["wpm"]
    if not summary["title"]:
        raise ValueError("Missing title")
    image=None
    if identifier.startswith("local:") and value.get("cover"):
        raw=b64decode(value["cover"],validate=True)
        if raw[:8]!=b"\x89PNG\r\n\x1a\n" or raw[16:24]!=bytes.fromhex("0000004400000064"):
            raise ValueError("Invalid widget jacket")
        image=cover_payload(raw)
    with database() as db:
        db.execute("BEGIN IMMEDIATE")
        if not identifier.startswith("local:") and not db.execute("SELECT 1 FROM books WHERE id=? AND sha=?",(identifier,edition)).fetchone():
            return False
        stored=db.execute("""INSERT INTO widget_reading VALUES(?,?,?,?,?)
            ON CONFLICT(id) DO UPDATE SET edition=excluded.edition,opened=excluded.opened,saved=excluded.saved,payload=excluded.payload
            WHERE (excluded.opened,excluded.saved)>(widget_reading.opened,widget_reading.saved)""",
            (identifier,edition,opened,saved,json.dumps(summary))).rowcount
        if stored and image:
            db.execute("INSERT OR REPLACE INTO widget_covers VALUES(?,?,?,?)",(identifier,edition,"epub",image))
    return True


def widget_bookmarks(limit):
    with database() as db:
        rows=db.execute("""SELECT w.id,w.payload,w.opened,w.saved FROM widget_reading w LEFT JOIN books b ON w.id=b.id
            WHERE w.id LIKE 'local:%' OR w.edition=b.sha ORDER BY w.opened DESC,w.saved DESC,w.id LIMIT ?""",(limit,)).fetchall()
    return [(r["id"],{**json.loads(r["payload"]),"openedAt":r["opened"],"savedAt":r["saved"]}) for r in rows]

def resume_bookmark():
    selected=widget_bookmarks(1)
    if not selected:
        legacy=recent_bookmarks(1)
        return {**legacy[0][1],"id":legacy[0][0]} if legacy else None
    identifier,current=selected[0]
    if identifier.startswith("local:"):
        return None
    with database() as db:
        row=db.execute("SELECT payload FROM progress WHERE id=?",(identifier,)).fetchone()
    exact=json.loads(row["payload"]) if row else {}
    if exact.get("edition")!=current["edition"]:
        exact={}
    # An exact bookmark can advance only this edition. A late save from another
    # book cannot replace the title selected for the dashboard.
    if "index" not in current or exact.get("savedAt",0)>current["savedAt"]:
        if not exact:return None
        current={**current,**exact}
    return {**current,"id":identifier,"savedAt":max(current["openedAt"],current["savedAt"])}


def widget_data():
    bookmarks=widget_bookmarks(3)
    # Previous releases have checkpoints but no explicit book-open history.
    for item in recent_bookmarks(3):
        if len(bookmarks)==3:break
        if all(key!=item[0] for key,_ in bookmarks):bookmarks.append(item)
    if not bookmarks:
        return {"title": "Open a book to begin", "chapter": "", "progress": "", "recent": "",
                "progressCaption": "", "cover": EMPTY_COVER, "ring": progress_ring(0)}
    identifier, current = bookmarks[0]
    jacket = widget_cover(identifier,current["edition"])
    titles = catalog

    def title(identifier, bookmark, limit):
        return widget_label(bookmark.get("title") or titles.get(identifier, {}).get("title") or "Untitled", limit)

    recent = [title(book_id, bookmark, 36) for book_id, bookmark in bookmarks[1:]]
    finished = current.get("complete")
    percent = 100 if finished else round(100 * current["fraction"])
    return {"title": title(identifier, current, 54), "chapter": widget_label(current.get("chapter"), 38),
            "progress": "Finished" if finished else f"{percent}% of book",
            "progressCaption": "Finished" if finished else f"{percent}% read", "ring": progress_ring(percent),
            "cover": jacket,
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

def catalog_labels(values):
    labels = {}
    for value in values:
        label = " ".join((value or "").split())
        if label:
            labels.setdefault(label.casefold(), label)
    return list(labels.values())

def entry_genres(entry):
    return catalog_labels([c.get("label") or c.get("term") for c in entry.findall(ATOM + "category")] +
                          [s.text for s in entry.findall("{http://purl.org/dc/elements/1.1/}subject")] +
                          [s.text for s in entry.findall("{http://purl.org/dc/terms/}subject")])

def read_catalog():
    global catalog, catalog_time
    with cache_lock:
        if catalog and time.monotonic() - catalog_time < 60:
            return catalog
        seen, entries = set(), {}
        def walk(href, depth=0, root=None, series_genres=()):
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
                    cover_url = kavita_url(cover.get("href"), href) if cover is not None else None
                    authors = catalog_labels(a.findtext(ATOM + "name") for a in entry.findall(ATOM + "author"))
                    entries[identifier] = {
                        "id": identifier, "title": entry.findtext(ATOM + "title") or "Untitled",
                        "author": authors[0] if authors else "", "authors": authors,
                        "genres": catalog_labels([*series_genres, *entry_genres(entry)]),
                        "download": target,
                        "cover": cover_url,
                        "coverRevision": hashlib.sha256((cover_url + "\n" + (entry.findtext(ATOM + "updated") or "")).encode()).hexdigest()[:24]
                        if cover_url else None,
                    }
                else:
                    navigation = next((l for l in links if l.get("href") and
                                       "atom+xml" in l.get("type", "") and
                                       l.get("rel") not in ("up", "self", "search")), None)
                    if navigation is not None:
                        target = kavita_url(navigation.get("href"), href)
                        # Kavita publishes categories on the series entry, above the acquisition feed.
                        parent = entry_genres(entry) if re.search(r"/series/\d+/?$", url.urlsplit(target).path, re.I) else []
                        walk(target, depth + 1, series_genres=parent or series_genres)
            for l in root.findall(ATOM + "link"):
                if l.get("rel") == "next" and l.get("href"):
                    walk(kavita_url(l.get("href"), href), depth, series_genres=series_genres)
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

def tv_chapter_source(identifier, chapter, *, edition=None):
    book = read_catalog().get(identifier)
    if not book:
        return None
    def load():
        data, _ = fetch(book["download"], MAX_BOOK)
        return data, hashlib.sha256(data).hexdigest()
    try:
        data, current_edition, _ = reader_copies.get((identifier, book["download"]), load)
        if edition is not None and edition != current_edition:
            return None
        excerpt = chapter_excerpt(data, chapter, entire=edition is not None)
        return {**excerpt, "title": book["title"]} if excerpt else None
    except (OSError, ValueError, KeyError, AttributeError, ET.ParseError, zipfile.BadZipFile):
        return None


tv_workspace = Workspace(DB, read_catalog, vault.list, source=tv_chapter_source, vault=vault)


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
            self.send_header("Access-Control-Allow-Headers", "Authorization, Content-Type, Range, MCP-Protocol-Version, X-Wordperch-Turn")
            self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        self.send_header("Vary", "Origin")
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if data and self.command != "HEAD":
            self.wfile.write(data)

    def do_OPTIONS(self):
        if self.headers.get("Origin") in ALLOWED_ORIGINS:
            return self.respond(204)
        self.deny_origin()

    def serve_voice_media(self, key):
        data = media_bytes(key)
        if data is None:
            return self.respond(404)
        headers = {"Accept-Ranges":"bytes","Referrer-Policy":"no-referrer"}
        requested = self.headers.get("Range")
        if not requested:
            return self.respond(200,data,"audio/wav",headers)
        match = re.fullmatch(r"bytes=(\d*)-(\d*)",requested)
        if match and any(match.groups()):
            left,right=match.groups()
            start=int(left) if left else max(0,len(data)-int(right))
            end=min(len(data)-1,int(right)) if left and right else len(data)-1
            if 0<=start<=end<len(data):
                headers["Content-Range"]=f"bytes {start}-{end}/{len(data)}"
                return self.respond(206,data[start:end+1],"audio/wav",headers)
        return self.respond(416,extra={"Content-Range":f"bytes */{len(data)}"})

    def deny_origin(self):
        if LOG_DENIED_ORIGINS:
            origin = self.headers.get("Origin", "")
            # Only log origins. Reject path or credential components in malformed headers.
            match = re.fullmatch(r"(?:[a-z][a-z0-9+.-]*://[-a-z0-9.:\[\]]{1,255}|null)", origin, re.I)
            print(f"Wordperch denied Origin: {origin if match else '(missing or invalid)'}", file=sys.stderr, flush=True)
        self.respond(403, {"error": "This app origin cannot access Wordperch."})

    def do_HEAD(self):
        self.dispatch("HEAD")

    def do_GET(self):
        self.dispatch("GET")

    def do_POST(self):
        self.dispatch("POST")

    def authorized(self):
        # The trusted proxy replaces caller-supplied headers with verified Tailscale identity.
        if TAILSCALE_LOGIN and self.headers.get_all("Tailscale-User-Login") == [TAILSCALE_LOGIN]:
            return True
        authorization = self.headers.get_all("Authorization", [])
        return bool(GATEWAY_TOKEN and len(authorization) == 1 and
                    hmac.compare_digest(authorization[0].encode(), ("Bearer " + GATEWAY_TOKEN).encode()))

    def dispatch(self, method):
        try:
            path = url.urlsplit(self.path)
            # Keep existing /flowread clients working through a gateway upgrade.
            path = path._replace(path=re.sub(r"^/(?:wordperch|flowread)(?=/|$)", "", path.path))
            if method == "GET" and WEB_ROOT is not None and path.path.startswith("/reader/"):
                return self.reader_asset(path.path.removeprefix("/reader/"))
            if path.path == "/health" and method == "GET":
                return self.respond(200, {"ok": True})
            media = re.fullmatch(r"/assistant/voice-media/([A-Za-z0-9_-]{43})",path.path)
            if media and method in ("GET","HEAD"):
                return self.serve_voice_media(media[1])
            # This short-lived receiver capability grants access to this audio session only.
            receiver=re.fullmatch(r"/assistant/audio-receiver/([A-Za-z0-9_-]{43})/(next/([0-9a-f-]{36})|event|stop)",path.path)
            if receiver:
                token, action, request_id = receiver.groups()
                if request_id and method == "GET":
                    if receivers.diagnostic_receiver(token): voice_trace("waiting",client="iphone")
                    code,ticket=receivers.next(token,request_id)
                    if not ticket:return self.respond(code)
                    try:
                        audio=media_bytes(ticket)
                        if not audio or receivers.status(ticket)["state"]!="delivering":
                            return self.respond(410)
                        if receivers.diagnostic_receiver(token): voice_trace("delivering",bytes=len(audio))
                        return self.respond(200,audio,"audio/wav")
                    except (VoiceError,TimeoutError):
                        receivers.report(token,request_id,"failed","")
                        return self.respond(503)
                if method=="POST" and action=="event":
                    event=self.payload(1024)
                    result=receivers.report(token,event.get("request"),event.get("state"),event.get("route"))
                    if receivers.diagnostic_receiver(token) and result["state"] not in ("cancelled","expired"):
                        voice_trace("player",phase=event["state"],route=result.get("route",""),client="iphone")
                    return self.respond(200,result)
                if method=="POST" and action=="stop":
                    receivers.stop(token)
                    return self.respond(204)
                return self.respond(405)
            if method == "HEAD":
                return self.respond(404)
            if not self.authorized():
                if GATEWAY_TOKEN:
                    return self.respond(401, {"error": "Enter a valid gateway access key in Wordperch settings."})
                return self.respond(403, {"error": "Connect to Tailscale with your library owner's account."})
            origin = self.headers.get("Origin")
            if (origin is not None and origin not in ALLOWED_ORIGINS) or (
                origin is None and self.headers.get("Sec-Fetch-Site") == "cross-site"
            ):
                return self.deny_origin()
            if re.fullmatch(r"/perch-link/(open|frame|host|peer|close)", path.path) and method == "POST":
                status, result = perch_link.exchange(path.path.split("/")[-1], self.payload(192 * 1024))
                return self.respond(status, result)
            if path.path == "/assistant/mcp" and method == "POST":
                result = reader_tools.rpc(self.payload(16384), self.headers.get("X-Wordperch-Turn"))
                return self.respond(202 if result is None else 200, result or b"")
            if path.path == "/assistant/tool-turn" and method == "POST":
                return self.respond(200, {"token": reader_tools.start(self.payload(16384))})
            turn = re.fullmatch(r"/assistant/tool-turn/([A-Za-z0-9_-]{43})", path.path)
            if turn and method == "POST":
                session = reader_tools.get(turn[1])
                if session is None:
                    return self.respond(410, {"error": "That reader turn expired."})
                data = self.payload(32768)
                if data.get("cancel") is True:
                    session.cancel()
                    return self.respond(204)
                return self.respond(200, session.exchange(data.get("call"), data.get("result")))
            if path.path == "/voice-search" and method == "POST":
                return self.voice_search()
            if path.path == "/assistant/transcribe" and method == "POST":
                return self.voice_search(assistant_turn=True)
            capture = re.fullmatch(r"/assistant/perch-mic(?:/([A-Za-z0-9_-]{43})/(chunk|finish))?", path.path)
            if capture and method == "POST":
                scope = device_scope(self.client_address[0], self.headers.get("X-Forwarded-For"))
                if not scope:
                    return self.respond(403, {"error":"Connect this iPhone to the gateway using Tailscale."})
                if not ASSISTANT_VOSK:
                    return self.respond(503, {"error":"Streaming transcription is unavailable."})
                if capture[1] is None:
                    self.payload(256)
                    return self.respond(200, {"turn":streaming_recognition.start(scope,ASSISTANT_VOSK)})
                length = int(self.headers.get("Content-Length", "-1"))
                if self.headers.get_content_type() != "application/octet-stream" or length % 2 or not 0 <= length <= 448000:
                    raise ValueError("Invalid microphone chunk.")
                self.connection.settimeout(6)
                audio = self.rfile.read(length)
                if len(audio) != length:
                    raise ValueError("Incomplete microphone chunk.")
                result = streaming_recognition.update(scope,capture[1],int(self.headers.get("X-Audio-Offset", "-1")),audio,finish=capture[2]=="finish")
                return self.respond(200,result)
            recording = re.fullmatch(r"/notes/recordings/([0-9a-f-]{36})", path.path)
            if recording:
                if method == "GET":
                    return self.respond(200, dictations.status(recording[1]))
                if self.headers.get_content_type() != "application/octet-stream":
                    return self.respond(415, {"error":"Expected a note recording."})
                length = int(self.headers.get("Content-Length", "0"))
                if not 4 < length <= MAX_HEADER + MAX_PCM + 4:
                    raise ValueError
                self.connection.settimeout(45)
                body = self.rfile.read(length)
                if len(body) != length:
                    raise ValueError
                return self.respond(*dictations.submit(recording[1], body))
            if method == "POST" and self.headers.get_content_type() != "application/json":
                return self.respond(415, {"error": "Send a JSON request."})
            if path.path.startswith("/tv/editions/") and method == "GET":
                identifier = path.path.split("/")[3]
                if identifier.isdecimal() and identifier in read_catalog():
                    with database() as db:
                        row = db.execute("SELECT b.sha,p.payload FROM books b LEFT JOIN progress p ON p.id=b.id WHERE b.id=?", (identifier,)).fetchone()
                    if row:
                        bookmark = json.loads(row["payload"]) if row["payload"] else {}
                        latest = resume_bookmark()
                        if latest and str(latest["id"]) == identifier and latest.get("savedAt", 0) >= bookmark.get("savedAt", 0):
                            bookmark = latest
                        result = tv_editions.response(os.environ.get("WORDPERCH_TV_EDITIONS"), path.path, row["sha"], bookmark)
                        if result is not None:
                            return self.respond(200, *result)
                return self.respond(404, {"error": "This edition has no prepared TV companion."})
            if path.path == "/tv/boards":
                if method == "GET":
                    return self.respond(200, tv_workspace.boards())
                return self.respond(200, tv_workspace.save(self.payload(1024)))
            if path.path == "/tv/display" and method == "POST":
                return self.respond(200, tv_workspace.display(self.payload(4096)))
            if path.path in ("/tv/live", "/tv/live/action") and method == "POST":
                return self.respond(200, tv_workspace.conversation(self.payload(36000), remote=path.path.endswith("/action")))
            if path.path == "/tv/present" and method == "POST":
                return self.respond(200, tv_workspace.present(self.payload(8000)))
            if path.path == "/tv/chapter" and method == "POST":
                return self.respond(200, tv_workspace.chapter(self.payload(860000)))
            if path.path == "/tv/guide" and method == "POST":
                return self.respond(200, tv_workspace.guide(self.payload(2048)))
            image = re.fullmatch(r"/tv/assets/([0-9a-f]{32})", path.path)
            if image and method == "GET":
                data, media = tv_workspace.asset(image[1])
                return self.respond(200, data, media)
            if path.path == "/notes":
                if method == "GET":
                    return self.respond(200, vault.list())
                status, result = vault.save(self.payload(256000))
                return self.respond(status, result)
            if path.path == "/notes/export" and method == "GET":
                return self.respond(200, vault.export_structured(), "application/zip",
                                    {"Content-Disposition": 'attachment; filename="Wordperch-Notebook.zip"'})
            if path.path == "/assistant/options" and method == "GET":
                return self.respond(200, assistant_options())
            scope=device_scope(self.client_address[0],self.headers.get("X-Forwarded-For"))
            if path.path == "/assistant/perch-speech" and method == "POST":
                if not scope:
                    return self.respond(403,{"error":"Connect this iPhone to the gateway using Tailscale."})
                data = self.payload(12000)
                if data == {"warm":True}:
                    key, reused = prewarm(scope)
                    return self.respond(200,{"session":key,"reused":reused})
                key = data.get("session")
                if not isinstance(key,str) or not re.fullmatch(r"[A-Za-z0-9_-]{43}",key):
                    raise ValueError("Invalid speech session.")
                frames = stream_reply(key,scope,data.get("text"))
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Cache-Control", "no-store")
                self.send_header("Connection", "close")
                self.end_headers()
                self.close_connection = True
                for frame in frames:
                    self.wfile.write(frame)
                    self.wfile.flush()
                return
            if path.path=="/assistant/audio-receiver" and method=="POST":
                data=self.payload(1024)
                enabled=data.get("diagnostics") is True
                token=receivers.start(scope,diagnostics=enabled)
                if enabled:voice_trace("listener",client="iphone")
                return self.respond(200,{"receiver":token})
            status=re.fullmatch(r"/assistant/voice-status/([A-Za-z0-9_-]{43})",path.path)
            if status and method in ("GET","POST"):
                return self.respond(200,receivers.status(status[1],cancel=method=="POST"))
            if path.path == "/assistant/voice-reply" and method == "POST":
                data=self.payload(12000)
                result=issue_media(data.get("text"))
                if data.get("locked") is True:
                    result["native"]=receivers.offer(scope,result["ticket"])
                return self.respond(200,result)
            if path.path == "/assistant/live" and method == "POST":
                data = self.payload(48000)
                return self.respond(200,begin_voice(data.get("sdp"),data.get("duplex") is True,data.get("client")))
            live = re.fullmatch(r"/assistant/live/([0-9a-f-]{36})/(speech|input|end|keepalive)",path.path)
            if live and method == "POST":
                if live[2] in ("speech","input"):
                    append_voice(live[1],self.payload(12000).get("text"),user=live[2] == "input")
                elif live[2] == "keepalive":
                    keep_voice(live[1])
                else:
                    end_voice(live[1])
                return self.respond(204)
            if path.path == "/assistant/profile":
                return self.assistant_profile(method)
            if path.path == "/assistant/history":
                return self.assistant_history(method,url.parse_qs(path.query))
            if path.path == "/diagnostics":
                if method == "POST":
                    diagnostics.write(database,self.payload(24000).get("events"))
                    return self.respond(204)
                return self.respond(200,{"events":diagnostics.read(database,url.parse_qs(path.query))})
            if path.path == "/assistant/chapter-quiz" and method == "POST":
                data = self.payload(128000)
                return self.respond(200, chapter_quiz(data["excerpts"],data.get("model"),data.get("difficulty","standard")))
            if path.path == "/assistant" and method == "POST":
                data = self.payload(160000)
                return self.respond(200, assistant(data["task"], data["passage"], data.get("thought", ""),
                                                   data.get("model"), data.get("difficulty", "standard")))
            if path.path == "/library" and method == "GET":
                return self.respond(200, [
                    {**{k: book[k] for k in ("id", "title", "author", "authors", "genres")}, "cover": bool(book["cover"]),
                     **({"coverRevision": book["coverRevision"]} if book["coverRevision"] else {})}
                    for book in sorted(read_catalog().values(), key=lambda b: b["title"].casefold())
                ])
            if path.path == "/widget/reading" and method == "POST":
                return self.respond(204 if record_widget_reading(self.payload(64000)) else 409)
            if path.path == "/widget" and method == "GET":
                return self.respond(200, widget_data())
            if path.path == "/resume" and method == "GET":
                position=resume_bookmark()
                return self.respond(200,position) if position else self.respond(204)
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
            def load_original():
                data, _ = fetch(book["download"], MAX_BOOK)
                edition = hashlib.sha256(data).hexdigest()
                jacket = embedded_jacket(data)
                with database() as db:
                    if jacket:
                        db.execute("INSERT OR REPLACE INTO widget_covers VALUES (?, ?, 'epub', ?)", (identifier, edition, jacket))
                    db.execute("INSERT OR REPLACE INTO books VALUES (?, ?, ?, ?)",
                               (identifier, edition, partial_md5(data), epub_spine_count(data)))
                return data, edition

            if url.parse_qs(path.query).get("format") == ["reader"]:
                data, edition, digest = reader_copies.get((identifier, book["download"]), load_original)
                headers = {"X-FlowRead-Edition": edition, "X-Wordperch-Digest": digest, "Accept-Ranges": "bytes",
                           "Access-Control-Expose-Headers": "X-FlowRead-Edition, X-Wordperch-Digest, Content-Range"}
                requested = self.headers.get("Range")
                if requested:
                    match = re.fullmatch(r"bytes=(\d{1,10})-(\d{1,10})", requested)
                    if not match or int(match[1]) >= len(data) or int(match[2]) < int(match[1]):
                        return self.respond(416, {"error": "Select the book again to restart its download."},
                                            extra={**headers, "Content-Range": f"bytes */{len(data)}"})
                    start, end = int(match[1]), min(int(match[2]), len(data)-1)
                    headers["Content-Range"] = f"bytes {start}-{end}/{len(data)}"
                    return self.respond(206, data[start:end+1], "application/epub+zip", headers)
                return self.respond(200, data, "application/epub+zip", headers)
            data, edition = load_original()
            self.respond(200, data, "application/epub+zip", {"X-FlowRead-Edition": edition,
                         "Access-Control-Expose-Headers": "X-FlowRead-Edition"})
        except (TVError, LiveError) as error:
            self.respond(error.status, {"error": str(error)})
        except (AssistantError, CliError, VoiceError) as error:
            self.respond(503, {"error": str(error)})
        except (BrokenPipeError, ConnectionResetError):
            pass
        except (ValueError, KeyError, TypeError, OverflowError, zipfile.BadZipFile):
            self.respond(400, {"error": "The library returned an unusable book or request"})
        except (OSError, ET.ParseError, sqlite3.Error):
            self.respond(502, {"error": "The library is temporarily unavailable"})

    def voice_search(self, assistant_turn=False):
        model = ASSISTANT_VOICE_MODEL if assistant_turn else VOICE_MODEL
        if not (assistant_turn and (ASSISTANT_STT_COMMAND or ASSISTANT_VOSK)) and (not VOICE_EXECUTABLE or not model):
            return self.respond(503, {"error": "Speech recognition is unavailable on this gateway."})
        if self.headers.get_content_type() != "application/octet-stream":
            return self.respond(415, {"error": "Expected microphone audio."})
        length = int(self.headers.get("Content-Length", "0"))
        limit = MAX_ASSISTANT_BYTES if assistant_turn else MAX_CLIP_BYTES
        if length % 2 or not MIN_CLIP_BYTES <= length <= limit:
            return self.respond(400, {"error": "The microphone clip is too short or too long." if assistant_turn
                                     else "Say a title or author, then tap to search."})
        try:
            self.connection.settimeout(8)
            pcm = self.rfile.read(length)
            if len(pcm) != length:
                return self.respond(400, {"error": "The microphone clip was incomplete."})
            result = conversation_transcript(pcm, ASSISTANT_STT_COMMAND, VOICE_EXECUTABLE, model, ASSISTANT_VOSK) if assistant_turn else transcribe(pcm, VOICE_EXECUTABLE, model)
        except RuntimeError as error:
            return self.respond(429, {"error": str(error)})
        except (OSError, subprocess.SubprocessError):
            return self.respond(503, {"error": "Couldn’t transcribe that clip. Try again."})
        return self.respond(200, {"text" if assistant_turn else "query": result})

    def assistant_profile(self, method):
        if method == "POST":
            provided = self.payload(1024).get("name")
            if not isinstance(provided,str):
                raise ValueError("Invalid agent name")
            name = " ".join(provided.split())
            if not 1 <= len(name) <= 24:
                raise ValueError("Invalid agent name")
            with database() as db:
                db.execute("INSERT INTO reader_preferences(key,value) VALUES('agent-name',?) "
                           "ON CONFLICT(key) DO UPDATE SET value=excluded.value",(name,))
            return self.respond(200, {"name":name})
        with database() as db:
            row = db.execute("SELECT value FROM reader_preferences WHERE key='agent-name'").fetchone()
        return self.respond(200, {"name":row["value"] if row else None})

    def assistant_history(self, method, query):
        if method == "POST":
            data = self.payload(24000)
            identifier = data.get("id")
            if not isinstance(identifier,str) or not re.fullmatch(r"[0-9a-f-]{36}",identifier):
                raise ValueError("Invalid conversation turn.")
            now = int(time.time() * 1000)
            created = data.get("created",now)
            if type(created) is not int or created < 0:
                raise ValueError("Invalid conversation time.")
            fields = []
            for key,limit in (("question",1000),("reply",2200),("title",250),("chapter",250)):
                value = data.get(key,"")
                if not isinstance(value,str) or len(value) > limit or (key in ("question","reply") and not value.strip()):
                    raise ValueError("Invalid conversation turn.")
                fields.append(value.strip())
            with database() as db:
                db.execute("INSERT OR IGNORE INTO reading_conversations VALUES(?,?,?,?,?,?)",
                           (identifier,min(created,now),*fields))
            return self.respond(204)
        before = query.get("before",[""])[0]
        wanted = query.get("q",[""])[0].casefold()[:160]
        limit = min(50,max(1,int(query.get("limit",[25])[0])))
        stop_words = {"about","and","are","could","did","discuss","does","for","from","have","history","how","last",
                      "remember","said","should","talk","talked","that","the","then","this","time","was","what","when",
                      "where","which","who","why","will","with","would","you","your"}
        words = list(dict.fromkeys(word for word in re.findall(r"\w{2,}",wanted) if word not in stop_words))[:8]
        filters,parameters = [],[]
        if before:
            moment,_,identifier = before.partition(":")
            if not re.fullmatch(r"[0-9]{1,16}",moment) or not re.fullmatch(r"[0-9a-f-]{36}",identifier):
                raise ValueError("Invalid conversation cursor.")
            filters.append("(created,id) < (?,?)")
            parameters.extend((int(moment),identifier))
        if words:
            filters.append("(" + " OR ".join("instr(casefold(question || ' ' || reply || ' ' || title || ' ' || chapter),?) > 0"
                                             for _ in words) + ")")
            parameters.extend(words)
        condition = " WHERE " + " AND ".join(filters) if filters else ""
        with database() as db:
            db.create_function("casefold",1,str.casefold,deterministic=True)
            rows = db.execute("SELECT * FROM reading_conversations" + condition +
                              " ORDER BY created DESC,id DESC LIMIT ?",(*parameters,limit+1)).fetchall()
        entries = [dict(row) for row in rows[:limit]]
        cursor = f"{entries[-1]['created']}:{entries[-1]['id']}" if len(rows) > limit else None
        return self.respond(200,{"entries":entries,"cursor":cursor})

    def reader_asset(self, filename):
        filename = filename or "index.html"
        types = {"html": "text/html", "js": "text/javascript", "css": "text/css",
                 "png": "image/png", "webp": "image/webp", "woff": "font/woff", "woff2": "font/woff2", "webmanifest": "application/manifest+json",
                 "wasm": "application/wasm", "data": "application/octet-stream", "json": "application/json"}
        if not re.fullmatch(r"(?:assets/)?[A-Za-z0-9_.-]+\.(?:html|js|css|png|webp|woff2?|webmanifest|wasm|data|json)", filename):
            return self.respond(404, {"error": "Reader asset not found"})
        target = WEB_ROOT / filename
        if not target.is_file():
            return self.respond(404, {"error": "Reader asset not found"})
        data = target.read_bytes()
        if filename == "sw.js":
            index_revision = hashlib.sha256((WEB_ROOT / "index.html").read_bytes()).hexdigest()
            data += f"\n// Reader revision {index_revision}\n".encode()
        self.respond(200, data, types[target.suffix[1:]])

    def payload(self, limit=4096):
        length = int(self.headers.get("Content-Length", "0"))
        if not 0 < length <= limit:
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
