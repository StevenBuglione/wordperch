"""Generate disposable, original book bytes and V1 data for the integration suite."""
from argparse import ArgumentParser
import hashlib
from html import escape
import io
import json
from pathlib import Path
import sqlite3
import struct
from zipfile import ZIP_STORED, ZipFile, ZipInfo
import zlib

HERE = Path(__file__).parent
READING = json.loads((HERE / "reading.json").read_text(encoding="utf-8"))
CONTAINER = """<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="EPUB/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"""
XHTML = '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"'
CLOCK = 1700000000000
NOTE_ID = "10000000-0000-4000-8000-000000000001"
REVISION = "10000000-0000-4000-8000-000000000002"
EDIT = "10000000-0000-4000-8000-000000000003"
RECORDING = "10000000-0000-4000-8000-000000000004"
MARKDOWN_ID = "10000000-0000-4000-8000-000000000005"


def json_text(value):
    return json.dumps(value, ensure_ascii=False, indent=2) + "\n"


def put_text(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(value, encoding="utf-8", newline="\n")


def fixture_cover():
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    width, height = 80, 120
    row = b"\0" + b"\x16\x3f\x6d" * width
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(row * height, level=0)) + chunk(b"IEND", b""))


def epub(identifier, title, creator, replacement=None, cover=None):
    manifest, spine, nav, resources = [], [], [], {}
    for i, resource in enumerate(READING["resources"], start=1):
        filename = resource["file"]
        manifest.append(f'<item id="ch{i}" href="{filename}" media-type="application/xhtml+xml"/>')
        spine.append(f'<itemref idref="ch{i}"/>')
        sections = []
        for section in resource["sections"]:
            anchor, label = section["id"], section["label"]
            nav.append(f'<li><a href="{filename}#{anchor}">{escape(label)}</a></li>')
            paragraphs = "\n".join(
                f"<p>{escape(p.replace('ORCHID-DELTA', replacement) if replacement else p)}</p>"
                for p in section["paragraphs"]
            )
            sections.append(f'<section id="{anchor}">{paragraphs}</section>')
        resources["EPUB/" + filename] = f'{XHTML} lang="en"><head><title>{escape(title)}</title></head><body>' + "\n".join(sections) + "</body></html>"

    if cover is not None:
        manifest.append('<item id="cover-image" href="cover.png" media-type="image/png" properties="cover-image"/>')
        resources["EPUB/cover.png"] = cover
    files = {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": CONTAINER,
        "EPUB/book.opf": f"""<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="edition">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="edition">{escape(identifier)}</dc:identifier>
<dc:title>{escape(title)}</dc:title><dc:creator>{escape(creator)}</dc:creator><dc:language>en</dc:language>
<meta property="dcterms:modified">2023-11-14T22:13:20Z</meta></metadata>
<manifest><item id="contents" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{''.join(manifest)}</manifest>
<spine>{''.join(spine)}</spine></package>""",
        "EPUB/nav.xhtml": f'{XHTML} lang="en"><head><title>Contents</title></head><body><nav epub:type="toc"><ol>' + "".join(nav) + "</ol></nav></body></html>",
        **resources,
    }
    output = io.BytesIO()
    with ZipFile(output, "w", compression=ZIP_STORED) as archive:
        for name, body in files.items():
            entry = ZipInfo(name, (2023, 11, 14, 22, 13, 20))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, body.encode("utf-8") if isinstance(body, str) else body)
    return output.getvalue()


def write_legacy(root, original, modern):
    root.mkdir(parents=True)
    digest = hashlib.sha256(original).hexdigest()
    with sqlite3.connect(root / "library.sqlite3") as db:
        db.executescript("""
            CREATE TABLE books (id TEXT PRIMARY KEY, sha TEXT, md5 TEXT, spine INTEGER);
            CREATE TABLE progress (id TEXT PRIMARY KEY, payload TEXT NOT NULL);
        """)
        db.executemany("INSERT INTO books VALUES (?,?,?,?)", [
            ("101", digest, hashlib.md5(original, usedforsecurity=False).hexdigest(), 3),
            ("102", None, "0" * 32, 1),
        ])
        exact = {"edition": digest, "index": 1, "textOffset": 4, "wpm": 320, "savedAt": CLOCK}
        coarse = {"index": 3, "wpm": 300, "savedAt": CLOCK}
        db.executemany("INSERT INTO progress VALUES (?,?)", [("101", json_text(exact)), ("102", json_text(coarse))])
        if not modern:
            return
        db.executescript("""
            CREATE TABLE note_receipts (op TEXT PRIMARY KEY, note TEXT NOT NULL);
            CREATE TABLE structured_notes (id TEXT PRIMARY KEY, payload TEXT NOT NULL);
            CREATE TABLE structured_note_revisions (id TEXT NOT NULL, revision TEXT NOT NULL, parent TEXT NOT NULL,
                payload TEXT NOT NULL, PRIMARY KEY(id, revision));
            CREATE TABLE structured_note_receipts (operation TEXT PRIMARY KEY, id TEXT NOT NULL);
            CREATE TABLE dictations (id TEXT PRIMARY KEY, meta TEXT NOT NULL, pcm BLOB, status TEXT NOT NULL,
                attempts INTEGER DEFAULT 0, after INTEGER DEFAULT 0);
            CREATE TABLE tv_boards (id TEXT PRIMARY KEY, created INTEGER NOT NULL, saved INTEGER NOT NULL,
                scene TEXT NOT NULL, media TEXT, asset BLOB);
            CREATE TABLE tv_live (id TEXT PRIMARY KEY, display TEXT NOT NULL, touched REAL NOT NULL, content TEXT NOT NULL);
        """)
        anchor = {"title": READING["title"], "edition": digest, "chapter": "Arrival",
                  "position": 1, "quote": "A📖 red bird", "created": CLOCK}
        first = {**anchor, "id": NOTE_ID, "revision": REVISION, "text": "Red stands out.", "headline": "The red bird",
                 "structured": True, "home": {"edition": digest, "book": READING["title"], "chapter": "Arrival"},
                 "blocks": [{"id": "thought", "type": "observation", "text": "Red stands out."}], "ideas": []}
        head = {**first, "revision": EDIT, "text": "The bird marks the arrival.",
                "blocks": [{"id": "thought", "type": "observation", "text": "The bird marks the arrival."}]}
        db.execute("INSERT INTO structured_notes VALUES (?,?)", (NOTE_ID, json_text(head)))
        db.executemany("INSERT INTO structured_note_revisions VALUES (?,?,?,?)", [
            (NOTE_ID, REVISION, "", json_text(first)), (NOTE_ID, EDIT, REVISION, json_text(head))])
        db.executemany("INSERT INTO structured_note_receipts VALUES (?,?)", [(REVISION, NOTE_ID), (EDIT, NOTE_ID)])
        db.execute("INSERT INTO note_receipts VALUES (?,?)", (MARKDOWN_ID, MARKDOWN_ID))
        db.execute("INSERT INTO dictations (id,meta,pcm,status) VALUES (?,?,?,'queued')",
                   (RECORDING, json_text({**anchor, "id": RECORDING, "operation": RECORDING}), bytes(16000)))
        board = {"id": "test-board", "kind": "image", "title": "A lantern", "source": {"edition": digest, "cutoff": 4}}
        # One synthetic transparent PNG. Deliberately independent of book artwork.
        png = bytes.fromhex(
            "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
            "0000000b49444154789c636000020000050001a5f645400000000049454e44ae426082")
        db.execute("INSERT INTO tv_boards VALUES (?,?,?,?,?,?)",
                   ("test-board", CLOCK, 1, json_text(board), "image/png", png))
        live = {"open": True, "expires": CLOCK / 1000 + 60, "anchor": anchor, "draft": "Unfinished thought",
                "owner": "legacy-owner", "saved": {"note": NOTE_ID, "revision": EDIT}}
        db.execute("INSERT INTO tv_live VALUES (?,?,?,?)", ("test-live", "test-display", CLOCK / 1000, json_text(live)))

    notes = root / "vault" / "Wordperch Notes"
    frontmatter = "\n".join(
        f"wordperch_{key}: {json.dumps(value, ensure_ascii=False)}"
        for key, value in {**anchor, "id": MARKDOWN_ID}.items()
    )
    markdown = f"---\n{frontmatter}\ntags: [fixture]\n---\n\n## My note\nAn edited note about arrival.\n<!-- /wordperch-note -->\n"
    put_text(notes / "Renamed arrival.md", markdown)
    put_text(notes / "Conflicting arrival.md", markdown.replace("An edited note", "A different note"))
    for origin in ("web", "iphone"):
        pending = {"bookId": "101", "edition": digest, "base": REVISION,
                   "notes": [{"id": NOTE_ID, "text": f"Pending edit on {origin}."}],
                   "progress": exact, "pendingRecordings": [RECORDING] if origin == "iphone" else []}
        put_text(root / "device-inputs" / f"{origin}.json", json_text(pending))
    put_text(root / "legacy-tv" / "101" / "manifest.json", json_text({"edition": digest, "chapters": [
        {"href": "chapter-1.xhtml", "block": "missing-block.json"}
    ]}))


def generate(output):
    output.mkdir(parents=True, exist_ok=False)
    original = epub("urn:wordperch:harbor", READING["title"], "Fixture Author")
    books = {
        "library/Shared/Harbor/Harbor.epub": original,
        "library/Shared/Harbor Duplicate/Harbor Duplicate.epub": original,
        "library/Alice Private/Harbor Other/Harbor Other.epub": epub(
            "urn:wordperch:collision", READING["title"], "Other Fixture Author", "GLASS-MARKER", cover=fixture_cover()),
        "library/Bob Private/Night Crossing/Night Crossing.epub": epub(
            "urn:wordperch:crossing", "Night Crossing", "Fixture Author", "COPPER-MARKER"),
        "revisions/Harbor.epub": epub("urn:wordperch:harbor", READING["title"], "Fixture Author", "ORCHID-ECHO"),
    }
    books["revisions/Night Crossing.epub"] = epub(
        "urn:wordperch:crossing", "Night Crossing", "Fixture Author", "MINT-REVEAL"
    )
    manifest = {}
    for name, data in books.items():
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        manifest[name] = hashlib.sha256(data).hexdigest()
    write_legacy(output / "legacy" / "early", original, False)
    write_legacy(output / "legacy" / "populated", original, True)
    put_text(output / "sha256.json", json_text(manifest))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for fixtures")
    generate(parser.parse_args().output)
