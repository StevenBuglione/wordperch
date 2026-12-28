"""Writes the made-up books as EPUBs, with drawn covers."""
from html import escape
from io import BytesIO
from pathlib import Path
import subprocess
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo

from . import almanac, words

ROOT = Path(__file__).resolve().parents[3]
FONT = ROOT / "apps/flutter/assets/newsreader.ttf"
XHTML = '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">'
LANTERN, STAIR, BEES, LAMPS = "The River Gate", "The Ninth Stair", "A Year with Bees", "The Lamplighters"

# title, author, series and number, chapters begin at, colours of the cover
NOVELS = (
    (LANTERN, "Mara Quill", None, None, 0, ("0x10363d", "0x2f7f7a")),
    (STAIR, "Ines Calder", None, None, 3, ("0x2a1f3d", "0x6d4b86")),
    (LAMPS, "Tobias Wren", "Harbour Lights", 1, 6, ("0x6b2d12", "0xd08a3a")),
    ("The Pilot’s Daughter", "Tobias Wren", "Harbour Lights", 2, 9, ("0x12324f", "0x4d8fbf")),
    ("The Salt Bell", "Tobias Wren", "Harbour Lights", 3, 2, ("0x3b3f2a", "0x8f9c56")),
    ("Low Water", "Noor Ashdown", None, None, 5, ("0x20262e", "0x67788c")),
    ("The Orchard Clock", "Ines Calder", None, None, 8, ("0x4b1628", "0xb04a5f")),
)


def drawn(path, title, author, colours, size=(800, 1200)):
    """A plain cover: two colours that run into each other, the title and the author."""
    wide, high = size
    lines, line = [], ""
    for word in title.split():
        if line and len(line) + len(word) > 11:
            lines.append(line)
            line = word
        else:
            line = f"{line} {word}".strip()
    lines.append(line)
    texts = [(said, wide // 8, high * (.2 if high > wide else .3) + n * wide / 7) for n, said in enumerate(lines)]
    texts.append((author, wide // 18, high * .88))
    filters = []
    for n, (said, big, y) in enumerate(texts):
        (held := path.with_suffix(f".{n}.txt")).write_text(said, encoding="utf-8")
        filters.append(f"drawtext=fontfile={FONT}:textfile={held}:fontsize={big}:fontcolor=0xF6EFE2:x=(w-tw)/2:y={y:.0f}")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                    f"gradients=size={wide}x{high}:c0={colours[0]}:c1={colours[1]}:x0=0:y0=0:x1={wide}:y1={high}:duration=1:speed=0.00001",
                    "-vf", ",".join(filters), "-frames:v", "1", "-q:v", "3", str(path)], check=True)
    for n in range(len(texts)):
        path.with_suffix(f".{n}.txt").unlink()
    return path


def epub(target, title, author, chapters, cover, series=None, number=None, description="A made-up book for trying WordPerch."):
    """[chapters] are pairs of a name and its XHTML."""
    key = "one-sitting-" + "".join(c for c in title.lower() if c.isalnum())
    files = [(f"c{n}.xhtml", name, f"{XHTML}<head><title>{escape(name)}</title></head><body><h2>{escape(name)}</h2>{body}</body></html>")
             for n, (name, body) in enumerate(chapters, 1)]
    belongs = "" if series is None else (f'<meta property="belongs-to-collection" id="s">{escape(series)}</meta>'
                                         '<meta refines="#s" property="collection-type">series</meta>'
                                         f'<meta refines="#s" property="group-position">{number}</meta>')
    items = "".join(f'<item id="i{n}" href="{file}" media-type="application/xhtml+xml"/>' for n, (file, _, _) in enumerate(files))
    package = f"""<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">{key}</dc:identifier><dc:title>{escape(title)}</dc:title>
<dc:creator>{escape(author)}</dc:creator><dc:language>en</dc:language><dc:description>{escape(description)}</dc:description>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>{belongs}</metadata><manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="cover" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>{items}</manifest>
<spine>{''.join(f'<itemref idref="i{n}"/>' for n in range(len(files)))}</spine></package>"""
    contents = "".join(f'<li><a href="{file}">{escape(name)}</a></li>' for file, name, _ in files)
    held = {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>'
        '<rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>',
        "book.opf": package,
        "nav.xhtml": f'{XHTML}<head><title>Contents</title></head><body><nav epub:type="toc"><ol>{contents}</ol></nav></body></html>',
        "cover.jpg": cover.read_bytes(), **{file: body for file, _, body in files}}
    buffer = BytesIO()
    with ZipFile(buffer, "w") as book:
        for name, body in held.items():
            entry = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            entry.compress_type = ZIP_STORED if name in ("mimetype", "cover.jpg") else ZIP_DEFLATED
            book.writestr(entry, body)
    target.write_bytes(buffer.getvalue())


def paragraphs(texts):
    return "".join(f"<p>{escape(text)}</p>" for text in texts)


def write(folder):
    folder.mkdir(parents=True, exist_ok=True)
    cover = folder / "cover.jpg"
    for title, author, series, number, begins, colours in NOVELS:
        drawn(cover, title, author, colours)
        told = words.chapters_of_night(12, begins)
        if title == STAIR:
            told[:4] = [(name, [*texts, *more]) for (name, texts), (_, more) in zip(words.STAIR, told)]
        if title == LANTERN:
            told = [(name, [*texts, *words.scene(n)]) for n, (name, texts) in enumerate(told)]
        epub(folder / f"{title}.epub", title, author, [(name, paragraphs(texts)) for name, texts in told], cover, series, number)
    drawn(cover, almanac.TITLE, almanac.AUTHOR, ("0x2d3a3f", "0xb9b2a0"))
    epub(folder / f"{almanac.TITLE}.epub", almanac.TITLE, almanac.AUTHOR, [(name, paragraphs(texts)) for name, texts in almanac.STORY], cover)
    head, *rows = words.BEES_TABLE
    table = ("<table><thead><tr>" + "".join(f"<th>{cell}</th>" for cell in head) + "</tr></thead><tbody>"
             + "".join("<tr>" + "".join(f"<td>{cell}</td>" for cell in row) + "</tr>" for row in rows) + "</tbody></table>")
    drawn(cover, BEES, "Hanne Lund", ("0x7a5200", "0xe0a92e"))
    epub(folder / f"{BEES}.epub", BEES, "Hanne Lund",
         [(name, paragraphs(texts) + (table if name == "The Hive" else "")) for name, *texts in words.BEES], cover)
    cover.unlink()
