"""Generate disposable, original book bytes for the integration suite."""
from argparse import ArgumentParser
import hashlib
from html import escape
import io
import json
from pathlib import Path
import struct
from zipfile import ZIP_STORED, ZipFile, ZipInfo
import zlib

HERE = Path(__file__).parent
READING = json.loads((HERE / "reading.json").read_text(encoding="utf-8"))
CONTAINER = """<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="EPUB/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"""
XHTML = '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"'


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
    put_text(output / "sha256.json", json_text(manifest))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for fixtures")
    generate(parser.parse_args().output)
