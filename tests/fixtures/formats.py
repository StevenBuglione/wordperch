#!/usr/bin/env python3
"""Writes the awkward synthetic inputs the book-format vectors are recorded on (#266) to tests/fixtures/formats/corpus/.

    python3 -I tests/fixtures/formats.py           # write them
    python3 -I tests/fixtures/formats.py --check   # fail if the committed files differ

Each file is small and made here byte by byte, with no archiving program and no compression library: deflated
entries use a tiny fixed-Huffman encoder below, so every run on every machine writes the same bytes. The text is
original and the pictures are flat shapes; like the rest of this directory, everything is CC0.

`FormatVectorsTest` reads every file here (and the books in ebooks/, comics/, pdf/ and fonts/) through the Kotlin
server's own code and writes what it answers to tests/fixtures/formats/. The Rust server's `wordperch-content`
must answer alike.

- zip/       archives that probe how java.util.zip.ZipFile reads: names, duplicates, prefixes, ZIP64, damaged
             data, methods and flags it refuses
- epub/      EPUBs with HTML that a browser-grade parser treats specially, odd hrefs and encodings, and every
             package check that refuses a book
- ebooks/    a KEPUB with nested Kobo markup and FB2 files with untidy base64 and other encodings
- comics/    a CBZ whose page names test the natural order and whose pictures have unusual headers
"""
import struct
import sys
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent / "formats" / "corpus"
DOS_TIME, DOS_DATE = 0, (0 << 9) | (1 << 5) | 1  # 1980-01-01 00:00


# --- deflate without zlib: literals only, fixed Huffman codes (RFC 1951 3.2.6) -------------------------------

class Bits:
    def __init__(self):
        self.out, self.acc, self.n = bytearray(), 0, 0

    def put(self, value, count):
        """Appends [count] bits of [value], least significant first."""
        self.acc |= value << self.n
        self.n += count
        while self.n >= 8:
            self.out.append(self.acc & 0xFF)
            self.acc >>= 8
            self.n -= 8

    def code(self, value, count):
        """Appends a Huffman code, which is written most significant bit first."""
        self.put(int(format(value, f"0{count}b")[::-1], 2), count)

    def bytes(self):
        return bytes(self.out) + (bytes([self.acc]) if self.n else b"")


def deflate(data):
    bits = Bits()
    bits.put(1, 1)  # BFINAL
    bits.put(1, 2)  # BTYPE 01: fixed codes
    for byte in data:
        if byte < 144:
            bits.code(0x30 + byte, 8)
        else:
            bits.code(0x190 + byte - 144, 9)
    bits.code(0, 7)  # end of block
    return bits.bytes()


# --- zip, written field by field so any field can be wrong ----------------------------------------------------

def entry(name, data, method=8, raw=None, **fields):
    """One archive entry: [data] is what it holds, [raw] what is written for it when that differs (damaged data)."""
    encoded = name.encode("utf-8") if isinstance(name, str) else name
    stored = raw if raw is not None else deflate(data) if method == 8 else data
    e = dict(name=encoded, data=stored, method=method, flag=0, crc=zlib.crc32(data) & 0xFFFFFFFF, size=len(data),
             csize=len(stored), local_name=None, local_extra=b"", extra=b"", local_sig=b"PK\x03\x04",
             descriptor=False)
    e.update(fields)
    return e


def zip_bytes(entries, prefix=b"", comment=b"", trailer=b"", absolute=True, total=None, zip64=False, cen_cut=0):
    body = bytearray(prefix)
    base = 0 if absolute else len(prefix)
    offsets = []
    for e in entries:
        offsets.append(len(body) - base)
        name = e["local_name"] if e["local_name"] is not None else e["name"]
        flag = e["flag"] | (0x08 if e["descriptor"] else 0)
        crc, csize, size = (0, 0, 0) if e["descriptor"] else (e["crc"], e["csize"], e["size"])
        if zip64:
            csize = size = 0xFFFFFFFF
        body += e["local_sig"] + struct.pack("<HHHHHIIIHH", 20, flag, e["method"], DOS_TIME, DOS_DATE, crc, csize,
                                             size, len(name), len(e["local_extra"]))
        body += name + e["local_extra"] + e["data"]
        if e["descriptor"]:
            body += b"PK\x07\x08" + struct.pack("<III", e["crc"], e["csize"], e["size"])
    cen = bytearray()
    for e, offset in zip(entries, offsets):
        flag = e["flag"] | (0x08 if e["descriptor"] else 0)
        csize, size, extra = e["csize"], e["size"], e["extra"]
        if zip64:
            extra = struct.pack("<HHQQ", 1, 16, size, csize) + extra
            csize = size = 0xFFFFFFFF
        cen += b"PK\x01\x02" + struct.pack("<HHHHHHIIIHHHHHII", 20, 20, flag, e["method"], DOS_TIME, DOS_DATE,
                                           e["crc"], csize, size, len(e["name"]), len(extra), 0, 0, 0, 0, offset)
        cen += e["name"] + extra
    cen_offset = len(body) - base
    count = len(entries) if total is None else total
    cen_size = len(cen) - cen_cut
    body += cen
    if zip64:
        end64 = len(body) - base
        body += b"PK\x06\x06" + struct.pack("<QHHIIQQQQ", 44, 45, 45, 0, 0, count, count, cen_size, cen_offset)
        body += b"PK\x06\x07" + struct.pack("<IQI", 0, end64, 1)
        body += b"PK\x05\x06" + struct.pack("<HHHHIIH", 0, 0, 0xFFFF, 0xFFFF, 0xFFFFFFFF, 0xFFFFFFFF, len(comment))
    else:
        body += b"PK\x05\x06" + struct.pack("<HHHHIIH", 0, 0, count, count, cen_size, cen_offset, len(comment))
    return bytes(body + comment + trailer)


def eob_in_padding():
    """Text whose deflate stream ends in a byte holding nothing but the end-of-block code."""
    text = "Five high bytes: é è à ù ç, then plain letters.".encode("utf-8")
    assert deflate(text)[-1] == 0, "the end-of-block code must start a byte of its own"
    return text


def zips():
    text = b"The lantern keeper wrote the tide times in the margin of every page.\n"
    eob = eob_in_padding()
    whole = deflate(text)
    yield "zip/plain.zip", zip_bytes([
        entry("mimetype", b"application/epub+zip", method=0), entry("a.txt", text), entry("dir/", b"", method=0),
        entry("dir/b.txt", b"second", method=0)])
    yield "zip/names-utf8.zip", zip_bytes([
        entry("café/été.txt", b"no flag", method=0),
        entry("日本.txt", b"flag 11", method=0, flag=0x800),
        entry("plain.txt", b"ascii", method=0)])
    yield "zip/duplicates.zip", zip_bytes([
        entry("a.txt", b"first copy", method=0), entry("only/", b"", method=0), entry("a.txt", b"second copy"),
        entry("both", b"a file", method=0), entry("both/", b"", method=0), entry("trail/", b"", method=0),
        entry("trail//", b"double", method=0)])
    yield "zip/bad-crc.zip", zip_bytes([
        entry("stored.txt", text, method=0, crc=0), entry("deflated.txt", text, crc=1)])
    yield "zip/method-bzip2.zip", zip_bytes([entry("a.txt", text, method=0), entry("b.bz2", b"BZh9", method=12)])
    yield "zip/encrypted.zip", zip_bytes([entry("a.txt", text, method=0, flag=1)])
    yield "zip/prefixed.zip", zip_bytes([entry("a.txt", text), entry("b.txt", b"two", method=0)],
                                        prefix=b"#!/bin/sh\necho stub\nexit 0\n", absolute=False)
    yield "zip/prefixed-absolute.zip", zip_bytes([entry("a.txt", text)], prefix=b"MZ" + b"\0" * 62)
    yield "zip/descriptor.zip", zip_bytes([entry("a.txt", text, descriptor=True),
                                           entry("b.txt", b"stored", method=0, descriptor=True)])
    yield "zip/zip64.zip", zip_bytes([entry("a.txt", text), entry("b.txt", b"two", method=0)], zip64=True)
    yield "zip/zip64-bad-extra.zip", zip_bytes([entry("a.txt", text, extra=struct.pack("<HHI", 1, 4, 0))])
    yield "zip/bad-name.zip", zip_bytes([entry(b"\xff\xfe.txt", text, method=0)])
    yield "zip/surrogate-name.zip", zip_bytes([entry(b"\xed\xa0\x80.txt", text, method=0)])
    yield "zip/deflate-truncated.zip", zip_bytes([entry("a.txt", text, raw=whole[:len(whole) // 2],
                                                        csize=len(whole) // 2)])
    yield "zip/deflate-eob-dropped.zip", zip_bytes([entry("a.txt", eob, raw=deflate(eob)[:-1],
                                                          csize=len(deflate(eob)) - 1)])
    yield "zip/deflate-trailing.zip", zip_bytes([entry("a.txt", text, raw=whole + b"junk!", csize=len(whole) + 5)])
    yield "zip/deflate-bad-block.zip", zip_bytes([entry("a.txt", text, raw=b"\x07" + whole[1:])])
    yield "zip/deflate-empty.zip", zip_bytes([entry("a.txt", b"", raw=b"", csize=0)])
    yield "zip/stored-size-mismatch.zip", zip_bytes([entry("a.txt", b"short", method=0, csize=12, size=5),
                                                     entry("b.txt", b"next", method=0)])
    yield "zip/local-header-differs.zip", zip_bytes([entry("a.txt", text, local_name=b"zzz/other-name.txt",
                                                           local_extra=b"\x99\x99\x03\x00abc")])
    yield "zip/bad-local-signature.zip", zip_bytes([entry("a.txt", text, local_sig=b"PK\x03\x05"),
                                                    entry("b.txt", b"fine", method=0)])
    yield "zip/trailing-garbage.zip", zip_bytes([entry("a.txt", text)], trailer=b"\0" * 7 + b"padding")
    yield "zip/comment.zip", zip_bytes([entry("a.txt", text)], comment=b"a comment PK\x05\x06 inside")
    yield "zip/count-low.zip", zip_bytes([entry("a.txt", b"1", method=0), entry("b.txt", b"2", method=0),
                                          entry("c.txt", b"3", method=0)], total=1)
    yield "zip/count-high.zip", zip_bytes([entry("a.txt", b"1", method=0)], total=4)
    yield "zip/directory-short.zip", zip_bytes([entry("a.txt", b"1", method=0), entry("b.txt", b"2", method=0)],
                                               cen_cut=3)
    yield "zip/only-end.zip", zip_bytes([])
    yield "zip/empty.bin", b""
    yield "zip/not-a-zip.txt", b"Just a line of text, with no archive in it.\n"


# --- EPUB -----------------------------------------------------------------------------------------------------

def container(opf="OEBPS/content.opf"):
    return (f'<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
            f'<rootfiles><rootfile full-path="{opf}" media-type="application/oebps-package+xml"/></rootfiles>'
            f'</container>').encode()


def opf(items, spine, title="Quirks", meta="", head='<?xml version="1.0" encoding="UTF-8"?>', creators=("A. Writer",)):
    manifest = "".join(f'<item id="{i}" href="{href}" media-type="{kind}"/>' for i, href, kind in items)
    refs = "".join(f'<itemref idref="{i}"/>' for i in spine)
    people = "".join(f"<dc:creator>{c}</dc:creator>" for c in creators)
    return (f'{head}<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">'
            f'<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:wordperch:quirks'
            f'</dc:identifier><dc:title>{title}</dc:title>{people}<dc:language>en</dc:language>'
            f'<dc:publisher>  Fixture\tPress  </dc:publisher>{meta}</metadata>'
            f'<manifest>{manifest}</manifest><spine>{refs}</spine></package>')


def xhtml(body, head="<title>Chapter</title>"):
    return (f'<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" '
            f'xmlns:epub="http://www.idpf.org/2007/ops"><head>{head}</head><body>{body}</body></html>').encode()


def epub(files, first="mimetype", mimetype=b"application/epub+zip"):
    entries = [entry("mimetype", mimetype, method=0)] if first == "mimetype" else []
    entries += [entry(name, data, method=0 if name.endswith(".png") else 8) for name, data in files]
    if first != "mimetype":
        entries.insert(1, entry("mimetype", mimetype, method=0))
    return zip_bytes(entries)


def png(width, height, colour, bad_crc=False):
    def chunk(kind, data, crc=None):
        crc = zlib.crc32(kind + data) & 0xFFFFFFFF if crc is None else crc
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)
    raw = (b"\x00" + bytes(colour) * width) * height
    idat = b"\x78\x01" + deflate(raw) + struct.pack(">I", zlib.adler32(raw) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0),
                                         0 if bad_crc else None)
            + chunk(b"IDAT", idat) + chunk(b"IEND", b""))


QUIRKS = [
    ("c1", "chapter one.xhtml", xhtml(
        "<h1>One</h1><p>After the self-closing title, everything is title text.</p>", head="<title/>")),
    ("c2", "café.xhtml", "﻿".encode() + xhtml(
        "<h2 id='t'>Two &amp; entities</h2><p>Euro &#x80; amp &amp no-semi &copy copy &notit; nul &#0; far "
        "&#x110000; surrogate &#55296; end.</p><p>Spaces: nbsp line　ideo\u0085next﻿bom "
        "<![CDATA[cdata]]> tab\there</p><p>Break<br/><br/>runs<br>and <b><p>one</b>two</p></p>"
        "<div hidden='hidden'>hidden text</div><svg><text>svg text</text></svg><math><mi>x</mi></math>"
        "<table><tr>foster<td>cell</td></tr></table><noscript>no script</noscript><p>A<div/>B</p>"
        "<textarea/>after textarea</body>ignored?</html>trailing text")),
    ("c3", "a+b.xhtml", xhtml(
        "<section epub:type='chapter'><h1>Three</h1><blockquote class='Epigraph'><p>A short opening quotation."
        "</p></blockquote><p>Prose with <em>emphasis</em>, <i>italic</i>, <strong>strong</strong> and a note"
        "<a epub:type='noteref' href='notes.xhtml#n%2B1'>1</a> and <sup><a href='#here'>2</a></sup>.</p>"
        "<p id='here'>Here is the second note, inside its own paragraph, long enough to stand alone.</p>"
        "<p><img src='images/a%20b.png' alt='A flat square'/>Under the picture.</p>"
        "<p><img src='../outside.png'/><img src='http://example.com/x.png'/>Pictures that leave the book.</p>"
        "<p><cite>Cited</cite> and <span>plain</span>.</p></section>")),
    ("notes", "notes.xhtml", xhtml("<aside id='n+1' epub:type='footnote'><p>The first note says that the tide "
                                   "turned twice.</p></aside>")),
]


def quirks_epub():
    items = [(i, href.replace(" ", "%20") if i == "c1" else href, "application/xhtml+xml") for i, href, _ in QUIRKS]
    items.append(("img", "images/a b.png", "image/png"))
    files = [("META-INF/container.xml", container()),
             ("OEBPS/content.opf", opf(items, [i for i, _, _ in QUIRKS]).encode())]
    files += [(f"OEBPS/{href}", data) for _, href, data in QUIRKS]
    files.append(("OEBPS/images/a b.png", png(4, 3, (200, 120, 40))))
    return epub(files)


def small_epub(opf_bytes=None, chapter=None, href="c.xhtml", extra=(), first="mimetype", mimetype=None,
               container_bytes=None):
    chapter = chapter if chapter is not None else xhtml("<p>A small chapter with some text.</p>")
    opf_bytes = opf_bytes if opf_bytes is not None else opf([("c", href, "application/xhtml+xml")], ["c"]).encode()
    files = [("META-INF/container.xml", container_bytes or container()), ("OEBPS/content.opf", opf_bytes),
             (f"OEBPS/{href}", chapter)] + list(extra)
    return epub(files, first=first, **({"mimetype": mimetype} if mimetype else {}))


def epubs():
    yield "epub/quirks.epub", quirks_epub()
    latin = opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"], title="Café à la plage",
                head='<?xml version="1.0" encoding="ISO-8859-1"?>')
    yield "epub/opf-latin1.epub", small_epub(latin.encode("latin-1"))
    utf16 = opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"], title="Καλή",
                head='<?xml version="1.0" encoding="UTF-16"?>')
    yield "epub/opf-utf16.epub", small_epub(b"\xff\xfe" + utf16.encode("utf-16-le"))
    ascii_opf = opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"], title="Naïve",
                    head='<?xml version="1.0" encoding="US-ASCII"?>')
    yield "epub/opf-ascii-high-byte.epub", small_epub(ascii_opf.encode("latin-1"))
    yield "epub/doctype.epub", small_epub(b'<?xml version="1.0"?><!DOCTYPE package []>' +
                                          opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"], head="").encode())
    yield "epub/mimetype-second.epub", small_epub(first="container")
    yield "epub/mimetype-wrong.epub", small_epub(mimetype=b"application/zip")
    yield "epub/encrypted.epub", small_epub(extra=[("META-INF/encryption.xml", b"<encryption/>")])
    yield "epub/pre-paginated.epub", small_epub(opf(
        [("c", "c.xhtml", "application/xhtml+xml")], ["c"],
        meta='<meta property="rendition:layout"> pre-paginated </meta>').encode())
    yield "epub/bad-utf8-chapter.epub", small_epub(chapter=xhtml("<p>café</p>").replace(b"\xc3\xa9", b"\xe9"))
    yield "epub/href-scheme.epub", small_epub(href="http://example.com/c.xhtml")
    yield "epub/href-query.epub", small_epub(href="c.xhtml?x=1")
    yield "epub/href-bad-escape.epub", small_epub(href="c%zz.xhtml")
    yield "epub/href-escaped.epub", small_epub(opf([("c", "c%C3%A9%20%5B1%5D.xhtml", "application/xhtml+xml")],
                                                   ["c"]).encode(), href="cé [1].xhtml")
    yield "epub/href-dotdot.epub", small_epub(opf([("c", "../c.xhtml", "application/xhtml+xml")], ["c"]).encode())
    yield "epub/duplicate-entry.epub", zip_bytes([
        entry("mimetype", b"application/epub+zip", method=0), entry("META-INF/container.xml", container()),
        entry("OEBPS/content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode()),
        entry("OEBPS/c.xhtml", xhtml("<p>one</p>")), entry("OEBPS/c.xhtml", xhtml("<p>two</p>"))])
    yield "epub/no-text.epub", small_epub(chapter=xhtml("<p>   </p><script>only code</script>"))
    yield "epub/metadata.epub", small_epub(opf(
        [("c", "c.xhtml", "application/xhtml+xml")], ["c"], title="  Spaced\n\ttitle  ",
        creators=("One", "Two", "One", "", "Tab\u0007Bell", "x" * 257)).encode())


# --- KEPUB and FB2 --------------------------------------------------------------------------------------------

def kepub():
    body = ('<div id="book-columns"><div id="book-inner"><p><span class="koboSpan" id="kobo.1.1">First '
            '<span class="koboSpan" id="kobo.1.2">nested</span> sentence.</span> <SPAN CLASS="koboSpan">Upper'
            '</SPAN> <span class="other">kept</span></p><div class="note"><span class="koboSpan">In a div.'
            '</span></div></div></div>')
    return small_epub(chapter=xhtml(body) + b"\xff stray byte")


def fb2(encoding, text_bytes):
    return (f'<?xml version="1.0" encoding="{encoding}"?>'.encode() + text_bytes)


FB2_BODY = (
    '<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">'
    '<description><title-info><book-title>  Odd\tFB2  </book-title><author><first-name>Ada</first-name>'
    '<last-name>Field</last-name></author><lang>en-GB</lang></title-info></description>'
    '<body><title><p>Main</p></title><section><title><p>Outer</p></title><p>Text with <emphasis>stress</emphasis>'
    ' and a note<a l:href="#n1" type="note">1</a>.</p><section><title><p>Inner</p></title><p>Nested &amp; '
    'deeper.</p><image l:href="#pic"/></section></section></body>'
    '<body name="notes"><section id="n1"><title><p>1</p></title><p>The note.</p></section></body>'
    '<binary id="pic" content-type="image/png">{png}</binary></FictionBook>')


def fb2s():
    import base64
    raw = base64.b64encode(png(2, 2, (10, 200, 90))).decode()
    untidy = "\n ".join(raw[i:i + 19] for i in range(0, len(raw), 19)).rstrip("=") + "*!"
    yield "ebooks/untidy.fb2", fb2("utf-8", FB2_BODY.format(png=untidy).encode("utf-8"))
    latin = FB2_BODY.format(png=raw).replace("Odd", "Café")
    yield "ebooks/latin1.fb2", fb2("ISO-8859-1", latin.encode("latin-1", errors="strict"))
    yield "ebooks/nested.kepub.epub", kepub()


# --- comics ---------------------------------------------------------------------------------------------------

def gif(screen, image):
    """A GIF whose logical screen and first image differ in size."""
    lzw = bytes([2, 2, 0x44, 0x01, 0])  # minimum code size, one sub-block (clear, end), terminator
    return (b"GIF89a" + struct.pack("<HHBBB", *screen, 0, 0, 0) + b"\x2c" + struct.pack("<HHHHB", 0, 0, *image, 0)
            + lzw + b"\x3b")


def bmp(width, height):
    """A BMP stored top down: a negative height."""
    row = (b"\x10\x80\xf0" * width).ljust((width * 3 + 3) // 4 * 4, b"\0")
    pixels = row * abs(height)
    return (b"BM" + struct.pack("<IHHI", 54 + len(pixels), 0, 0, 54)
            + struct.pack("<IiiHHIIiiII", 40, width, height, 1, 24, 0, len(pixels), 2835, 2835, 0, 0) + pixels)


def jpeg_header(width, height):
    """Only the start of a JPEG: its frame header and nothing after it."""
    return b"\xff\xd8\xff\xc0" + struct.pack(">HBHHB", 17, 8, height, width, 3) + bytes(
        [1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1])


def tiff(width, height):
    entries = [(256, 3, 1, width), (257, 3, 1, height), (258, 3, 1, 8), (259, 3, 1, 1), (262, 3, 1, 1),
               (273, 4, 1, 8), (277, 3, 1, 1), (278, 3, 1, height), (279, 4, 1, width * height)]
    ifd = struct.pack("<H", len(entries)) + b"".join(struct.pack("<HHII", *e) for e in entries) + b"\0\0\0\0"
    return b"II*\0" + struct.pack("<I", 8) + ifd


def webp_lossless(width, height):
    bits = (width - 1) | ((height - 1) << 14)
    vp8l = b"\x2f" + struct.pack("<I", bits) + b"\0\0\0"
    return b"RIFF" + struct.pack("<I", 4 + 8 + len(vp8l)) + b"WEBP" + b"VP8L" + struct.pack("<I", len(vp8l)) + vp8l


def comics():
    info = ('<?xml version="1.0"?><ComicInfo><Series>  Odd\n Pages </Series><Number>7</Number>'
            '<Writer>Ada Field, Bo Line</Writer><LanguageISO>en</LanguageISO><Manga>YesAndRightToLeft</Manga>'
            '</ComicInfo>').encode()
    pages = [
        ("page 10.png", png(30, 40, (200, 30, 30))),
        ("page 2.png", png(20, 30, (30, 200, 30))),
        ("Page 1a.png", png(24, 36, (30, 30, 200))),
        ("page01.png", png(26, 38, (90, 90, 90))),
        ("page 2.PNG", png(22, 33, (90, 30, 90))),
        ("p٣.png", png(21, 31, (10, 10, 10))),
        ("bad-crc.png", png(25, 35, (1, 2, 3), bad_crc=True)),
        ("screen.gif", gif((40, 50), (10, 12))),
        ("top-down.bmp", bmp(5, -7)),
        ("header-only.jpg", jpeg_header(33, 44)),
        ("tiff-named.jpg", tiff(9, 11)),
        ("lossless.webp", webp_lossless(17, 19)),
        ("not-a-picture.jpeg", b"plain text pretending"),
        (".hidden.png", png(5, 5, (0, 0, 0))),
        ("__MACOSX/page 3.png", png(5, 5, (0, 0, 0))),
        ("notes.txt", b"Not a page."),
        ("ComicInfo.xml", info),
    ]
    yield "comics/odd.cbz", zip_bytes([entry(name, data, method=0) for name, data in pages])


def files():
    for generator in (zips, epubs, fb2s, comics):
        yield from generator()


def main():
    check = "--check" in sys.argv[1:]
    stale = []
    written = {}
    for name, data in files():
        assert name not in written, name
        written[name] = data
        path = OUT / name
        if check:
            if not path.is_file() or path.read_bytes() != data:
                stale.append(name)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    extra = sorted(str(p.relative_to(OUT)) for p in OUT.rglob("*") if p.is_file()
                   and str(p.relative_to(OUT)) not in written) if OUT.exists() else []
    if check and (stale or extra):
        sys.exit(f"tests/fixtures/formats/corpus differs from formats.py: {stale + extra}")
    if not check:
        for name in extra:
            (OUT / name).unlink()
        print(f"wrote {len(written)} files to {OUT}")


if __name__ == "__main__":
    main()
