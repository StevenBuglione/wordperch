#!/usr/bin/env python3
"""Writes the synthetic ebooks for other formats (#126) to tests/fixtures/ebooks/.

    python3 -I tests/fixtures/ebooks.py           # write them
    python3 -I tests/fixtures/ebooks.py --check   # fail if the committed files differ

Every book is original text written for WordPerch, with pictures drawn here from flat colours. Archives are written
with Python's own zipfile, stored and dated 1980-01-01, so every run gives the same bytes.

- orchard.epub          a plain EPUB 3: three chapters, a footnote and a picture
- orchard.kepub.epub    the same book as a Kobo writes it: koboSpan spans, book-columns/book-inner wrappers, kobo.js
- lighthouse.fb2        FictionBook 2: sections and a nested one, epigraph, poem, table, emphasis, notes,
                        a cover and an inline picture, in windows-1251 to prove the declared encoding is read
- lighthouse.fb2.zip    the same FB2 in a zip, as FB2 files are often shared
- plain.azw3, locked.azw3  Kindle headers (BOOKMOBI), the second with its text marked encrypted
- broken.fb2            a FictionBook that isn't well-formed XML
"""
import base64
import io
import struct
import sys
import zipfile
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent / "ebooks"
DATE = (1980, 1, 1, 0, 0, 0)


def png(width, height, colour):
    """A flat picture, so books have real images without any artwork."""
    row = b"\x00" + bytes(colour) * width
    raw = row * height

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def epub(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
        for name, data in [("mimetype", b"application/epub+zip")] + files:
            info = zipfile.ZipInfo(name, DATE)
            info.compress_type = zipfile.ZIP_STORED
            info.create_system = 0
            z.writestr(info, data)
    return out.getvalue()


CHAPTERS = [
    ("The gate", [
        "Mara found the orchard gate open on the first cold morning of the year.",
        "The apples had gone, but the trees still smelled of them, sweet and faintly sour.",
    ]),
    ("The well", [
        "At the centre of the orchard stood a well with a roof of grey slate.*",
        "She dropped a pebble and counted to four before it answered.",
    ]),
    ("The ladder", [
        "A ladder leaned against the oldest tree, its rungs worn pale by many hands.",
        "From the top she could see the river, and the bridge, and the road home.",
    ]),
]
NOTE = "The slate came from the quarry beyond the hill."


def chapter_xhtml(index, title, paras, kobo):
    def sentence(text, p, s):
        if not kobo:
            return text
        return f'<span class="koboSpan" id="kobo.{p}.{s}">{text}</span>'

    body = []
    body.append(f"<h1>{sentence(title, 1, 1)}</h1>")
    for p, text in enumerate(paras, start=2):
        parts = text.split("*")
        inner = sentence(parts[0], p, 1)
        if len(parts) > 1:
            inner += '<sup><a epub:type="noteref" href="notes.xhtml#n1">1</a></sup>'
        body.append(f"<p>{inner}</p>")
    if index == 1:
        body.append('<div class="figure"><img src="../images/well.png" alt="A stone well"/></div>')
    content = "\n".join(body)
    if kobo:
        content = f'<div id="book-columns"><div id="book-inner">\n{content}\n</div></div>'
    head = '<script type="text/javascript" src="../js/kobo.js"></script>' if kobo else ""
    return (f'<?xml version="1.0" encoding="UTF-8"?>\n<html xmlns="http://www.w3.org/1999/xhtml" '
            f'xmlns:epub="http://www.idpf.org/2007/ops"><head><title>{title}</title>{head}</head>\n'
            f"<body>\n{content}\n</body></html>\n").encode()


def orchard(kobo):
    items = "".join(f'<item id="c{i}" href="text/chapter-{i}.xhtml" media-type="application/xhtml+xml"/>\n' for i in range(1, 4))
    spine = "".join(f'<itemref idref="c{i}"/>\n' for i in range(1, 4))
    js = '<item id="kobo" href="js/kobo.js" media-type="application/javascript"/>\n' if kobo else ""
    opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:wordperch:fixture:orchard</dc:identifier>
<dc:title>The Quiet Orchard</dc:title>
<dc:creator>WordPerch Fixtures</dc:creator>
<dc:language>en</dc:language>
<meta property="dcterms:modified">2000-01-01T00:00:00Z</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
{items}<item id="notes" href="text/notes.xhtml" media-type="application/xhtml+xml"/>
<item id="well" href="images/well.png" media-type="image/png"/>
{js}</manifest>
<spine>
{spine}<itemref idref="notes" linear="no"/>
</spine>
</package>
""".encode()
    nav = ('<?xml version="1.0" encoding="UTF-8"?>\n<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">'
           '<head><title>Contents</title></head><body><nav epub:type="toc"><ol>'
           + "".join(f'<li><a href="text/chapter-{i}.xhtml">{t}</a></li>' for i, (t, _) in enumerate(CHAPTERS, start=1))
           + "</ol></nav></body></html>\n").encode()
    note_text = f'<span class="koboSpan" id="kobo.1.1">{NOTE}</span>' if kobo else NOTE
    notes = ('<?xml version="1.0" encoding="UTF-8"?>\n<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">'
             f'<head><title>Notes</title></head><body>\n<aside epub:type="footnote" id="n1"><p>{note_text}</p></aside>\n</body></html>\n').encode()
    files = [
        ("META-INF/container.xml", b'<?xml version="1.0" encoding="UTF-8"?>\n<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
         b'<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>\n'),
        ("OEBPS/content.opf", opf),
        ("OEBPS/nav.xhtml", nav),
    ]
    files += [(f"OEBPS/text/chapter-{i}.xhtml", chapter_xhtml(i - 1, t, p, kobo)) for i, (t, p) in enumerate(CHAPTERS, start=1)]
    files += [("OEBPS/text/notes.xhtml", notes), ("OEBPS/images/well.png", png(40, 30, (90, 110, 130)))]
    if kobo:
        files += [("OEBPS/js/kobo.js", b"/* Kobo's reading script would be here. */\n")]
    return epub(files)


def lighthouse():
    cover = base64.encodebytes(png(60, 90, (30, 60, 90))).decode()
    lamp = base64.encodebytes(png(20, 20, (240, 200, 60))).decode()
    text = f"""<?xml version="1.0" encoding="windows-1251"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
<description>
<title-info>
<genre>prose</genre>
<author><first-name>Ilse</first-name><middle-name>K.</middle-name><last-name>Varga</last-name></author>
<author><nickname>Fixture</nickname></author>
<book-title>The Lighthouse Keeper's Year</book-title>
<lang>en</lang>
<coverpage><image l:href="#cover.png"/></coverpage>
</title-info>
<publish-info><publisher>WordPerch Fixtures</publisher></publish-info>
</description>
<body>
<title><p>The Lighthouse Keeper's Year</p></title>
<epigraph><p>Every light is a promise to someone you will never meet.</p><text-author>A keeper's saying</text-author></epigraph>
<section id="winter">
<title><p>Winter</p></title>
<p>The lamp needed oil every <emphasis>four</emphasis> hours, and the keeper never missed a turn.<a l:href="#note1" type="note">[1]</a></p>
<empty-line/>
<p>Snow came sideways off the sea and stuck to the glass like <strong>wet paper</strong>.</p>
<section id="storm">
<title><p>The storm</p></title>
<p>On the longest night the wind took a shutter clean off its hinges <image l:href="#lamp.png"/> and the lamp burned on.</p>
</section>
</section>
<section id="spring">
<title><p>Spring</p><p>and the boats</p></title>
<p>The fishing boats came back one by one, each sounding its horn as it passed the rocks.</p>
<poem><title><p>The keeper's tally</p></title>
<stanza><v>One for the morning,</v><v>two for the tide,</v></stanza>
<stanza><v>three for the sailors</v><v>safe inside.</v></stanza>
</poem>
<table><tr><th>Month</th><th>Ships</th></tr><tr><td>March</td><td>12</td></tr></table>
<p>Rendered in the old ledger's hand: «свет», the word for light.</p>
</section>
</body>
<body name="notes">
<title><p>Notes</p></title>
<section id="note1"><title><p>1</p></title><p>Oil lamps were replaced by electric ones much later.</p></section>
</body>
<binary id="cover.png" content-type="image/png">{cover}</binary>
<binary id="lamp.png" content-type="image/png">{lamp}</binary>
</FictionBook>
"""
    return text.encode("windows-1251")


def kindle(encrypted):
    """A Palm database header naming a Mobipocket book, with one record whose PalmDOC header says how it's encrypted."""
    name = b"Fixture_Kindle".ljust(32, b"\x00")
    header = name + struct.pack(">HHIIIIII", 0, 0, 0, 0, 0, 0, 0, 0) + b"BOOK" + b"MOBI" + struct.pack(">IIH", 0, 0, 1)
    first = len(header) + 8 + 2
    records = struct.pack(">IBBH", first, 0, 0, 0) + b"\x00\x00"
    palmdoc = struct.pack(">HHIHHHH", 2, 0, 100, 1, 4096, 2 if encrypted else 0, 0)
    return header + records + palmdoc + b"MOBI" + b"\x00" * 64


def files():
    fb2 = lighthouse()
    zipped = io.BytesIO()
    with zipfile.ZipFile(zipped, "w", zipfile.ZIP_STORED) as z:
        info = zipfile.ZipInfo("lighthouse.fb2", DATE)
        info.create_system = 0
        z.writestr(info, fb2)
    return {
        "orchard.epub": orchard(False),
        "orchard.kepub.epub": orchard(True),
        "lighthouse.fb2": fb2,
        "lighthouse.fb2.zip": zipped.getvalue(),
        "plain.azw3": kindle(False),
        "locked.azw3": kindle(True),
        "broken.fb2": b'<?xml version="1.0" encoding="UTF-8"?>\n<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0"><body><p>Unclosed\n',
    }


def main():
    check = "--check" in sys.argv[1:]
    bad = []
    for name, data in files().items():
        path = OUT / name
        if check:
            if not path.is_file() or path.read_bytes() != data:
                bad.append(name)
        else:
            OUT.mkdir(exist_ok=True)
            path.write_bytes(data)
    if bad:
        sys.exit("Ebook fixtures differ: " + ", ".join(bad) + ". Run python3 -I tests/fixtures/ebooks.py.")
    print(f"{len(files())} ebook fixtures {'match' if check else 'written'}")


if __name__ == "__main__":
    main()
