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
- fonts/     fonts with odd directories and names, every cmap format, composite glyphs, CFF fonts (named and
             CID-keyed), WOFF, WOFF2 with transformed glyf, loca and hmtx (in stored Brotli metablocks), collections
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
    yield from epub_rules()
    yield from epub_fuzz()


# --- EPUB: the HTML, XML and package rules the Rust port must match (#266) -------------------------------------

def deflate_runs(data):
    """Deflate that writes each run of one byte as 258-byte matches, for the text limits' megabyte chapters."""
    bits = Bits()
    bits.put(1, 1)
    bits.put(1, 2)
    i = 0
    while i < len(data):
        byte = data[i]
        bits.code(0x30 + byte, 8) if byte < 144 else bits.code(0x190 + byte - 144, 9)
        i += 1
        while data[i:i + 258] == bytes([byte]) * 258:
            bits.code(0xC5, 8)  # length 258
            bits.code(0, 5)  # distance 1
            i += 258
    bits.code(0, 7)
    return bits.bytes()


def book(chapters, extra_items=(), files=(), opf_path="OEBPS/content.opf", **opf_fields):
    """An EPUB of [chapters] (id, href, bytes) in spine order, with [extra_items] in the manifest only."""
    items = [(i, href, "application/xhtml+xml") for i, href, _ in chapters] + list(extra_items)
    folder = opf_path.rpartition("/")[0]
    prefix = folder + "/" if folder else ""
    out = [("META-INF/container.xml", container(opf_path)),
           (opf_path, opf(items, [i for i, _, _ in chapters], **opf_fields).encode())]
    out += [(prefix + href, data) for _, href, data in chapters] + list(files)
    return epub(out)


def raw_html(text):
    return text.encode("utf-8")


# Each is one chapter's body, or a whole document when it starts with "<".
HTML_RULES = [
    # Misnested and unclosed markup, as the HTML parsing algorithm repairs it.
    "<p>1<b>2<i>3</b>4</i>5</p><p>a<b>b<p>c</b>d</p><div><p>open<div>inner</div>after</div>",
    "<b><p>bold paragraph</b> still bold?</p><a href='#x'>one<a href='#y'>two</a></a><p>x</p></p>y",
    "<ul><li>one<li>two<ul><li>nested</ul>three</ul><dl><dt>term<dd>definition<dt>next</dl>",
    "<h1>One<h2>Two</h1>Three</h2><h3>Three <h4>four</h4></h3>",
    "<table>stray<tr>row text<td>a<td>b<table><tr><td>inner</table>c</table>after",
    "<table><caption>cap</caption><colgroup><col></colgroup><tbody><tr><th>h<td>d</tbody><tfoot><tr><td>f</table>",
    "<select><option>one<option>two<optgroup><option>three</select> chosen <select>x<b>y</b></select>",
    "<p>text</br>broken</p></p><p>after</p><br/><br><wbr>joined<hr>ruled",
    "<ruby>漢<rp>(</rp><rt>kan</rt><rp>)</rp>字<rt>ji</rt></ruby> and <ruby><rb>base<rtc>top</rtc></ruby>",
    "<form><input value='in'><button>press<button>again</button></button><form>nested</form></form>",
    "<pre>\nleading newline\n  kept  spaces</pre><pre>\n\ntwo newlines</pre><listing>\nlisting</listing>",
    "<textarea>\nfirst <b>not bold</b></textarea><title>body title</title><xmp><b>raw</b></xmp>",
    "<p>before<!-- a comment -->after<![CDATA[bogus]]>end<!--> short<!---> shorter</p><?php echo 1 ?>pi",
    "<p><image src='images/a b.png'>converted image</p><frameset><frame></frameset>",
    "<noscript><p>hidden by <b>noscript</b></p></noscript><template><p>template text</p></template>"
    "<iframe>iframe <b>text</b></iframe><object>object text</object><noembed>noembed</noembed>"
    "<noframes>noframes</noframes><style>p{}</style><script>var x = '</p>';</script>after scripts",
    "<p hidden>hidden</p><p HIDDEN=''>upper hidden</p><div hidden='false'>hidden too</div><p>shown</p>",
    "<svg><title>svg title</title><foreignObject><p>foreign</p></foreignObject></svg><math><mtext>m"
    "</mtext><annotation-xml encoding='text/html'><p>html in math</p></annotation-xml></math>outside",
    "<p>&amp; &lt; &gt; &quot; &apos; &nbsp; &ensp; &emsp; &thinsp; &zwnj; &zwj; &lrm; &shy; &NotANamedOne; "
    "&ampx &copy2 &notin; &notit; &not; &#65;&#x42;&#X43; &#x; &#; &#xD800;&#xDC00; &#xDBFF;x &#128; &#x9F; "
    "&#x81; &#0; &#x10FFFF; &#x110000; &#99999999999; &#x7F; &#11;</p>",
    "<p title='&copy=x' alt='a&ampb'>attribute entities</p><p>tabs\tand\fform\x0bvt feeds</p>",
    "<p>spaces: nbsp en em thin air ls ps nnbsp mmsp　ideo"
    "\u0085nel᠎mvs​zwsp­shy﻿bom ogham</p>",
    "<div><span>in</span>line<div>block</div><span>after</span></div><section>sec<article>art</article></section>",
    "<p>one</p>\n\n\t <p> two </p>   <div>\n</div><p> </p><p>three</p>",
    "<p>" + "deep " + "<span>" * 300 + "spans" + "</span>" * 300 + "</p>",
    "<div>" * 600 + "deep text" + "</div>" * 600 + "<p>after the deep divs</p>",
    "<p>emoji \U0001F600 and astral \U00010400 text</p><p>combining é and rtl אב</p>",
    "<BODY><P CLASS=Upper>UPPER CASE <B>TAGS</B></P><Br><SPAN Hidden>gone</SPAN>",
    "<p>a</p></body> after body",
    "<p>a</p></body>\n<p>paragraph after body</p>",
    "<p>a</p></html> after html",
    "<p>a</p></body></html>\n\n<b>bold after html</b>",
    "<p>a</p></body><!-- comment --> <i>x</i>",
    '<!DOCTYPE html><html><head><title>t</title></head><body><p>doctype html5</p></body></html>',
    '<html><head><meta charset="iso-8859-1"><title>t</title></head><body><p>café meta</p></body></html>',
    '<p>no html or body</p>',
    '<html><head><title>t</title><p>in head</p><body><p>body</p>',
    '<html><body><p>one</p></body><body class="second"><p>two</p></body></html>',
    '<frameset><frame src="a.html"></frameset><noframes><p>frames</p></noframes>',
    '<?xml version="1.0"?>\r\n<html>\r\n<body>\r\n<p>crlf\r\nlines</p>\r\n<pre>\r\npre\r\nline</pre></body></html>',
    '<head><title>t</title></head><plaintext><p>plain &amp; <b>text</b> &#xD800; to the end',
    "inline</body> after body",
    "inline</html> after html",
    "<i>a</i></body>\n\n<i>b</i> c",
    "x</body></html> <span>y</span>",
    "<noscript><!-- </noscript> --></noscript>after a comment in noscript",
    "<noscript><p>island <b>markup</b></p></noscript><p>after island</p>",
    "<p>image alts</p><img src='images/a b.png' alt='cr\r\nlf'/><img src='images/a b.png' alt='lone\rcr'/>",
]


def html_rules_epub():
    chapters = []
    for n, body in enumerate(HTML_RULES):
        data = raw_html(body) if body.startswith(("<!", "<?", "<html", "<head", "<p>no html")) else xhtml(body)
        chapters.append((f"r{n}", f"rules/r{n:02d}.xhtml", data))
    return book(chapters, extra_items=[("img", "images/a b.png", "image/png")],
                files=[("OEBPS/images/a b.png", png(2, 2, (10, 20, 30)))])


NOTES = [
    ("n1", "text/one.xhtml", xhtml(
        "<h1>Notes <em>one</em></h1><blockquote><p>An opening quotation before any prose.</p></blockquote>"
        "<p>Ref <a epub:type='noteref' href='notes.xhtml#n1'>1</a>, <a role='doc-noteref' href='notes.xhtml#n2'>2"
        "</a>, <sup><a href='#local'>3</a></sup>, <a href='notes.xhtml#n3'><sup>4</sup></a>, <a href='notes.xhtml#n4'"
        ">not a note</a>, <sup><a href='notes.xhtml'>5</a></sup>, <sup><a href='#'>6</a></sup>,"
        " <sup><a href='missing.xhtml#n1'>7</a></sup>, <sup><a href='../../outside.xhtml#n1'>8</a></sup>,"
        " <sup><a href='notes.xhtml#n%41'>9</a></sup>, <sup><a href='notes.xhtml#dup'>10</a></sup>,"
        " <sup><a href='notes.xhtml#short'>11</a></sup>, <sup><a href='notes.xhtml#n%zz'>12</a></sup>,"
        " <sup><a href='notes.xhtml#caf%C3%A9'>13</a></sup>, <sup><a href='http://example.com/n#1'>14</a></sup>,"
        " <sup><a href='notes.xhtml#long'>15</a></sup>, <sup><a href='notes.xhtml#a+b'>16</a></sup>,"
        " <sup><a href='notes.xhtml#body'>17</a></sup>, <sup><a href='notes.xhtml#html'>18</a></sup>,"
        " <sup><a href='notes.xhtml#in-noscript'>19</a></sup>, <sup><a href='notes.xhtml#space%20id'>20</a></sup>,"
        " <sup><a href='notes.xhtml#crpre'>21</a></sup>, <sup><a href='notes.xhtml#lfpre'>22</a></sup>"
        "</p><p id='local'>A local note, long enough to stand by itself here.</p>"
        "<p><i>Italic <b>bold italic</b></i> <cite>cite</cite> <strong>  spaced strong  </strong><em></em></p>"
        "<div class='EPIGRAPH-like'><p>Class epigraph after prose.</p></div><blockquote><p>A quotation after "
        "prose is not an epigraph.</p></blockquote><h2 epub:type='title'>Two <span>parts</span></h2>"
        "<p><img src='../images/pic.png' alt='  '/><img src='../images/pic.png' alt='" + "long alt " * 40 + "'/>"
        "<img src=''/><img src='data:image/png;base64,AAAA'/><img src='../images/pic%2Epng#frag'/>"
        "<img src='../images/%E2%82%AC.gif' alt='euro'/><image xlink:href='../images/pic.png'/>"
        "<img src='../images/pic.png' alt='" + "\U0001F600" * 151 + "'/></p><p>After pictures.</p>"
        "<img src='../images/last.jpg' alt='at the end'/>")),
    ("n2", "text/notes.xhtml", xhtml(
        "<aside id='n1' epub:type='footnote'><p>The first note, in an aside.</p></aside>"
        "<p><a id='n2'></a>Second note text follows a bare anchor.</p>"
        "<ol><li id='n3'>Third, a list item note.</li><li><span id='nA'>A</span> short span in an item.</li></ol>"
        "<p id='n4'>Fourth.</p><p id='dup'>First of two duplicate ids.</p><p id='dup'>Second duplicate.</p>"
        "<div><span id='short'>tiny</span></div><p id='café'>Accented id note text.</p>"
        "<p id='long'>" + "A long note sentence. " * 60 + "</p><p id='a b'>Plus became a space.</p>"
        "<p id='a+b'>Plus kept.</p><p id='space id'>Space in id.</p>"
        "<noscript><p id='in-noscript'>Inside noscript.</p></noscript>"
        "<div>Around the pre: <pre id='crpre'>abcdefg\r\nhij</pre></div>"
        "<div>Around the other pre: <pre id='lfpre'>abcdefghi\nhij</pre></div>", head="<title>Notes</title>")),
    ("n3", "text/edge.xhtml", raw_html(
        "<html id='html'><body id='body'><p>Edge <sup><a href='notes.xhtml#body'>1</a></sup> and "
        "<sup><a href='edge.xhtml#body'>2</a></sup> <sup><a href='#html'>3</a></sup></p></body></html>")),
]


def notes_epub():
    images = [("pic", "images/pic.png", "image/png"), ("euro", "images/€.gif", "image/gif"),
              ("last", "images/last.jpg", "image/jpeg"), ("svg", "images/v.svg", "image/svg+xml"),
              ("empty", "images/empty.png", "image/png"), ("webp", "images/w.webp", "image/webp")]
    gif_bytes = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;"
    files = [("OEBPS/images/pic.png", png(3, 1, (1, 2, 3))), ("OEBPS/images/€.gif", gif_bytes),
             ("OEBPS/images/last.jpg", b"\xff\xd8\xff\xd9"), ("OEBPS/images/v.svg", b"<svg/>"),
             ("OEBPS/images/empty.png", b""), ("OEBPS/images/w.webp", b"RIFF\x04\x00\x00\x00WEBP"),
             ("OEBPS/images/unlisted.png", png(1, 1, (0, 0, 0)))]
    return book(NOTES, extra_items=images, files=files)


def metadata_opf(meta, version="1.0", encoding="UTF-8"):
    return (f'<?xml version="{version}" encoding="{encoding}"?><package xmlns="http://www.idpf.org/2007/opf" '
            f'version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">{meta}</metadata><manifest>'
            f'<item id="c" href="c.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c"/>'
            f'</spine></package>')


def metadata_epubs():
    dc = lambda name, value: f"<dc:{name}>{value}</dc:{name}>"
    creators = ["One", "Two", "One", "", "  ", "Ctrl&#x85;NEL", "x" * 257, "y" * 256, "<![CDATA[Cdata & co]]>",
                "Nested <span>child</span> text", "Tab\tand\nnewline  runs", " nbsp　ideo "]
    creators += [f"Creator {n}" for n in range(20)]
    meta = (dc("title", "  ") + dc("title", " The real  title ") + "".join(dc("creator", c) for c in creators)
            + "".join(dc("language", f"l{n}") for n in range(12)) + dc("publisher", "<!-- c -->Press<?pi x?>")
            + '<dc:title xmlns:dc="http://example.com/other">Wrong namespace</dc:title>')
    yield "epub/metadata-fields.epub", small_epub(metadata_opf(meta).encode())
    many = "".join(dc("creator", "same") for _ in range(70)) + dc("creator", "Seventy-first")
    yield "epub/metadata-64.epub", small_epub(metadata_opf(many).encode())
    xml11 = dc("title", "Eleven&#x1;") + dc("title", "Next\u0085line") + dc("creator", "Ctl&#x1F;x") + dc(
        "creator", "Line sep")
    yield "epub/opf-xml11.epub", small_epub(metadata_opf(xml11, version="1.1").encode())


def encoding_epubs():
    title = "Café € ¿"
    base = metadata_opf("<dc:title>" + title + "</dc:title>")
    yield "epub/opf-utf8-bom.epub", small_epub(b"\xef\xbb\xbf" + base.encode())
    yield "epub/opf-utf16be.epub", small_epub(base.replace("UTF-8", "UTF-16").encode("utf-16-be"))
    yield "epub/opf-utf16le-bom.epub", small_epub(b"\xff\xfe" + base.replace("UTF-8", "utf-16le").encode("utf-16-le"))
    decl, rest = base.replace("UTF-8", "UTF-16LE").split("?>", 1)
    yield "epub/opf-utf16-after-ascii.epub", small_epub((decl + "?>").encode() + rest.encode("utf-16-le"))
    yield "epub/opf-cp1252.epub", small_epub(base.replace("UTF-8", "windows-1252").replace(
        title, "Quote “this” €").encode("cp1252").replace(b"\x80", b"\x80\x81"))
    yield "epub/opf-latin1-alias.epub", small_epub(base.replace("UTF-8", "l1").encode("latin-1", "replace"))
    yield "epub/opf-ucs4.epub", small_epub(base.replace("UTF-8", "ISO-10646-UCS-4").encode("utf-32-be"))
    yield "epub/opf-unknown-charset.epub", small_epub(base.replace("UTF-8", "x-no-such").encode())
    yield "epub/opf-bad-charset-name.epub", small_epub(base.replace("UTF-8", "9bad").encode())
    yield "epub/opf-overlong.epub", small_epub(base.encode().replace(b"\xc3\xa9", b"\xc1\x81"))
    yield "epub/opf-declaration-order.epub", small_epub(base.replace(
        'version="1.0" encoding="UTF-8"', 'encoding="UTF-8" version="1.0"').encode())
    yield "epub/opf-version-12.epub", small_epub(base.replace('version="1.0"', 'version="1.2"', 1).encode())
    yield "epub/opf-no-declaration.epub", small_epub(base.split("?>", 1)[1].encode())
    yield "epub/opf-xml-pi.epub", small_epub(base.replace("<manifest>", "<?XML x?><manifest>").encode())
    for name, codec, text in [("ISO-8859-2", "iso8859_2", "Zażółć"), ("windows-1251", "cp1251", "Привет"),
                              ("KOI8-R", "koi8_r", "Привет"), ("IBM866", "cp866", "Привет"),
                              ("ISO-8859-7", "iso8859_7", "Καλή"), ("windows-1258", "cp1258", "Vi\u00ea\u0323t")]:
        # Every byte from 0x80 up, as two creators: the C1 half is dropped where it decodes to controls.
        single = metadata_opf(f"<dc:title>{text}</dc:title><dc:creator>HIGH</dc:creator><dc:creator>LOW</dc:creator>")
        data = single.replace("UTF-8", name).encode(codec)
        data = data.replace(b"HIGH", bytes(range(0xA0, 0x100))).replace(b"LOW", bytes(range(0x80, 0xA0)))
        yield f"epub/opf-{name.lower()}.epub", small_epub(data)
    ebcdic = metadata_opf("<dc:title>Caf\u00e9 \u00a2</dc:title>").replace("UTF-8", "IBM037")
    yield "epub/opf-ebcdic.epub", small_epub(ebcdic.encode("cp037"))
    decl, rest = ebcdic.split("?>", 1)
    yield "epub/opf-ebcdic-after-ascii.epub", small_epub((decl + "?>").encode() + rest.encode("cp037"))
    yield "epub/opf-xml-name.epub", small_epub(metadata_opf("<dc:title>Name</dc:title><x\u2070/>").encode())
    yield "epub/opf-xml-name-ok.epub", small_epub(metadata_opf("<dc:title>Name</dc:title><x\u00b7\u0e46/>").encode())
    utf16_container = container().decode().replace('<?xml version="1.0"?>', '<?xml version="1.0" encoding="UTF-16"?>')
    yield "epub/container-utf16.epub", small_epub(container_bytes=b"\xfe\xff" + utf16_container.encode("utf-16-be"))
    # Multi-byte charsets (slice 3): Java's decoders, bad bytes replaced as Java replaces them.
    for name, codec, text in [("Shift_JIS", "shift_jis", "東京ｶﾅ"), ("EUC-JP", "euc_jp", "東京"),
                              ("ISO-2022-JP", "iso2022_jp", "東京"), ("GB18030", "gb18030", "北京€"),
                              ("GBK", "gbk", "北京"), ("Big5", "big5", "臺北"), ("EUC-KR", "euc_kr", "서울"),
                              ("ISO-2022-KR", "iso2022_kr", "서울"), ("SJIS", "shift_jis", "東京"),
                              ("Cp1252", "cp1252", "Café"), ("UTF8", "utf-8", "Café")]:
        multi = metadata_opf(f"<dc:title>{text}</dc:title><dc:creator>BAD</dc:creator>").replace("UTF-8", name)
        bad = {"GB18030": b"\x81\x20\xff\xa1\x41\x81\x30\x81\x20", "ISO-2022-JP": b"\x1b$B\x30\x21\x7f\x7f\x1b(J\\~\x80",
               "ISO-2022-KR": b"\x0e\x30\x21\x0f\x1b$)C\xe9\x1bN\x41\x41"}.get(name, b"\x81\x20\xff\xa1")
        yield f"epub/opf-charset-{name.lower()}.epub", small_epub(multi.encode(codec).replace(b"BAD", bad))
    sjis_container = container().decode().replace('<?xml version="1.0"?>', '<?xml version="1.0" encoding="Shift_JIS"?>')
    yield "epub/container-shift-jis.epub", small_epub(container_bytes=sjis_container.encode())
    yield "epub/residual-opf-big5-hkscs.epub", small_epub(metadata_opf("<dc:title>Plain</dc:title>").replace(
        "UTF-8", "Big5-HKSCS").encode())


def package_epubs():
    chapter = ("c", "c.xhtml", xhtml("<p>Text.</p>"))
    yield "epub/spine-empty.epub", small_epub(opf([("c", "c.xhtml", "application/xhtml+xml")], []).encode())
    yield "epub/spine-missing-idref.epub", small_epub(opf([("c", "c.xhtml", "application/xhtml+xml")],
                                                          ["c", "gone"]).encode())
    yield "epub/spine-image.epub", small_epub(opf([("c", "c.xhtml", "image/png")], ["c"]).encode())
    yield "epub/spine-text-html.epub", small_epub(opf([("c", "c.xhtml", "text/html")], ["c"]).encode())
    yield "epub/spine-duplicate-href.epub", small_epub(opf(
        [("c", "c.xhtml", "application/xhtml+xml"), ("d", "./c.xhtml", "application/xhtml+xml")],
        ["c", "c"]).encode())
    yield "epub/spine-last-id-wins.epub", small_epub(opf(
        [("c", "missing.xhtml", "application/xhtml+xml"), ("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode())
    yield "epub/spine-2049.epub", small_epub(opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"] * 2049).encode())
    yield "epub/href-dot-segment.epub", small_epub(opf([("c", "./c.xhtml", "application/xhtml+xml")], ["c"]).encode())
    yield "epub/href-inner-dotdot.epub", small_epub(opf([("c", "x/../c.xhtml", "application/xhtml+xml")],
                                                         ["c"]).encode())
    yield "epub/href-fragment.epub", small_epub(href="c.xhtml#start")
    yield "epub/href-unicode.epub", small_epub(href="Ünïcødé ✓ [x].xhtml")
    yield "epub/href-percent-slash.epub", small_epub(opf([("c", "sub%2Fc.xhtml", "application/xhtml+xml")],
                                                          ["c"]).encode(), href="sub/c.xhtml")
    yield "epub/href-backslash.epub", small_epub(href="sub\\c.xhtml")
    yield "epub/href-colon.epub", small_epub(href="c:x.xhtml")
    yield "epub/rootfile-root.epub", epub([("META-INF/container.xml", container("content.opf")),
                                            ("content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")],
                                                                ["c"]).encode()),
                                            ("c.xhtml", xhtml("<p>At the root.</p>"))])
    yield "epub/rootfile-unsafe.epub", small_epub(container_bytes=container("../content.opf"))
    yield "epub/rootfile-missing.epub", small_epub(container_bytes=container().replace(b"rootfile ", b"rootfil "))
    yield "epub/rootfile-no-namespace.epub", small_epub(container_bytes=container().replace(
        b' xmlns="urn:oasis:names:tc:opendocument:xmlns:container"', b""))
    yield "epub/opf-prefixed.epub", small_epub(opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).replace(
        "<package xmlns=", "<opf:package xmlns:opf=").replace("</package>", "</opf:package>").replace(
        "<manifest>", "<opf:manifest>").replace("</manifest>", "</opf:manifest>").replace(
        "<item ", "<opf:item ").replace("<spine>", "<opf:spine>").replace("</spine>", "</opf:spine>").replace(
        "<itemref ", "<opf:itemref ").encode())
    yield "epub/mimetype-newline.epub", small_epub(mimetype=b"application/epub+zip\n")
    yield "epub/missing-chapter.epub", epub([("META-INF/container.xml", container()),
                                             ("OEBPS/content.opf", opf([chapter[:2] + ("application/xhtml+xml",)],
                                                                       ["c"]).encode())])
    yield "epub/nav-and-ncx.epub", book(
        [("nav", "nav.xhtml", xhtml("<nav epub:type='toc'><ol><li><a href='c.xhtml'>Chapter</a></li></ol></nav>")),
         chapter], extra_items=[("ncx", "toc.ncx", "application/x-dtbncx+xml")],
        files=[("OEBPS/toc.ncx", b"<ncx><navMap><navPoint><navLabel><text>Chapter</text></navLabel></navPoint>"
                                 b"</navMap></ncx>")])
    many = [entry("mimetype", b"application/epub+zip", method=0)] + [entry(f"x/{n}", b"", method=0)
                                                                      for n in range(4096)]
    yield "epub/entries-4097.epub", zip_bytes(many)
    yield "epub/entry-directory.epub", small_epub(extra=[("OEBPS/dir/", b"")], href="dir/")
    big = b"<html><body><p>" + b"a" * (1024 * 1024) + b"</p></body></html>"
    files = [("META-INF/container.xml", container()), ("OEBPS/content.opf", opf(
        [("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode())]
    entries = [entry("mimetype", b"application/epub+zip", method=0)]
    entries += [entry(name, data) for name, data in files]
    yield "epub/chapter-over-limit.epub", zip_bytes(entries + [entry("OEBPS/c.xhtml", big, raw=deflate_runs(big))])
    near = b"<p>" + b"b" * (1024 * 1024 - 8) + b"</p>"
    nine = [(f"c{n}", f"c{n}.xhtml", "application/xhtml+xml") for n in range(9)]
    entries[2] = entry("OEBPS/content.opf", opf(nine, [i for i, _, _ in nine]).encode())
    yield "epub/book-over-limit.epub", zip_bytes(entries + [entry(f"OEBPS/c{n}.xhtml", near, raw=deflate_runs(near))
                                                            for n in range(9)])
    yield "epub/encrypted-after-bad-mimetype.epub", small_epub(
        mimetype=b"application/zip", extra=[("META-INF/encryption.xml", b"<encryption/>")])
    yield "epub/pre-paginated-property-only.epub", small_epub(opf(
        [("c", "c.xhtml", "application/xhtml+xml")], ["c"],
        meta='<meta name="rendition:layout" content="pre-paginated"/>').encode())


def residual_epubs():
    """Inputs the Rust port reads differently, on purpose: docs/v2.0/platform/rust-server.md lists each, and the
    Rust vector test expects exactly these differences."""
    deep = "<div>" * 600 + "<p>a<b>b</b></p>" + "</div>" * 600
    mixed = "<p>alt</p><img\nsrc='images/a b.png' alt='one\r\ntwo'/>"
    yield "epub/residual-depth.epub", book([("c", "c.xhtml", xhtml(deep))])
    yield "epub/residual-mixed-breaks.epub", book([("c", "c.xhtml", xhtml(mixed))],
                                                  extra_items=[("img", "images/a b.png", "image/png")],
                                                  files=[("OEBPS/images/a b.png", png(1, 1, (5, 5, 5)))])


def epub_rules():
    yield from residual_epubs()
    yield "epub/html-rules.epub", html_rules_epub()
    yield "epub/notes.epub", notes_epub()
    yield from metadata_epubs()
    yield from encoding_epubs()
    yield from package_epubs()


# --- EPUB: seeded tag soup, read by both servers ---------------------------------------------------------------

FUZZ_TAGS = ["p", "div", "span", "b", "i", "em", "strong", "cite", "a", "sup", "sub", "h1", "h2", "h3", "h6",
             "blockquote", "section", "article", "li", "ul", "ol", "table", "tr", "td", "th", "tbody", "pre",
             "ruby", "rt", "rp", "svg", "math", "noscript", "template", "select", "option", "textarea", "title",
             "font", "center", "nobr", "button", "form", "label", "small", "q", "code", "dl", "dt", "dd", "caption",
             "aside", "nav", "figure", "figcaption", "header", "footer", "address", "hr", "br", "img", "image",
             "wbr", "frameset", "iframe", "object", "style", "script", "xmp", "listing", "head", "body", "html",
             "colgroup", "col", "frame", "input", "keygen", "marquee", "menu", "details", "summary", "dialog"]
FUZZ_WORDS = ["tide", "lantern", "orchard", "glass", "river", "ink", "harbour", "salt", "pine", "moth", "Ω",
              "café", "naïve", "東京", "\U0001F600", "á", "שלום", "x", "1", "—"]
FUZZ_SPACE = [" ", " ", " ", "\n", "\t", "\r\n", "\r", "\u00a0", "\u3000", "\u2003", "\u0085", "\u200b", "\u00ad",
              "\ufeff", "\u2028", "\f", "  "]
FUZZ_ENTITIES = ["&amp;", "&lt;", "&gt;", "&nbsp;", "&copy", "&notit;", "&eacute;", "&#x2014;", "&#8212;",
                 "&#x80;", "&#150;", "&#xD83D;&#xDE00;", "&#xD800;", "&#xDFFF;", "&#0;", "&#x110000;", "&bogus;",
                 "&amp", "&", "&#x1F600;", "&ensp;", "&shy;", "&zwnj;", "&#9;", "&#13;", "&#x85;"]


FUZZ_MARKS = ["<!-- c -->", "<![CDATA[cd]]>", "</p>", "</div>", "</b>", "</table>", "<br/>", "</br>", "<p/>", "</td>",
              "<td>", "</li>", "<li>", "</h2>", "</a>", "</sup>", "</body>", "</html>", " </body>\r\n", "</body> x",
              "<noscript><!-- </noscript> --></noscript>", "<noscript>", "</noscript>", "<pre>\r\n", "<textarea>\n",
              "&#10;", "&#13;", "<table>", "<svg>", "<math>", "<template>", "</template>", "<!DOCTYPE html>", "<html>",
              "<body>", "<head>", "</head>", "<frameset>", "<select>", "</select>", "<p>", "<div>", "<blockquote>"]


def fuzz_attributes(rng, tag, chapter_names):
    attrs = []
    roll = rng.random()
    if tag == "a" or roll < 0.1:
        target = rng.choice(chapter_names + ["", "missing.xhtml", "../x.xhtml"])
        frag = rng.choice(["#n1", "#n2", "#n3", "#", "", "#n%31", "#%zz", "#a+b"])
        attrs.append(f"href='{target}{frag}'")
    if roll < 0.15:
        attrs.append(rng.choice(["epub:type='noteref'", "role='doc-noteref'", "epub:type='epigraph'",
                                 "class='Epigraph'", "hidden", "HIDDEN='x'", "epub:type='footnote'"]))
    if rng.random() < 0.2:
        attrs.append(f"id='n{rng.randint(1, 4)}'")
    if tag in ("img", "image") or roll > 0.97:
        src = rng.choice(["../images/p.png", "../images/p%2Epng", "", "http://x/y.png", "../../out.png",
                          "../images/missing.png"])
        attrs.append(rng.choice([f"src='{src}'", f"xlink:href='{src}'", f"href='{src}'"]))
        alt = rng.choice(['', ' ', 'a picture', 'tab\there', 'line\r\nbreak', 'cr\ronly', 'x' * 310])
        attrs.append(f"alt='{alt}'")
    return "".join(" " + a for a in attrs)


def fuzz_fragment(rng, depth, chapter_names):
    out = []
    for _ in range(rng.randint(6, 16) if depth == 0 else rng.randint(1, max(1, 5 - depth))):
        roll = rng.random()
        if roll < 0.35 or depth > 7:
            out.append(rng.choice(FUZZ_WORDS) + rng.choice(FUZZ_SPACE))
        elif roll < 0.45:
            out.append(rng.choice(FUZZ_ENTITIES))
        elif roll < 0.5:
            out.append(rng.choice(FUZZ_MARKS))
        else:
            tag = rng.choice(FUZZ_TAGS)
            attrs = fuzz_attributes(rng, tag, chapter_names)
            if tag in ("br", "img", "image", "wbr", "hr", "input", "col", "frame", "keygen"):
                out.append(f"<{tag}{attrs}/>" if rng.random() < 0.5 else f"<{tag}{attrs}>")
                continue
            inner = fuzz_fragment(rng, depth + 1, chapter_names)
            close = f"</{tag}>" if rng.random() < 0.85 else ""
            out.append(f"<{tag.upper() if rng.random() < 0.05 else tag}{attrs}>{inner}{close}")
    return "".join(out)


def fuzz_epub(seed, chapters=24):
    import random
    rng = random.Random(seed)
    names = [f"f{n:02d}.xhtml" for n in range(chapters)]
    built = []
    for n, name in enumerate(names):
        body = fuzz_fragment(rng, 0, names)
        if rng.random() < 0.03:
            body += "<plaintext>" + fuzz_fragment(rng, 5, names)
        whole = rng.random() < 0.1
        data = raw_html(body) if whole else xhtml(body)
        if rng.random() < 0.3:
            data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        built.append((f"f{n}", name, data))
    return book(built, extra_items=[("p", "images/p.png", "image/png")],
                files=[("OEBPS/images/p.png", png(1, 2, (9, 9, 9)))])


FUZZ_META = ["Tide", " lantern ", "\u00a0Glass\u3000", "a&amp;b", "<![CDATA[c & d]]>", "x<b>y</b>z", "&#x85;nel",
             "\t\n", "", "Ω\u2028line", "\u200bzw", "same", "same", "&#xA0;", "&#x2029;", "y" * 255, "y" * 256,
             "\ufeffbom", "<!-- c -->kept", "\U0001F600" * 128, "\U0001F600" * 129]


def fuzz_metadata_epub(seed):
    import random
    rng = random.Random(1000 + seed)
    fields = []
    for name in ("title", "creator", "language", "publisher", "creator", "title"):
        for _ in range(rng.randint(0, 20)):
            value = "".join(rng.choice(FUZZ_META) for _ in range(rng.randint(1, 3)))
            fields.append(f"<dc:{name}>{value}</dc:{name}>")
    rng.shuffle(fields)
    return small_epub(metadata_opf("".join(fields)).encode())


def epub_fuzz():
    for seed in range(16):
        yield f"epub/fuzz-{seed}.epub", fuzz_epub(seed)
    for seed in range(8):
        yield f"epub/fuzz-metadata-{seed}.epub", fuzz_metadata_epub(seed)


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


FB2_NS = 'xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink"'


def fb2_book(body, description="<description><title-info><book-title>Book</book-title></title-info></description>",
             binaries="", root="FictionBook", ns=FB2_NS):
    return f"<{root} {ns}>{description}{body}{binaries}</{root}>"


def binary(id_, kind, data):
    import base64
    return f'<binary id="{id_}" content-type="{kind}">{base64.encodebytes(data).decode()}</binary>'


def fb2_structure():
    """Every element Fb2.epub maps, the metadata rules and the binaries it keeps or skips."""
    description = (
        "<description><title-info><genre>prose</genre>"
        "<author><first-name> Ada </first-name><middle-name>B.</middle-name><last-name>Field</last-name></author>"
        "<author><nickname>  quill\n </nickname></author><author><first-name></first-name></author>"
        "<author><last-name>Only</last-name><nickname>unused</nickname></author>"
        "<book-title>  The\t<emphasis>Whole</emphasis>  Book </book-title><lang>english</lang>"
        '<coverpage><p><image l:href="#cover.jpg"/></p></coverpage></title-info>'
        "<publish-info><publisher> Small &amp; Co </publisher></publish-info></description>")
    deep = "".join(f'<section><title><p>Level {n}</p></title>' for n in range(3, 10)) + "<p>Deep.</p>" + "</section>" * 7
    body = (
        '<body><title><p>Main</p><p/><p>  </p><p>Title</p></title>'
        "<epigraph><p>Said once.</p><text-author>Someone</text-author></epigraph>"
        '<image l:href="#pic" alt="a &quot;quoted&quot; &amp; odd alt"/>'
        "<section><section id=\"first\"><title><p>One</p></title><subtitle>Sub &lt;title&gt;</subtitle>"
        "<p>Plain <strong>strong</strong> <emphasis>em</emphasis> <strikethrough>gone</strikethrough> "
        "H<sub>2</sub>O x<sup>2</sup> <code>code()</code> <style name=\"x\">styled <emphasis>inner</emphasis></style> "
        '<a l:href="#n1" type="note">[1]</a> <a l:href="#n2">[2]</a> <a l:href="#missing">nowhere</a> '
        '<a l:href="http://example.com/a?b=1&amp;c=2">web</a> <a l:href="https://example.com">secure</a> '
        '<a l:href="mailto:a@example.com">mail</a> <a>bare</a> inline <image l:href="#pic"/> picture.</p>'
        "<empty-line/><poem><title><p>Poem</p></title><epigraph><p>Before verse.</p></epigraph>"
        "<stanza><title><p>Stanza</p></title><v>Line one,</v><v>line <emphasis>two</emphasis>.</v>"
        "<subtitle>Inside</subtitle></stanza><text-author>Poet</text-author><date>1900</date></poem>"
        "<cite><p>Quoted.</p><text-author>Source</text-author></cite>"
        "<table><tr><th>Head</th><td align=\"right\">Cell</td><td/></tr><tr></tr><tr><td>Only</td></tr></table>"
        "<annotation><p>Annotated.</p></annotation><unknown><p>Dropped.</p></unknown>"
        f"{deep}</section>"
        '<section id="second &amp; &quot;q&quot;"><p>Second chapter.</p></section>'
        "<section><title><p>   </p></title><p>Untitled third.</p></section></section></body>"
        '<body name="notes"><title><p>Notes</p></title><section id="n1"><title><p>1</p></title><p>First note.</p>'
        "<section><p>Nested in a note.</p></section></section><section><p>No id.</p></section></body>"
        '<body name="comments"><section id="n2"><p>A comment.</p><section id="deeper"><p>x</p></section>'
        "</section></body>")
    binaries = (
        binary("cover.jpg", "IMAGE/JPEG", b"\xff\xd8\xff\xe0 cover")
        + binary("pic", "image/png", png(3, 2, (40, 80, 120)))
        + binary("pic", "image/gif", gif((4, 4), (1, 1)))
        + binary("odd id with spaces/and+symbols_and-a-very-long-tail-beyond-forty-chars", "image/jpg", b"\xff\xd8x")
        + binary("   ", "image/png", png(1, 1, (0, 0, 0)))
        + binary("svg", "image/svg+xml", b"<svg/>")
        + '<binary id="bad" content-type="image/png">a=b=</binary>'
        + '<binary id="nokind">AAAA</binary>')
    return fb2_book(body, description, binaries)


def fb2_variants():
    yield "ebooks/structure.fb2", fb2("UTF-8", fb2_structure().encode())
    yield "ebooks/no-sections.fb2", fb2("UTF-8", fb2_book(
        "<body><title><p>Only</p></title><p>One.</p><poem><stanza><v>Two.</v></stanza></poem></body>").encode())
    yield "ebooks/one-section.fb2", fb2("UTF-8", fb2_book(
        "<body><epigraph><p>Lead.</p></epigraph><section><title><p>Top</p></title>"
        "<section><p>Only child.</p></section></section></body>").encode())
    yield "ebooks/named-bodies.fb2", fb2("UTF-8", fb2_book(
        '<body name="first"><section><p>Named main.</p></section></body>'
        '<body name="notes"><section id="x"><p>Note.</p></section></body>').encode())
    yield "ebooks/xlink-duplicate.fb2", fb2("UTF-8", fb2_book(
        '<body><section><p><a xmlns:x="http://www.w3.org/1999/xlink" x:href="#n" l:href="http://a.example/">two'
        '</a></p></section></body>').encode())
    # The first attribute named href, in the DOM's order (by qualified name), whatever its namespace.
    yield "ebooks/xlink-prefixes.fb2", fb2("UTF-8", fb2_book(
        '<body><section><p><a xmlns:b="urn:other" b:href="http://a.example/" l:href="#n">b first</a> '
        '<a l:href="#n" z:href="https://z.example/" xmlns:z="urn:z">l first</a> <a href="#n">plain</a> '
        '<a href="#n" xmlns="urn:default">default</a> <image xmlns:b="urn:other" b:href="#p" l:href="#none"/> '
        '<image l:href="#p" xmlns:m="urn:m" m:href="#none"/></p></section></body>'
        '<body name="notes"><section id="n"><p>N.</p></section></body>',
        binaries=binary("p", "image/png", png(1, 1, (9, 9, 9)))).encode())
    yield "ebooks/xml11-controls.fb2", ('<?xml version="1.1" encoding="UTF-8"?>' + fb2_book(
        "<body><section><title><p>T&#x1;itle</p></title><p>Bell&#x7; tab&#9; cr&#13; nel&#x85; ls&#x2028;</p>"
        "</section></body>")).encode()
    yield "ebooks/no-body.fb2", fb2("UTF-8", fb2_book("").encode())
    yield "ebooks/wrong-root.fb2", fb2("UTF-8", fb2_book("<body><p>x</p></body>", root="FictionBookX").encode())
    yield "ebooks/other-namespace.fb2", fb2("UTF-8", fb2_book("<body><p>Any namespace.</p></body>",
                                                             ns='xmlns="urn:not-fb2"').encode())
    yield "ebooks/malformed.fb2", fb2("UTF-8", fb2_book("<body><p>open</body>").encode())
    yield "ebooks/doctype.fb2", (b'<?xml version="1.0"?><!DOCTYPE FictionBook []>'
                                 + fb2_book("<body><p>x</p></body>").encode())
    yield "ebooks/bom-and-space.fb2", b"\xef\xbb\xbf\n\n\t " + fb2("UTF-8", fb2_book("<body><p>BOM.</p></body>").encode())
    yield "ebooks/bom.fb2", b"\xef\xbb\xbf" + fb2("UTF-8", fb2_book("<body><p>BOM.</p></body>").encode())
    yield "ebooks/space-before-root.fb2", b"\n\n\t " + fb2_book("<body><p>No declaration.</p></body>").encode()
    late = "<!--" + "x" * 4100 + "-->"
    yield "ebooks/late-root.fb2", fb2("UTF-8", (late + fb2_book("<body><p>Late.</p></body>")).encode())
    yield "ebooks/text-first.fb2", b"x" + fb2("UTF-8", fb2_book("<body><p>x</p></body>").encode())


FB2_SAMPLES = {
    "Shift_JIS": ("shift_jis", "日本語の本、第一章。ｶﾀｶﾅ"),
    "EUC-JP": ("euc_jp", "日本語の本、第一章。"),
    "ISO-2022-JP": ("iso2022_jp", "日本語の本、第一章。"),
    "GB18030": ("gb18030", "中文书，第一章。€\U00020000"),
    "GBK": ("gbk", "中文书，第一章。"),
    "GB2312": ("gb2312", "中文书，第一章。"),
    "Big5": ("big5", "中文書，第一章。"),
    "EUC-KR": ("euc_kr", "한국어 책, 제1장."),
    "ISO-2022-KR": ("iso2022_kr", "한국어 책, 제1장."),
    "KOI8-R": ("koi8_r", "Русская книга"),
    "Cp1251": ("cp1251", "Русская книга"),
    "x-MacRoman": ("mac_roman", "Café façade"),
    "windows-31j": ("cp932", "日本語の本①"),
}


def fb2_encodings():
    for name, (codec, text) in FB2_SAMPLES.items():
        doc = fb2_book(f"<body><section><title><p>{text}</p></title><p>{text}</p></section></body>",
                       f"<description><title-info><book-title>{text}</book-title></title-info></description>")
        yield f"ebooks/encoding-{name.lower()}.fb2", fb2(name, doc.encode(codec))
    # Bytes the charset can't read, replaced as Java replaces them.
    bad = fb2_book("<body><p>A\x01B\x02C</p></body>").encode().replace(b"\x01", b"\x81\x20").replace(b"\x02", b"\xa0\xff")
    yield "ebooks/encoding-shift_jis-malformed.fb2", fb2("Shift_JIS", bad)
    yield "ebooks/encoding-gb18030-malformed.fb2", fb2("GB18030", bad.replace(b"\x81\x20", b"\x81\x30\x81"))
    yield "ebooks/encoding-utf-16le.fb2", b"\xff\xfe" + ('<?xml version="1.0" encoding="UTF-16"?>' + fb2_book(
        "<body><p>Καλή</p></body>")).encode("utf-16-le")
    yield "ebooks/encoding-ascii-high-byte.fb2", fb2("US-ASCII", fb2_book("<body><p>Naïve</p></body>").encode("latin-1"))
    yield "ebooks/encoding-unknown.fb2", fb2("x-no-such-charset", fb2_book("<body><p>x</p></body>").encode())
    yield "ebooks/encoding-utf8-java-name.fb2", fb2("UTF8", fb2_book("<body><p>bad \x01</p></body>").encode().replace(
        b"\x01", b"\xc3"))


def fb2_zips():
    doc = fb2("UTF-8", fb2_book("<body><p>Zipped.</p></body>").encode())
    yield "ebooks/upper.fb2.zip", zip_bytes([entry("Book.FB2", doc)])
    yield "ebooks/stored.fb2.zip", zip_bytes([entry("book.fb2", doc, method=0)])
    yield "ebooks/two-entries.fb2.zip", zip_bytes([entry("book.fb2", doc), entry("readme.txt", b"hi")])
    yield "ebooks/malformed-inside.fb2.zip", zip_bytes([entry("book.fb2", b"<FictionBook><body>")])


def kindle_header(record0, flags=b"\0\0", length=200):
    head = bytearray(length)
    head[60:68] = b"BOOKMOBI"
    head[78:82] = struct.pack(">i", record0)
    if 0 <= record0 and record0 + 14 <= length:
        head[record0 + 12:record0 + 14] = flags
    return bytes(head)


def kepub_variants():
    span = '<p><span class="koboSpan" id="kobo.1.1">Kobo</span> text.</p>'
    plain = xhtml("<p>Plain.</p>")
    ninth = [(f"OEBPS/c{n}.xhtml", plain) for n in range(1, 9)] + [("OEBPS/c9.xhtml", xhtml(span))]
    items = [(f"c{n}", f"c{n}.xhtml", "application/xhtml+xml") for n in range(1, 10)]
    package = opf(items, [i for i, _, _ in items]).encode()
    yield "ebooks/late-kobo.kepub.epub", epub([("META-INF/container.xml", container()),
                                                ("OEBPS/content.opf", package)] + ninth)
    yield "ebooks/html-ext.kepub.epub", small_epub(chapter=xhtml(span), href="c.HTML")
    yield "ebooks/htm.kepub.epub", small_epub(opf([("c", "c.htm", "application/xhtml+xml"),
                                                   ("d", "d.xhtml", "application/xhtml+xml")], ["c", "d"]).encode(),
                                              chapter=xhtml(span), href="c.htm",
                                              extra=[("OEBPS/d.xhtml", xhtml(span))])
    yield "ebooks/mimetype-later.kepub.epub", small_epub(chapter=xhtml(span), first="container")
    yield "ebooks/directories.kepub.epub", zip_bytes(
        [entry("mimetype", b"application/epub+zip", method=0), entry("META-INF/", b"", method=0),
         entry("META-INF/container.xml", container()), entry("OEBPS/", b"", method=0),
         entry("OEBPS/content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode()),
         entry("OEBPS/c.xhtml", xhtml(span))])
    yield "ebooks/duplicate.kepub.epub", zip_bytes(
        [entry("mimetype", b"application/epub+zip", method=0), entry("META-INF/container.xml", container()),
         entry("OEBPS/content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode()),
         entry("OEBPS/c.xhtml", xhtml(span)), entry("OEBPS/c.xhtml", xhtml(span))])
    yield "ebooks/bad-method.kepub.epub", zip_bytes(
        [entry("mimetype", b"application/epub+zip", method=0), entry("META-INF/container.xml", container()),
         entry("OEBPS/content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode()),
         entry("OEBPS/c.xhtml", xhtml(span)), entry("OEBPS/odd.bin", b"data", method=12, raw=b"data")])
    tricky = ('<div id="book-columns"><div id=\'book-inner\'><div class="x"><span class="a koboSpan b">one</span>'
              '<span class="koboSpan_x">kept</span><span class="koboSpans">kept</span><span class=koboSpan>bare'
              '</span><span class="xkoboSpan">kept</span><span/><span class="koboSpan"/><!-- <span class="koboSpan"> -->'
              '<![CDATA[ </span> ]]><span class="koboSpan">é</span></div></div></div></span></div>')
    yield "ebooks/tricky.kepub.epub", small_epub(chapter=xhtml(tricky) + b"\xc3\x28")
    many = [entry("mimetype", b"application/epub+zip", method=0), entry("META-INF/container.xml", container()),
            entry("OEBPS/content.opf", opf([("c", "c.xhtml", "application/xhtml+xml")], ["c"]).encode()),
            entry("OEBPS/c.xhtml", xhtml(span))] + [entry(f"x/{n}", b"", method=0) for n in range(4093)]
    yield "ebooks/too-many.kepub.epub", zip_bytes(many)


def fb2s():
    import base64
    raw = base64.b64encode(png(2, 2, (10, 200, 90))).decode()
    untidy = "\n ".join(raw[i:i + 19] for i in range(0, len(raw), 19)).rstrip("=") + "*!"
    yield "ebooks/untidy.fb2", fb2("utf-8", FB2_BODY.format(png=untidy).encode("utf-8"))
    latin = FB2_BODY.format(png=raw).replace("Odd", "Café")
    yield "ebooks/latin1.fb2", fb2("ISO-8859-1", latin.encode("latin-1", errors="strict"))
    yield "ebooks/nested.kepub.epub", kepub()
    yield from fb2_variants()
    yield from fb2_encodings()
    yield from fb2_zips()
    yield from kepub_variants()
    yield "ebooks/kindle-short-record.azw3", kindle_header(4000)
    yield "ebooks/kindle-drm.azw3", kindle_header(100, b"\0\2")
    yield "ebooks/kindle-negative.azw3", kindle_header(-5)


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


def png_header(width, height, depth=8, colour_type=2, interlace=0, length=13, compression=0):
    """A PNG's signature and IHDR (with any field wrong), then the rest of a one-pixel-row picture."""
    def chunk(kind, data, size=None):
        size = len(data) if size is None else size
        return struct.pack(">I", size) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", width, height, depth, colour_type, compression, 0, interlace)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr, length) + chunk(b"IEND", b"")


def gif_blocks(screen, image, before=b"", table=False, version=b"89a", trailer_first=False):
    """A GIF with extension blocks [before] its first image, a global colour table, or its trailer before it."""
    flags = 0x80 if table else 0
    head = b"GIF" + version + struct.pack("<HHBBB", *screen, flags, 0, 0) + (bytes(range(6)) if table else b"")
    lzw = bytes([2, 2, 0x44, 0x01, 0])
    picture = b"\x2c" + struct.pack("<HHHHB", 1, 2, *image, 0) + lzw
    return head + (b"\x3b" + picture if trailer_first else before + picture + b"\x3b")


def segment(marker, body):
    return bytes([0xFF, marker]) + struct.pack(">H", len(body) + 2) + body


def jpeg(width, height, components=1, sof=0xC0, precision=8, junk=b"", adobe=None, tables_first=False,
         cut=None, extra=b""):
    """A small JPEG of flat grey blocks: one Huffman code each for DC 0 and end of block, so it decodes."""
    ids = [1, 2, 3, 4][:components]
    dqt = segment(0xDB, b"\x00" + b"\x01" * 64)
    dht = segment(0xC4, b"\x00" + b"\x01" + b"\x00" * 15 + b"\x00") + segment(0xC4, b"\x10" + b"\x01" + b"\x00" * 15 + b"\x00")
    frame = segment(sof, struct.pack(">BHHB", precision, height, width, components)
                    + b"".join(bytes([i, 0x11, 0]) for i in ids))
    scan = segment(0xDA, bytes([components]) + b"".join(bytes([i, 0x00]) for i in ids) + b"\x00\x3f\x00")
    blocks = ((width + 7) // 8) * ((height + 7) // 8) * components
    bits = "00" * blocks
    bits += "1" * (-len(bits) % 8)
    data = bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))
    app = segment(0xEE, b"Adobe\x00\x64\x00\x00\x00\x00" + bytes([adobe])) if adobe is not None else b""
    tables = b"\xff\xd8" + dqt + dht + b"\xff\xd9" if tables_first else b""
    body = tables + b"\xff\xd8" + extra + app + junk + dqt + dht + frame + scan + data + b"\xff\xd9"
    return body if cut is None else body[:cut]


def bmp_any(width, height, header=40, bits=24, compression=0, palette=0, masks=None, size=None, offset=None):
    """A BMP with any header version, depth, compression or palette; [size] and [offset] can lie."""
    row = (width * bits + 31) // 32 * 4
    pixels = bytes(row * abs(height))
    if header == 12:
        info = struct.pack("<IhhHH", 12, width, height, 1, bits)
    else:
        info = struct.pack("<IiiHHIIiiII", header, width, height, 1, bits, compression, len(pixels), 2835, 2835,
                           palette, 0)
        if header > 40 or masks is not None:
            info += struct.pack("<III", *(masks or (0xF800, 0x07E0, 0x001F)))
        info = info.ljust(header if header > 40 else len(info), b"\0")
    entry_size = 3 if header == 12 else 4
    table = bytes(range(entry_size)) * palette
    start = 14 + len(info) + len(table) if offset is None else offset
    total = start + len(pixels) if size is None else size
    return b"BM" + struct.pack("<IHHI", total, 0, 0, start) + info + table + pixels


def riff(*chunks):
    body = b"".join(kind + struct.pack("<I", len(data)) + data + (b"\0" if len(data) % 2 else b"") for kind, data in chunks)
    return b"RIFF" + struct.pack("<I", 4 + len(body)) + b"WEBP" + body


def vp8(width, height, tail=16):
    """A lossy WebP frame header: a key frame tag, the start code and the size, then [tail] bytes."""
    return b"\x50\x02\x00\x9d\x01\x2a" + struct.pack("<HH", width, height) + bytes(tail)


def vp8l(width, height, tail=8):
    return b"\x2f" + struct.pack("<I", (width - 1) | ((height - 1) << 14)) + bytes(tail)


def vp8x(width, height, flags=0):
    return bytes([flags, 0, 0, 0]) + (width - 1).to_bytes(3, "little") + (height - 1).to_bytes(3, "little")


def anmf(x, y, width, height, frame):
    return ((x // 2).to_bytes(3, "little") + (y // 2).to_bytes(3, "little") + (width - 1).to_bytes(3, "little")
            + (height - 1).to_bytes(3, "little") + (100).to_bytes(3, "little") + b"\0" + frame)


def wbmp(width, height):
    return b"\0\0" + bytes([width, height]) + bytes((width + 7) // 8 * height)


def tiff_be(width, height):
    entries = [(256, 4, 1, width), (257, 4, 1, height), (258, 3, 1, 8 << 16), (259, 3, 1, 1 << 16),
               (262, 3, 1, 1 << 16), (273, 4, 1, 8), (277, 3, 1, 1 << 16), (279, 4, 1, width * height)]
    ifd = struct.pack(">H", len(entries)) + b"".join(struct.pack(">HHII", *e) for e in entries) + b"\0\0\0\0"
    return b"MM\0*" + struct.pack(">I", 8) + ifd


def images():
    """Loose pictures for each ImageIO rule the page sizes depend on, named as a comic would name them."""
    gce = b"\x21\xf9\x04\x00\x0a\x00\x00\x00"
    comment = b"\x21\xfe\x05hello\x00"
    netscape = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
    return [
        ("png-interlaced.png", png_header(31, 17, interlace=1)),
        ("png-bad-depth.png", png_header(31, 17, depth=3)),
        ("png-palette-16.png", png_header(31, 17, depth=16, colour_type=3)),
        ("png-ihdr-14.png", png_header(31, 17, length=14)),
        ("png-zero-width.png", png_header(0, 17)),
        ("png-compression-1.png", png_header(31, 17, compression=1)),
        ("png-cut.png", png_header(31, 17)[:29]),
        ("png-cut-short.png", png_header(31, 17)[:28]),
        ("gif-extensions.gif", gif_blocks((50, 50), (13, 9), before=gce + comment + netscape)),
        ("gif-table.gif", gif_blocks((50, 50), (14, 9), table=True, version=b"87a")),
        ("gif-trailer-first.gif", gif_blocks((50, 50), (15, 9), trailer_first=True)),
        ("gif-zero.gif", gif_blocks((50, 50), (0, 9))),
        ("gif-plain-text.gif", gif_blocks((50, 50), (16, 9), before=b"\x21\x01\x0c" + bytes(12) + b"\x02ab\x00")),
        ("jpeg-grey.jpg", jpeg(19, 23)),
        ("jpeg-colour.jpg", jpeg(21, 25, components=3)),
        ("jpeg-cmyk.jpg", jpeg(22, 26, components=4, adobe=2)),
        ("jpeg-progressive.jpg", jpeg(23, 27, sof=0xC2)),
        ("jpeg-12-bit.jpg", jpeg(24, 28, precision=12)),
        ("jpeg-lossless.jpg", jpeg(25, 29, sof=0xC3)),
        ("jpeg-junk.jpg", jpeg(26, 30, junk=b"junk")),
        ("jpeg-tables-first.jpg", jpeg(27, 31, tables_first=True)),
        ("jpeg-cut-in-scan.jpg", jpeg(28, 32, cut=-3)),
        ("jpeg-icc.jpg", jpeg(29, 33, extra=segment(0xE2, b"ICC_PROFILE\x00\x01\x02" + bytes(20)))),
        ("jpeg-icc-bad.jpg", jpeg(30, 34, extra=segment(0xE2, b"ICC_PROFILE\x00\x03\x02" + bytes(20)))),
        ("jpeg-huge.jpg", jpeg(65501, 8)[:200]),
        ("bmp-os2.bmp", bmp_any(7, 9, header=12)),
        ("bmp-v4.bmp", bmp_any(8, 9, header=108, bits=32)),
        ("bmp-v5.bmp", bmp_any(9, 9, header=124, bits=24)),
        ("bmp-bitfields.bmp", bmp_any(10, 9, bits=16, compression=3, masks=(0xF800, 0x07E0, 0x001F))),
        ("bmp-8-bit.bmp", bmp_any(11, 9, bits=8, palette=256)),
        ("bmp-8-bit-no-palette.bmp", bmp_any(12, 9, bits=8)),
        ("bmp-rle8.bmp", bmp_any(13, 9, bits=8, compression=1, palette=2)),
        ("bmp-bad-compression.bmp", bmp_any(14, 9, compression=9)),
        ("bmp-too-short.bmp", bmp_any(15, 9, size=60)),
        ("bmp-bottom-up.bmp", bmp_any(16, 9)),
        ("bmp-v3-56.bmp", bmp_any(17, 9, header=56, bits=32)),
        ("bmp-bad-bits.bmp", bmp_any(18, 9, bits=7)),
        ("webp-lossy.webp", riff((b"VP8 ", vp8(33, 21)))),
        ("webp-lossy-scaled.webp", riff((b"VP8 ", vp8(34 | 0x4000, 21 | 0x8000)))),
        ("webp-lossy-cut.webp", riff((b"VP8 ", vp8(35, 21, tail=0)))),
        ("webp-lossless.webp", riff((b"VP8L", vp8l(36, 21)))),
        ("webp-extended.webp", riff((b"VP8X", vp8x(37, 21)), (b"VP8 ", vp8(37, 21)))),
        ("webp-animated.webp", riff((b"VP8X", vp8x(60, 60, 0x02)), (b"ANIM", bytes(6)),
                                    (b"ANMF", anmf(4, 6, 38, 21, b"VP8L" + struct.pack("<I", 13) + vp8l(38, 21))))),
        ("webp-icc-missing.webp", riff((b"VP8X", vp8x(39, 21, 0x20)), (b"VP8 ", vp8(39, 21)))),
        ("webp-reserved.webp", riff((b"VP8X", vp8x(40, 21, 0x01)))),
        ("webp-unknown.webp", riff((b"ABCD", bytes(10)))),
        ("wbmp-named.bmp", wbmp(41, 21)),
        ("tiff-big-endian.png", tiff_be(42, 21)),
    ]


def lzma2_stored(data):
    """An LZMA2 stream of uncompressed chunks (which every LZMA2 decoder reads) and its end marker."""
    out = b""
    for i in range(0, len(data), 0x10000):
        piece = data[i:i + 0x10000]
        out += (b"\x01" if i == 0 else b"\x02") + struct.pack(">H", len(piece) - 1) + piece
    return out + b"\x00"


def seven_number(value):
    for extra in range(8):
        if value < (1 << (7 * (extra + 1))):
            return bytes([((0xFF << (8 - extra)) & 0xFF) | (value >> (8 * extra))]) + value.to_bytes(8, "little")[:extra]
    return b"\xff" + value.to_bytes(8, "little")


def bits_vector(flags):
    out = bytearray((len(flags) + 7) // 8)
    for i, flag in enumerate(flags):
        if flag:
            out[i // 8] |= 0x80 >> (i % 8)
    return bytes(out)


def seven_solid(files, coder=b"\x21\x21\x01\x18", encode=lzma2_stored):
    """A solid 7z: one folder holds every file with data; [files] are (name, bytes or None for a directory)."""
    streams = [d for _, d in files if d]
    packed = encode(b"".join(streams))
    n = seven_number
    header = b"\x01\x04\x06" + n(0) + n(1) + b"\x09" + n(len(packed)) + b"\x00"
    header += b"\x07\x0b" + n(1) + b"\x00" + b"\x01" + coder + b"\x0c" + n(sum(map(len, streams))) + b"\x00"
    header += b"\x08\x0d" + n(len(streams)) + b"\x09" + b"".join(n(len(d)) for d in streams[:-1])
    header += b"\x0a\x01" + b"".join(struct.pack("<I", zlib.crc32(d) & 0xFFFFFFFF) for d in streams) + b"\x00\x00"
    empty = [not d for _, d in files]
    names = b"\x00" + b"".join(name.encode("utf-16-le") + b"\x00\x00" for name, _ in files)
    props = b"\x0e" + n(len(bits_vector(empty))) + bits_vector(empty)
    empty_files = [d is not None for _, d in files if not d]
    props += b"\x0f" + n(len(bits_vector(empty_files))) + bits_vector(empty_files)
    header += b"\x05" + n(len(files)) + props + b"\x11" + n(len(names)) + names + b"\x00\x00"
    start = struct.pack("<QQI", len(packed), len(header), zlib.crc32(header) & 0xFFFFFFFF)
    return b"7z\xbc\xaf\x27\x1c\x00\x04" + struct.pack("<I", zlib.crc32(start) & 0xFFFFFFFF) + start + packed + header


def rar4(files, main_flags=0, cut=None):
    """A RAR 4 archive of stored entries: (name, bytes or None for a folder, extra flags, CRC or None)."""
    def block(kind, flags, body, data=b""):
        head = struct.pack("<BHH", kind, flags, 7 + len(body)) + body
        return struct.pack("<H", zlib.crc32(head) & 0xFFFF) + head + data
    out = b"Rar!\x1a\x07\x00" + block(0x73, main_flags, struct.pack("<HI", 0, 0))
    for name, data, flags, crc in files:
        folder = data is None
        data = data or b""
        encoded = name.replace("/", "\\").encode("ascii")
        crc = zlib.crc32(data) & 0xFFFFFFFF if crc is None else crc
        body = struct.pack("<IIBIIBBHI", len(data), len(data), 0, crc, 0x00210000, 20, 0x30, len(encoded),
                           0x10 if folder else 0x20) + encoded
        out += block(0x74, 0x8000 | (0xE0 if folder else 0) | flags, body, data)
    out += block(0x7B, 0x4000, b"")
    return out if cut is None else out[:cut]


def vint(value):
    out = bytearray()
    while True:
        out.append((value & 0x7F) | (0x80 if value > 0x7F else 0))
        value >>= 7
        if not value:
            return bytes(out)


def rar5(files):
    """A RAR 5 archive of stored entries, which junrar refuses for its version."""
    def block(fields, data=b""):
        body = b"".join(vint(f) if isinstance(f, int) else f for f in fields)
        head = vint(len(body)) + body
        return struct.pack("<I", zlib.crc32(head) & 0xFFFFFFFF) + head + data
    out = b"Rar!\x1a\x07\x01\x00" + block([1, 0, 0])
    for name, data in files:
        encoded = name.encode("utf-8")
        out += block([2, 0x02, len(data), 0x04, len(data), 0x20, struct.pack("<I", zlib.crc32(data) & 0xFFFFFFFF),
                      0, 0, len(encoded), encoded], data)
    return out + block([5, 0, 0])


def comic_info(fields, head='<?xml version="1.0"?>'):
    return (head + "<ComicInfo>" + "".join(f"<{k}>{v}</{k}>" for k, v in fields) + "</ComicInfo>").encode()


def one_page(info, page=None):
    return zip_bytes([entry("01.png", page or png(6, 8, (5, 5, 5)), method=0), entry("ComicInfo.xml", info, method=0)])


def odd_comic():
    info = ('<?xml version="1.0"?><ComicInfo><Series>  Odd\n Pages </Series><Number>7</Number>'
            '<Writer>Ada Field, Bo Line</Writer><LanguageISO>en</LanguageISO><Manga>YesAndRightToLeft</Manga>'
            '</ComicInfo>').encode()
    return [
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


def comics():
    yield "comics/odd.cbz", zip_bytes([entry(name, data, method=0) for name, data in odd_comic()])
    loose = images()
    for name, data in loose:
        yield "images/" + name, data
    # Without the JPEGs only libjpeg-turbo reads (FormatVectorsTest's LIBJPEG_DEPENDENT), so the vector is the same on
    # every JDK 17.
    paged = [(name, data) for name, data in loose if name not in ("jpeg-12-bit.jpg", "jpeg-lossless.jpg")]
    yield "comics/images.cbz", zip_bytes([entry(name, data, method=0) for name, data in paged])
    # Of entries with one name, the page is the last picture ImageIO can size, wherever it is in the archive.
    yield "comics/duplicates.cbz", zip_bytes([entry(n, d, method=0) for n, d in [
        ("a.png", b"not a picture"), ("a.png", png(30, 15, (200, 0, 0))), ("b.png", png(10, 20, (0, 200, 0))),
        ("a.png", png(14, 16, (0, 0, 200))), ("c.png", png(18, 22, (9, 9, 9))), ("c.png", b"broken")]])
    names = [("Issue 3/", b""), ("Issue 3/Page 10.png", png(7, 10, (1, 1, 1))), ("Issue 3/page 9.PNG", png(7, 9, (2, 2, 2))),
             ("Issue 3/page 09b.png", png(7, 11, (3, 3, 3))), ("issue 3/page 1.png", png(7, 12, (4, 4, 4))),
             ("Issue 10/a.jpg", jpeg(7, 13)), ("Issue 2/a.JPEG", jpeg(7, 14)), ("cover.Png", png(7, 15, (5, 5, 5))),
             ("Cover.png", png(7, 16, (6, 6, 6))), ("x١٢.png", png(7, 17, (7, 7, 7))), ("x3.png", png(7, 18, (8, 8, 8))),
             ("line\nbreak.png", png(7, 19, (9, 9, 9))), ("thumbs/.png", png(7, 20, (1, 2, 3))),
             ("a.png.txt", b"text"), ("Thumbs.db", b"\0\0"), ("dir/__MACOSX/x.png", png(7, 21, (1, 1, 2))),
             ("ComicInfo.xml", comic_info([("Series", "First"), ("Number", "1")])),
             ("extras/comicinfo.XML", comic_info([("Series", "Second"), ("Title", "The Second Word")]))]
    yield "comics/names.cbz", zip_bytes([entry(n, d, method=0) for n, d in names])
    yield "comics/info-utf16.cbz", one_page(b"\xff\xfe" + comic_info(
        [("Series", "Wide Tide"), ("Number", "２")], '<?xml version="1.0" encoding="UTF-16"?>').decode().encode("utf-16-le"))
    yield "comics/info-doctype.cbz", one_page(b'<?xml version="1.0"?><!DOCTYPE ComicInfo [<!ENTITY e "x">]>'
                                              b'<ComicInfo><Series>Typed</Series></ComicInfo>')
    yield "comics/info-broken.cbz", one_page(b"<ComicInfo><Series>Open</Series><Number>1</ComicInfo>")
    yield "comics/info-writers.cbz", one_page(comic_info([("Writer", ", Second Writer"), ("Title", "Commas")]))
    yield "comics/info-fields.cbz", one_page(comic_info([
        ("Series", "Nested <b>bold</b> &amp; plain"), ("Number", "&#x31;&#x30;"), ("Title", "\t  "),
        ("Manga", " YesAndRightToLeft\n"), ("LanguageISO", "en\x7f"), ("Writer", "W" * 257),
        ("Summary", "<Series>Inner</Series>")]))
    yield "comics/info-series-only.cbz", one_page(comic_info([("Series", "Alone"), ("Manga", "Yes")]))
    yield "comics/info-prefix.cbz", one_page(b"<ComicInfo><x:Series>Prefixed</x:Series><Number>4</Number></ComicInfo>")
    yield "comics/info-latin1.cbz", one_page('<?xml version="1.0" encoding="ISO-8859-1"?><ComicInfo><Series>Café'
                                             '</Series></ComicInfo>'.encode("latin-1"))
    yield "comics/info-bad-utf8.cbz", one_page(b"<ComicInfo><Series>Caf\xe9</Series></ComicInfo>")
    solid = [("Pages/", None), ("Pages/page 10.png", png(9, 10, (1, 0, 0))), ("Pages/page 2.png", png(9, 11, (0, 1, 0))),
             ("empty.png", b""), ("ComicInfo.xml", comic_info([("Series", "Solid"), ("Number", "3")])),
             ("Pages/page 1.gif", gif((9, 12), (9, 12))), ("notes.txt", b"Not a page.")]
    yield "comics/solid.cb7", seven_solid(solid)
    yield "comics/ppmd.cb7", seven_solid(solid[:3], coder=b"\x23\x03\x04\x01\x05\x06\x00\x00\x00\x01", encode=bytes)
    rar_pages = [("Book\\", None, 0, None), ("Book/page 10.png", png(8, 10, (1, 0, 0)), 0, None),
                 ("Book/page 2.png", png(8, 11, (0, 1, 0)), 0, None), ("broken.png", b"broken", 0, None),
                 ("ComicInfo.xml", comic_info([("Series", "Rar"), ("Number", "4")]), 0, None)]
    yield "comics/nested.cbr", rar4(rar_pages)
    yield "comics/encrypted-entry.cbr", rar4(rar_pages[:2] + [("secret.png", png(8, 12, (0, 0, 1)), 0x04, None)])
    yield "comics/encrypted-headers.cbr", rar4(rar_pages[1:3], main_flags=0x80)
    yield "comics/bad-crc.cbr", rar4(rar_pages[1:2] + [("page 3.png", png(8, 13, (1, 1, 1)), 0, 1234)])
    yield "comics/truncated.cbr", rar4(rar_pages[1:3], cut=-40)
    yield "comics/rar5.cbr", rar5([("page 1.png", png(8, 14, (2, 2, 2)))])


# --- fonts, table by table, so any table can be odd ----------------------------------------------------------

LENGTH_BASES = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163,
                195, 227, 258]
LENGTH_EXTRA = [0] * 8 + [1] * 4 + [2] * 4 + [3] * 4 + [4] * 4 + [5] * 4 + [0]
DISTANCE_BASES = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049,
                  3073, 4097, 6145, 8193, 12289, 16385, 24577]
DISTANCE_EXTRA = [0, 0, 0, 0] + [n for n in range(1, 14) for _ in (0, 1)]


def zlib_stream(data):
    """A zlib stream with greedy back-references (fixed Huffman codes), so tables really shrink, the same everywhere."""
    bits = Bits()
    bits.put(1, 1)
    bits.put(1, 2)

    def symbol(value):
        if value < 144:
            bits.code(0x30 + value, 8)
        elif value < 256:
            bits.code(0x190 + value - 144, 9)
        elif value < 280:
            bits.code(value - 256, 7)
        else:
            bits.code(0xC0 + value - 280, 8)

    seen = {}
    i = 0
    while i < len(data):
        best, at = 0, 0
        for start in reversed(seen.get(data[i:i + 3], [])[-32:]):
            if i - start > 32768:
                break
            n = 0
            while n < 258 and i + n < len(data) and data[start + n] == data[i + n]:
                n += 1
            if n > best:
                best, at = n, start
        if best >= 3:
            code = max(c for c in range(29) if LENGTH_BASES[c] <= best)
            symbol(257 + code)
            bits.put(best - LENGTH_BASES[code], LENGTH_EXTRA[code])
            distance = i - at
            code = max(c for c in range(30) if DISTANCE_BASES[c] <= distance)
            bits.code(code, 5)
            bits.put(distance - DISTANCE_BASES[code], DISTANCE_EXTRA[code])
            step = best
        else:
            symbol(data[i])
            step = 1
        for k in range(i, i + step):
            seen.setdefault(data[k:k + 3], []).append(k)
        i += step
    symbol(256)
    return b"\x78\x01" + bits.bytes() + struct.pack(">I", zlib.adler32(data))


def font_checksum(data):
    data = data + b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def sfnt(flavor, items, checksums=True, pad=True):
    """A font file from (tag, data) in directory order; a tag may be listed twice."""
    entries = len(items)
    power = 1 << (entries.bit_length() - 1)
    search = power * 16
    out = bytearray(struct.pack(">IHHHH", flavor, entries, search, power.bit_length() - 1, entries * 16 - search))
    at, body = 12 + 16 * entries, bytearray()
    for tag, data in items:
        out += tag + struct.pack(">III", font_checksum(data) if checksums else 0, at + len(body), len(data))
        body += data + (b"\0" * (-len(data) % 4) if pad else b"")
    return bytes(out + body)


def head(loca_format=0, mac_style=0):
    return struct.pack(">IIIIHHqqhhhhHHhhh", 0x10000, 0x10000, 0, 0x5F0F3CF5, 3, 1000, 0, 0, 0, -200, 1000, 800,
                       mac_style, 8, 2, loca_format, 0)


def hhea(metrics):
    return struct.pack(">IhhhHhhhhhh4hhH", 0x10000, 800, -200, 0, 1000, 0, 0, 1000, 1, 0, 0, 0, 0, 0, 0, 0, metrics)


def maxp(glyphs, depth=None):
    if depth is None:
        return struct.pack(">IH", 0x5000, glyphs)
    return struct.pack(">IH13H", 0x10000, glyphs, 64, 4, 64, 4, 2, 0, 0, 0, 0, 64, 32, 4, depth)


def hmtx(advances, lsbs):
    return b"".join(struct.pack(">Hh", a, l) for a, l in zip(advances, lsbs)) + \
        b"".join(struct.pack(">h", l) for l in lsbs[len(advances):])


def name_table(records):
    """[records]: (platform, encoding, language, name ID, bytes)."""
    strings, out = bytearray(), bytearray(struct.pack(">HHH", 0, len(records), 6 + 12 * len(records)))
    for platform, encoding, language, name_id, text in records:
        out += struct.pack(">6H", platform, encoding, language, name_id, len(text), len(strings))
        strings += text
    return bytes(out + strings)


def win(name_id, text, language=0x409):
    return 3, 1, language, name_id, text.encode("utf-16-be")


def os2(version, weight, selection):
    out = struct.pack(">HhHHh11h", version, 500, weight, 5, 0, *[0] * 11) + bytes(10)
    out += struct.pack(">4I", 0, 0, 0, 0) + b"WPRC" + struct.pack(">HHH", selection, 32, 0x6F22)
    out += struct.pack(">hhhHH", 800, -200, 0, 1000, 200)
    if version >= 1:
        out += struct.pack(">II", 1, 0)
    if version >= 2:
        out += struct.pack(">hhHHH", 500, 700, 0, 32, 2)
    return out


def post(names=None):
    if names is None:
        return struct.pack(">IIhhIIIII", 0x30000, 0, -100, 50, 0, 0, 0, 0, 0)
    indices, extra = [], []
    for n in names:
        if isinstance(n, int):
            indices.append(n)
        else:
            indices.append(258 + len(extra))
            extra.append(n)
    out = struct.pack(">IIhhIIIIIH", 0x20000, 0, -100, 50, 0, 0, 0, 0, 0, len(names))
    return out + struct.pack(f">{len(indices)}H", *indices) + b"".join(bytes([len(n)]) + n for n in extra)


def cmap_table(subtables):
    """[subtables]: (platform, encoding, body)."""
    out = bytearray(struct.pack(">HH", 0, len(subtables)))
    at = 4 + 8 * len(subtables)
    bodies = bytearray()
    for platform, encoding, body in subtables:
        out += struct.pack(">HHI", platform, encoding, at + len(bodies))
        bodies += body
    return bytes(out + bodies)


def cmap0(mapping):
    return struct.pack(">HHH", 0, 262, 0) + bytes(mapping.get(c, 0) for c in range(256))


def cmap4(segments):
    """[segments]: (start, end, delta, glyphs or None); a list of glyphs is read through idRangeOffset."""
    segments = list(segments) + [(0xFFFF, 0xFFFF, 1, None)]
    count = len(segments)
    arrays, glyph_ids = [], []
    for i, (start, end, delta, glyphs) in enumerate(segments):
        arrays.append(0 if glyphs is None else 2 * (count - i) + 2 * len(glyph_ids))
        glyph_ids += glyphs or []
    body = struct.pack(f">{count}H", *[s[1] for s in segments]) + b"\0\0"
    body += struct.pack(f">{count}H", *[s[0] for s in segments])
    body += struct.pack(f">{count}H", *[s[2] & 0xFFFF for s in segments])
    body += struct.pack(f">{count}H", *arrays) + struct.pack(f">{len(glyph_ids)}H", *glyph_ids)
    power = 1 << (count.bit_length() - 1)
    header = struct.pack(">HHHHHHH", 4, 14 + len(body), 0, 2 * count, 2 * power, power.bit_length() - 1,
                         2 * count - 2 * power)
    return header + body


def cmap6(first, glyphs):
    ids = struct.pack(f">{len(glyphs)}H", *glyphs)
    return struct.pack(">HHHHH", 6, 10 + len(ids), 0, first, len(glyphs)) + ids


def cmap2(glyphs):
    """One subheader for every single-byte code: the characters are its index shifted by eight, plus the byte."""
    keys = struct.pack(">256H", *[0] * 256)
    sub = struct.pack(">HHhH", 0, 256, 0, 2)
    body = keys + sub + struct.pack(">256H", *[glyphs.get(c, 0) for c in range(256)])
    return struct.pack(">HHH", 2, 6 + len(body), 0) + body


def cmap_groups(fmt, groups):
    body = b"".join(struct.pack(">III", *g) for g in groups)
    return struct.pack(">HHIII", fmt, 0, 16 + len(body), 0, len(groups)) + body


def cmap8(groups):
    body = bytes(8192) + struct.pack(">I", len(groups)) + b"".join(struct.pack(">III", *g) for g in groups)
    return struct.pack(">HHII", 8, 0, 12 + len(body), 0) + body


def cmap10(start, glyphs):
    ids = struct.pack(f">{len(glyphs)}H", *glyphs)
    return struct.pack(">HHIIII", 10, 0, 20 + len(ids), 0, start, len(glyphs)) + ids


def cmap14():
    return struct.pack(">HII", 14, 10, 0)


def simple_glyph(contours, instructions=b"", repeat=False):
    """[contours]: lists of (x, y, on curve). Points are written with short or long deltas as they need."""
    points = [p for c in contours for p in c]
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    ends, total = [], 0
    for c in contours:
        total += len(c)
        ends.append(total - 1)
    out = struct.pack(">5h", len(contours), min(xs), min(ys), max(xs), max(ys))
    out += struct.pack(f">{len(ends)}H", *ends) + struct.pack(">H", len(instructions)) + instructions
    flags, xb, yb, px, py = [], b"", b"", 0, 0
    for x, y, on in points:
        f = 1 if on else 0
        for d, same, short, name in ((x - px, 0x10, 2, "x"), (y - py, 0x20, 4, "y")):
            if d == 0:
                f |= same
                coded = b""
            elif -255 <= d <= 255:
                f |= short | (same if d > 0 else 0)
                coded = bytes([abs(d)])
            else:
                coded = struct.pack(">h", d)
            if name == "x":
                xb += coded
            else:
                yb += coded
        flags.append(f)
        px, py = x, y
    if repeat and len(flags) > 2 and len(set(flags[1:])) == 1:
        out += bytes([flags[0], flags[1] | 8, len(flags) - 2])
    else:
        out += bytes(flags)
    return out + xb + yb


def components(parts, instructions=False):
    """[parts]: (glyph, dx, dy, words, scale) with scale None or one, two or four F2Dot14 numbers."""
    out = bytearray()
    for i, (glyph, dx, dy, words, scale) in enumerate(parts):
        flags = (1 if words else 0) | 2
        if scale is not None:
            flags |= {1: 8, 2: 0x40, 4: 0x80}[len(scale)]
        if i + 1 < len(parts):
            flags |= 0x20
        elif instructions:
            flags |= 0x100
        out += struct.pack(">HH", flags, glyph)
        out += struct.pack(">hh", dx, dy) if words else struct.pack(">bb", dx, dy)
        out += b"".join(struct.pack(">h", s) for s in scale or ())
    return bytes(out)


def composite_glyph(parts, instructions=None):
    out = struct.pack(">5h", -1, 0, -200, 600, 800) + components(parts, instructions is not None)
    return out + (struct.pack(">H", len(instructions)) + instructions if instructions is not None else b"")


def glyf_loca(glyphs, long=False):
    data, offsets = bytearray(), []
    for g in glyphs:
        offsets.append(len(data))
        data += g + b"\0" * (-len(g) % 4 if long else len(g) % 2)
    offsets.append(len(data))
    if long:
        loca = struct.pack(f">{len(offsets)}I", *offsets)
    else:
        loca = struct.pack(f">{len(offsets)}H", *[o // 2 for o in offsets])
    return bytes(data), loca


SQUARE = [[(50, 0, True), (550, 0, True), (550, 700, True), (50, 700, True)]]


def outlines():
    """Glyph 0 and a few shapes with short, long, curved and repeated points."""
    wide = [[(-300, -150, True), (900, -150, True), (900, 950, False), (-300, 950, True)]]
    curve = [[(0, 0, True), (100, 300, False), (300, 300, True), (300, 0, True)],
             [(120, 60, True), (180, 60, True), (180, 1, True)]]
    return [simple_glyph(SQUARE, b"\xb0\x01"), simple_glyph(wide), simple_glyph(curve, repeat=True),
            simple_glyph([[(10 * k, 0, True) for k in range(20)]], repeat=True), b""]


def gsub(extension=True):
    """Script, feature and lookup lists with single, ligature, extension and ignored lookups."""
    def lang_sys(features):
        return struct.pack(">HHH", 0, 0xFFFF, len(features)) + struct.pack(f">{len(features)}H", *features)

    def script(default, langs):
        head_len = 4 + 6 * len(langs)
        out, body = bytearray(struct.pack(">HH", head_len if default is not None else 0, len(langs))), bytearray()
        if default is not None:
            body += lang_sys(default)
        for tag, features in langs:
            out += tag + struct.pack(">H", head_len + len(body))
            body += lang_sys(features)
        return bytes(out + body)

    def listed(items, record):
        out, body = bytearray(struct.pack(">H", len(items))), bytearray()
        head_len = 2 + record * len(items)
        for tag, data in items:
            out += (tag or b"") + struct.pack(">H", head_len + len(body))
            body += data
        return bytes(out + body)

    scripts = listed([(b"DFLT", script([0, 1], [])), (b"latn", script([0], [(b"DEU ", [1]), (b"TRK ", [0, 2])]))], 6)
    feature = lambda lookups: struct.pack(">HH", 0, len(lookups)) + struct.pack(f">{len(lookups)}H", *lookups)
    features = listed([(b"liga", feature([0])), (b"smcp", feature([1, 3])), (b"aalt", feature([2, 9]))], 6)
    coverage1 = lambda glyphs: struct.pack(">HH", 1, len(glyphs)) + struct.pack(f">{len(glyphs)}H", *glyphs)
    coverage2 = lambda ranges: struct.pack(">HH", 2, len(ranges)) + b"".join(struct.pack(">HHH", *r) for r in ranges)
    ligature = struct.pack(">HH", 3, 2) + struct.pack(">H", 2)
    lig_set = struct.pack(">HH", 1, 4) + ligature
    ligatures = struct.pack(">HHHH", 1, 8 + len(lig_set), 1, 8) + lig_set + coverage1([1])
    single2 = struct.pack(">HHH", 2, 10, 2) + struct.pack(">HH", 3, 2) + coverage2([(1, 2, 0)])
    single1 = struct.pack(">HHh", 1, 6, 1) + coverage1([2])

    def lookup(kind, subtables, flag=0):
        out = bytearray(struct.pack(">HHH", kind, flag, len(subtables)))
        head_len = 6 + 2 * len(subtables) + (2 if flag & 0x10 else 0)
        body = bytearray()
        offsets = []
        for s in subtables:
            offsets.append(head_len + len(body))
            body += s
        out += struct.pack(f">{len(offsets)}H", *offsets)
        if flag & 0x10:
            out += struct.pack(">H", 0)
        return bytes(out + body)

    lookups = [lookup(4, [ligatures]), lookup(1, [single2], flag=0x10)]
    lookups.append(lookup(7, [struct.pack(">HHI", 1, 1, 8) + single1]) if extension else lookup(1, [single1]))
    lookups.append(lookup(6, [struct.pack(">HH", 3, 0)]))
    lookup_list = listed([(None, l) for l in lookups], 2)
    header_len = 10
    features_at = header_len + len(scripts)
    return struct.pack(">HHHHH", 1, 0, header_len, features_at, features_at + len(features)) \
        + scripts + features + lookup_list


def kern(pairs):
    body = struct.pack(">HHHH", len(pairs), 6, 0, 0) + b"".join(struct.pack(">HHh", *p) for p in pairs)
    return struct.pack(">HHHHH", 0, 1, 0, 6 + len(body), 1) + body


def truetype(**overrides):
    """The tables of a small TrueType font; [overrides] replace (or, set to None, drop) tables."""
    glyphs = outlines()
    glyf, loca = glyf_loca(glyphs)
    latin = {c: 1 + c % 3 for c in b"AaZz"}
    tables = {
        b"cmap": cmap_table([(3, 1, cmap4([(0x41, 0x41, 1 - 0x41, None), (0x5A, 0x5A, 0, [2]), (0x61, 0x61, 0, [3]),
                                           (0x7A, 0x7A, 1 - 0x7A, None), (0x416, 0x416, 0, [1]),
                                           (0x436, 0x436, 2 - 0x436, None)])),
                             (1, 0, cmap0(latin))]),
        b"head": head(),
        b"hhea": hhea(len(glyphs)),
        b"hmtx": hmtx([600] * len(glyphs), [50, -300, 0, 0, 0]),
        b"maxp": maxp(len(glyphs), depth=2),
        b"name": name_table([win(1, "WordPerch Synth"), win(2, "Regular")]),
        b"OS/2": os2(4, 400, 0x40),
        b"post": post(),
        b"glyf": glyf,
        b"loca": loca,
    }
    for name, data in overrides.items():
        tag = name.encode("latin-1")
        if data is None:
            tables.pop(tag, None)
        else:
            tables[tag] = data
    return tables


def cff_index(items):
    if not items:
        return b"\0\0"
    offsets, at = [1], 1
    for item in items:
        at += len(item)
        offsets.append(at)
    return struct.pack(">HB", len(items), 4) + b"".join(struct.pack(">I", o) for o in offsets) + b"".join(items)


def cff_int(value, wide=False):
    if wide:
        return b"\x1d" + struct.pack(">i", value)
    if -107 <= value <= 107:
        return bytes([value + 139])
    return b"\x1c" + struct.pack(">h", value)


def cff_real(text):
    nibbles, i = [], 0
    while i < len(text):
        if text.startswith("E-", i):
            nibbles.append(0xC)
            i += 2
            continue
        nibbles.append({".": 0xA, "E": 0xB, "-": 0xE}[text[i]] if text[i] in ".E-" else int(text[i]))
        i += 1
    nibbles += [0xF] * (2 - len(nibbles) % 2)
    return b"\x1e" + bytes(nibbles[k] << 4 | nibbles[k + 1] for k in range(0, len(nibbles), 2))


def cff_dict(entries):
    """[entries]: (operator bytes, operands); an int operand in a list is written wide (5 bytes) for offsets."""
    out = bytearray()
    for op, operands in entries:
        for value in operands:
            if isinstance(value, str):
                out += cff_real(value)
            elif isinstance(value, list):
                out += cff_int(value[0], wide=True)
            else:
                out += cff_int(value)
        out += op
    return bytes(out)


def cff(cid):
    """A CFF font of endchar outlines: CID-keyed (two font dicts, FDSelect format 3, charset format 2), or named with
    a custom encoding and supplement and charset format 1. Offsets are written wide, so the second layout fits."""
    glyphs = 5
    strings = cff_index([b"Adobe", b"Identity", b"WordPerch-CID", b"sevenths"])  # SIDs 391 to 394

    def private(subrs):
        return cff_dict([(b"\x06", [-20, 20, 680, 20]), (b"\x0c\x09", ["0.039625"]), (b"\x0a", [80]),
                         (b"\x0c\x0e", [1]), (b"\x14", [500]), (b"\x15", ["-2.5E-1"]), (b"\x13", [[subrs]])])

    size = len(private(0))
    matrix = (b"\x0c\x07", ["0.001", 0, 0, "0.001", 0, 0])

    def parts(at):
        yield "charstrings", cff_index([b"\x0e"] * glyphs)
        if cid:
            yield "charset", b"\x02" + struct.pack(">HH", 1, glyphs - 2)
            fd0 = cff_dict([(b"\x0c\x26", [393]), (b"\x0c\x07", ["1", 0, 0, "1", 0, 0]),
                            (b"\x12", [[size], [at.get("private", 0)]])])
            yield "fdarray", cff_index([fd0, cff_dict([(b"\x0c\x26", [393])])])
            yield "fdselect", b"\x03" + struct.pack(">HHBHBH", 2, 0, 0, 2, 1, glyphs)
        else:
            yield "charset", b"\x01" + struct.pack(">HBHB", 1, 1, 394, 1)
            yield "encoding", b"\x81\x02" + bytes([65, 1, 97, 0]) + b"\x01\xc8" + struct.pack(">H", 394)
        yield "private", private(size)
        yield "subrs", cff_index([b"\x0b"])

    def top(at):
        offsets = [(b"\x0f", [[at.get("charset", 0)]]), (b"\x11", [[at.get("charstrings", 0)]])]
        if cid:
            return cff_dict([(b"\x0c\x1e", [391, 392, 0]), (b"\x00", [394]), (b"\x0c\x22", [glyphs]), matrix,
                             (b"\x05", [0, -200, 600, 800])] + offsets +
                            [(b"\x0c\x24", [[at.get("fdarray", 0)]]), (b"\x0c\x25", [[at.get("fdselect", 0)]])])
        return cff_dict([(b"\x00", [394]), (b"\x0c\x01", [1]), matrix] + offsets +
                        [(b"\x10", [[at.get("encoding", 0)]]), (b"\x12", [[size], [at.get("private", 0)]])])

    def layout(at):
        start = 4 + len(cff_index([b"WordPerchSynth"])) + len(cff_index([top(at)])) + len(strings) + 2
        places, body = {}, bytearray()
        for key, data in parts(at):
            places[key] = start + len(body)
            body += data
        return places, bytes(body)

    places, _ = layout({})
    _, body = layout(places)
    return b"\x01\x00\x04\x04" + cff_index([b"WordPerchSynth"]) + cff_index([top(places)]) + strings + b"\0\0" + body


def opentype(cid):
    tables = truetype(glyf=None, loca=None)
    tables[b"CFF "] = cff(cid)
    tables[b"maxp"] = maxp(5)
    tables[b"name"] = name_table([win(1, "WordPerch CFF"), win(2, "Bold"), win(16, " WordPerch Typo ")])
    tables[b"OS/2"] = os2(1, 0, 0x21)
    tables[b"GSUB"] = gsub()
    return tables


def u255(value):
    if value < 253:
        return bytes([value])
    if value < 506:
        return bytes([255, value - 253])
    if value < 762:
        return bytes([254, value - 506])
    return bytes([253]) + struct.pack(">H", value)


def base128(value):
    out = [value & 0x7F]
    value >>= 7
    while value:
        out.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(out))


def triplet(dx, dy, on):
    """WOFF2's encoding of a point's move, choosing the shortest form as the reference encoder does."""
    flag = 0 if on else 0x80
    ax, ay, xs, ys = abs(dx), abs(dy), int(dx >= 0), int(dy >= 0)
    sign = xs + 2 * ys
    if dx == 0 and ay < 1280:
        return bytes([flag + ((ay & 0xF00) >> 7) + ys]), bytes([ay & 0xFF])
    if dy == 0 and ax < 1280:
        return bytes([flag + 10 + ((ax & 0xF00) >> 7) + xs]), bytes([ax & 0xFF])
    if ax < 65 and ay < 65:
        return (bytes([flag + 20 + ((ax - 1) & 0x30) + (((ay - 1) & 0x30) >> 2) + sign]),
                bytes([((ax - 1) & 0xF) << 4 | ((ay - 1) & 0xF)]))
    if ax < 769 and ay < 769:
        return (bytes([flag + 84 + 12 * (((ax - 1) & 0x300) >> 8) + (((ay - 1) & 0x300) >> 6) + sign]),
                bytes([(ax - 1) & 0xFF, (ay - 1) & 0xFF]))
    if ax < 4096 and ay < 4096:
        return bytes([flag + 120 + sign]), bytes([ax >> 4, (ax & 0xF) << 4 | ay >> 8, ay & 0xFF])
    return bytes([flag + 124 + sign]), struct.pack(">HH", ax, ay)


def transformed_glyf(shapes, overlap=()):
    """WOFF2's glyf transform of [shapes]: None (empty), (contours, explicit box, instructions) or ("composite",
    bytes of its components, instructions)."""
    streams = {k: bytearray() for k in ("contours", "points", "flags", "glyphs", "composite", "boxes", "code")}
    bitmap = bytearray(4 * ((len(shapes) + 31) // 32))
    for i, shape in enumerate(shapes):
        if shape is None:
            streams["contours"] += struct.pack(">h", 0)
            continue
        if shape[0] == "composite":
            _, components, code = shape
            streams["contours"] += struct.pack(">h", -1)
            bitmap[i >> 3] |= 0x80 >> (i & 7)
            streams["boxes"] += struct.pack(">4h", -10, -200, 600, 800)
            streams["composite"] += components
            if code is not None:
                streams["glyphs"] += u255(len(code))
                streams["code"] += code
            continue
        contours, box, code = shape
        streams["contours"] += struct.pack(">h", len(contours))
        x = y = 0
        for c in contours:
            streams["points"] += u255(len(c))
            for px, py, on in c:
                f, data = triplet(px - x, py - y, on)
                streams["flags"] += f
                streams["glyphs"] += data
                x, y = px, py
        streams["glyphs"] += u255(len(code))
        streams["code"] += code
        if box:
            bitmap[i >> 3] |= 0x80 >> (i & 7)
            streams["boxes"] += struct.pack(">4h", *box)
    boxes = bytes(bitmap) + bytes(streams["boxes"])
    order = [streams["contours"], streams["points"], streams["flags"], streams["glyphs"], streams["composite"], boxes,
             streams["code"]]
    out = struct.pack(">HHHH", 0, 1 if overlap else 0, len(shapes), 0)
    out += b"".join(struct.pack(">I", len(s)) for s in order)
    out += b"".join(bytes(s) for s in order)
    if overlap:
        out += bytes(sum(0x80 >> (i & 7) for i in overlap if i >> 3 == byte) for byte in range((len(shapes) + 7) // 8))
    return out


def brotli_stored(data):
    """A Brotli stream of uncompressed metablocks (at most 65536 bytes each), then the empty last one."""
    bits = Bits()
    bits.put(0, 1)  # WBITS 16
    for at in range(0, len(data), 65536):
        chunk = data[at:at + 65536]
        bits.put(0, 1)  # ISLAST
        bits.put(0, 2)  # MNIBBLES: 4
        bits.put(len(chunk) - 1, 16)
        bits.put(1, 1)  # ISUNCOMPRESSED
        if bits.n:
            bits.put(0, 8 - bits.n)
        bits.out += chunk
    bits.put(3, 2)  # ISLAST, ISLASTEMPTY
    return bits.bytes()


def woff2(flavor, entries, total_sfnt=0):
    """[entries]: (tag, original length, transform version, data as stored). The stream holds them in order."""
    tags = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"glyf",
            b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern", b"LTSH", b"PCLT",
            b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB"]
    directory = bytearray()
    for tag, length, version, data in entries:
        known = tags.index(tag) if tag in tags else 63
        directory += bytes([known | version << 6]) + (tag if known == 63 else b"") + base128(length)
        if (version == 0) == (tag in (b"glyf", b"loca")):
            directory += base128(len(data))
    stream = brotli_stored(b"".join(e[3] for e in entries))
    body = bytes(directory) + stream
    body += b"\0" * (-len(body) % 4)
    header = struct.pack(">4sIIHHIIHHIIIII", b"wOF2", flavor, 48 + len(body), len(entries), 0, total_sfnt,
                         len(stream), 1, 0, 0, 0, 0, 0, 0)
    return header + body


def woff(flavor, tables, stored=()):
    """WOFF with every table compressed (but those in [stored]) when that is smaller."""
    tags = sorted(tables)
    at = 44 + 20 * len(tags)
    directory, body = bytearray(), bytearray()
    for tag in tags:
        data = tables[tag]
        packed = zlib_stream(data)
        if tag in stored or len(packed) >= len(data):
            packed = data
        directory += tag + struct.pack(">IIII", at + len(body), len(packed), len(data), font_checksum(data))
        body += packed + b"\0" * (-len(packed) % 4)
    total = 12 + 16 * len(tags) + sum(len(t) + (-len(t) % 4) for t in tables.values())
    header = struct.pack(">4sIIHHIHHIIIII", b"wOFF", flavor, 44 + len(directory) + len(body), len(tags), 0, total,
                         1, 0, 0, 0, 0, 0, 0)
    return header + bytes(directory) + bytes(body)




def fonts():
    # An odd directory: tables in reverse order, no checksums or padding, and the name table listed twice (the last
    # counts). Names in Macintosh Roman, a style with a little-endian byte-order mark, a blank typographic style, a
    # family cut inside a surrogate pair, and an OS/2 too short for its weight, so head's macStyle decides.
    odd = truetype(head=head(mac_style=3), post=post([0, b"a", b"zed", 3, b"zed"]), name=name_table([
        (1, 0, 0, 1, "Perch\u00e9".encode("latin-1")), win(16, "W" * 79 + "\U0001F426"),
        (0, 3, 0, 2, b"\xff\xfe" + "Kursiv".encode("utf-16-le"))]))
    odd[b"OS/2"] = os2(0, 0, 1)[:62]
    items = [(b"OS/2", odd.pop(b"OS/2")), (b"name", name_table([win(1, "Never seen")]))]
    items += [(tag, odd[tag]) for tag in sorted(odd, reverse=True)]
    yield "fonts/odd-directory.ttf", sfnt(0x74727565, items, checksums=False, pad=False)

    # Every cmap format FontBox reads, with format 12 (3, 10) chosen: some groups run past the last glyph.
    many = {c: g for g, c in enumerate(b"AaZz", 1)}
    groups = [(c, c, g) for c, g in many.items()] + [(0x3A9, 0x3A9, 5), (0x3C9, 0x3C9, 5), (0x5E9, 0x5E9, 1),
              (0x304B, 0x304B, 6), (0x30AB, 0x30AB, 6), (0x6587, 0x6587, 7), (0x6F22, 0x6F22, 7),
              (0xD55B, 0xD55D, 6), (0x639, 0x639, 8)]
    shapes = outlines() + [simple_glyph(SQUARE)] * 3
    glyf, loca = glyf_loca(shapes)
    cmaps = truetype(glyf=glyf, loca=loca, maxp=maxp(8, depth=1), hhea=hhea(4), hmtx=hmtx([600] * 4, [50] * 8),
                     cmap=cmap_table([(3, 1, cmap4([(0x41, 0x5A, 1 - 0x41, None)])), (1, 0, cmap0(many)),
                                      (3, 10, cmap_groups(12, groups)), (0, 6, cmap_groups(13, [(0x41, 0x5A, 1)])),
                                      (3, 7, cmap8([(0x41, 0x45, 1)])), (0, 5, cmap14()), (3, 2, cmap2(many)),
                                      (1, 1, cmap6(0x41, [1, 2, 3])), (0, 1, cmap10(0x10000, [1, 2, 3]))]),
                     kern=kern([(1, 2, -40), (2, 3, 25)]), GSUB=gsub(), fvar=b"\0\x01\0\0" + bytes(12),
                     vhea=hhea(2), vmtx=hmtx([1000, 1000], [0] * 8),
                     VORG=struct.pack(">IhHHh", 0x10000, 880, 1, 3, 900),
                     post=post([0, 36, b"alpha", b"beta", 37, 1, 2, 3]))
    yield "fonts/cmaps.ttf", sfnt(0x10000, sorted(cmaps.items()))

    # Only a Macintosh cmap and family, which FontBox falls back on; a blank typographic style, so "Regular"; no
    # OS/2, so the slant is head's.
    mac = truetype(cmap=cmap_table([(1, 0, cmap0(many))]), name=name_table([(1, 0, 0, 1, b"Mac Only"), win(17, "  ")]),
                   head=head(mac_style=2), **{"OS/2": None})
    yield "fonts/fallback-cmap.ttf", sfnt(0x10000, sorted(mac.items()))

    # Glyph 0 is a composite of words, bytes and every kind of scale, with instructions; loca is long and hmtx has
    # one metric.
    parts = [(1, 300, -20, True, (0x4000,)), (2, 5, -5, False, (0x4000, 0x2000)),
             (3, 0, 0, False, (0x4000, 0, 0, 0x4000))]
    glyf, loca = glyf_loca([composite_glyph(parts, b"\xb0\x00")] + outlines()[1:], long=True)
    composite = truetype(glyf=glyf, loca=loca, head=head(loca_format=1), hhea=hhea(1), hmtx=hmtx([600], [0] * 5),
                         **{"OS/2": os2(4, 300, 1)})
    yield "fonts/composite.ttf", sfnt(0x10000, sorted(composite.items()))
    yield "fonts/composite.woff", woff(0x10000, composite, stored={b"name"})

    named, cid = opentype(cid=False), opentype(cid=True)
    yield "fonts/named.otf", sfnt(0x4F54544F, sorted(named.items()))
    yield "fonts/cid.otf", sfnt(0x4F54544F, sorted(cid.items()))
    yield "fonts/named.woff2", woff2(0x4F54544F, [(tag, len(data), 0, data) for tag, data in sorted(named.items())])

    # WOFF2 with glyf, loca and hmtx transformed: an empty glyph, a composite with instructions, explicit boxes and
    # every size of point move; and a table with a tag of its own.
    moves = [(0, 0, True), (0, 900, True), (-1100, 900, False), (-1100, 0, True), (-1060, 40, True),
             (-500, 600, False), (3000, -4000, True), (3000, 0, True), (2990, 3, False)]
    shapes = [(SQUARE, None, b"\xb0\x01"), ([moves], (-1100, -4000, 3000, 900), b""), None,
              ("composite", components([(0, 10, 10, False, None), (1, 400, 0, True, (0x4000,))], True), b"\x00"),
              ([[(5, 5, True), (5, 25, False), (25, 25, True)], [(60, 60, True), (61, 300, True)]], None, b"")]
    tables = truetype(hhea=hhea(5), maxp=maxp(5, depth=2))
    data = transformed_glyf(shapes, overlap={0, 4})
    entries = [(tag, len(tables[tag]), 0, tables[tag]) for tag in (b"cmap", b"head", b"hhea", b"maxp", b"name", b"OS/2",
                                                                    b"post")]
    entries += [(b"hmtx", 20, 1, b"\x01" + struct.pack(">5H", 600, 600, 0, 600, 400)), (b"glyf", len(data), 0, data),
                (b"loca", 12, 0, b""), (b"zzzz", 4, 0, b"wp\0\1")]
    yield "fonts/transformed.woff2", woff2(0x10000, entries)
    plain = [(tag, len(cmaps[tag]), 3 if tag in (b"glyf", b"loca") else 0, cmaps[tag]) for tag in sorted(cmaps)]
    yield "fonts/null-transform.woff2", woff2(0x10000, plain)

    # Collections, which are refused whatever they hold.
    single = sfnt(0x10000, sorted(truetype().items()))
    yield "fonts/collection.ttc", b"ttcf" + struct.pack(">IIIII", 0x10000, 1, 16, 0, 0) + single
    yield "fonts/collection.woff", woff(0x74746366, truetype())
    yield "fonts/collection.woff2", woff2(0x74746366, [(tag, len(data), 3 if tag in (b"glyf", b"loca") else 0, data)
                                                         for tag, data in sorted(truetype().items())])


def files():
    for generator in (zips, epubs, fb2s, comics, fonts):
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
