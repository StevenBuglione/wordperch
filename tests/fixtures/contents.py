#!/usr/bin/env python3
"""Writes the synthetic books whose tables of contents the server reads (#370) to tests/fixtures/contents/.

    python3 -I tests/fixtures/contents.py           # write them
    python3 -I tests/fixtures/contents.py --check   # fail if the committed files differ

Every book is original text written for WordPerch. Archives are stored and dated 1980-01-01, so every run gives the
same bytes.

- harbour-nav.epub    EPUB 3: a cover, a dedication without an entry, two parts (one a file of its own, one an
                      unlinked heading), two chapters in one file, a chapter whose file goes on in a second file
                      without an entry, and an appendix entry into the middle of the notes
- harbour-ncx.epub    the same book as an EPUB 2: an NCX with a DOCTYPE, self-closing and closed content elements,
                      in a folder of its own
- harbour-both.epub   EPUB 3 with an empty navigation document and a complete NCX
- plain.epub          no table of contents at all
- all-chapter.epub    every entry is called "Chapter"
- file-names.epub     entries named after their files, with two real names
- hostile.epub        markup, control and direction characters, a title of 9,000 letters, 200 levels, 5,000 entries,
                      and links out of the book
- nested.fb2          FB2 sections in sections, one of them without a title
- nested.pdf          a PDF whose bookmarks have three levels, two of them on one page
- bookmarks.cbz       a comic whose ComicInfo.xml names two pages
"""
import io
import struct
import sys
import zipfile
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent / "contents"
DATE = (1980, 1, 1, 0, 0, 0)
PROSE = "The harbour woke before the town did, and the gulls before either of them. "


def archive(files, first=None):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
        for name, data in ([first] if first else []) + files:
            info = zipfile.ZipInfo(name, DATE)
            info.compress_type = zipfile.ZIP_STORED
            info.create_system = 0
            z.writestr(info, data if isinstance(data, bytes) else data.encode())
    return out.getvalue()


def page(body):
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<html xmlns="http://www.w3.org/1999/xhtml" '
            f'xmlns:epub="http://www.idpf.org/2007/ops"><head><title>x</title></head><body>\n{body}\n</body></html>\n')


def prose(lines):
    return "".join(f"<p>{PROSE * 5}</p>\n" for _ in range(lines))


HARBOUR = [
    ("cover.xhtml", '<div><img src="cover.png" alt=""/></div>'),
    ("dedication.xhtml", "<p>For everyone who waits on a quay.</p>"),
    ("part-1.xhtml", "<h1>Part One</h1><p>The outer wall</p>"),
    ("ch-1.xhtml", "<h2>Salt &amp; Rope</h2>" + prose(4)),
    ("ch-2-3.xhtml", '<h2 id="two">The Bell</h2>' + prose(4) + '<h2><a id="three"></a>The <i>Tern</i></h2>' + prose(4)),
    ("ch-4.xhtml", "<h2>Night Watch</h2>" + prose(4)),
    ("ch-4b.xhtml", prose(4)),
    ("ch-5.xhtml", "<h2>Morning</h2>" + prose(4)),
    ("notes.xhtml", prose(3) + '<h2 id="tide tables">Tide Tables</h2>' + prose(3)),
]


def book(files, nav=None, ncx=None, ncx_at="toc.ncx"):
    items = "".join(f'<item id="s{i}" href="text/{n}" media-type="application/xhtml+xml"/>\n' for i, (n, _) in enumerate(files))
    spine = "".join(f'<itemref idref="s{i}"/>\n' for i in range(len(files)))
    if nav is not None:
        items += '<item id="nav" href="nav/nav.xhtml" media-type="application/xhtml+xml" properties="scripted nav"/>\n'
    if ncx is not None:
        items += f'<item id="ncx" href="{ncx_at}" media-type="application/x-dtbncx+xml"/>\n'
    opf = (f'<?xml version="1.0" encoding="UTF-8"?>\n<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">\n'
           '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:wordperch:fixture:contents</dc:identifier>'
           f'<dc:title>The Harbour Wall</dc:title><dc:language>en</dc:language></metadata>\n<manifest>\n{items}</manifest>\n'
           f'<spine{" toc=" + chr(34) + "ncx" + chr(34) if ncx is not None else ""}>\n{spine}</spine>\n</package>\n')
    out = [
        ("META-INF/container.xml", '<?xml version="1.0"?>\n<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
         '<rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>\n'),
        ("OEBPS/book.opf", opf),
    ]
    out += [(f"OEBPS/text/{n}", page(b)) for n, b in files]
    if nav is not None:
        out.append(("OEBPS/nav/nav.xhtml", nav))
    if ncx is not None:
        out.append((f"OEBPS/{ncx_at}", ncx))
    return archive(out, ("mimetype", "application/epub+zip"))


def nav_page(items):
    return page(f'<nav epub:type="landmarks"><ol><li><a href="../text/cover.xhtml">Start here</a></li></ol></nav>\n'
                f'<nav epub:type="toc" hidden=""><h1>Contents</h1><ol>{items}</ol></nav>')


HARBOUR_NAV = """
<li><a href="../text/cover.xhtml">Cover</a></li>
<li><a href="../text/part-1.xhtml">Part One: The Outer Wall</a><ol>
<li><a href="../text/ch-1.xhtml">Salt &amp; Rope</a></li>
<li><a href="../text/ch-2-3.xhtml#two">The Bell</a></li>
<li><a href="../text/ch-2-3.xhtml#three">The <i>Tern</i></a></li></ol></li>
<li><span>Part Two</span><ol>
<li><a href="../text/ch-4.xhtml">Night
   Watch</a></li>
<li><a href="../text/ch-5.xhtml">Morning</a></li></ol></li>
<li><a href="../text/notes.xhtml#tide%20tables">Tide Tables</a></li>
<li><a href="../text/missing.xhtml">A page that isn't here</a></li>
"""


def point(title, src, inside="", closed=False):
    content = f'<content src="{src}"></content>' if closed else f'<content src="{src}"/>'
    return f'<navPoint id="x"><navLabel><text>{title}</text></navLabel>{content}{inside}</navPoint>\n'


def ncx_page(points):
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" '
            '"http://www.daisy.org/z3986/2005/ncx-2005-1.dtd">\n<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">'
            '<head><meta name="dtb:depth" content="2"/></head><docTitle><text>The Harbour Wall</text></docTitle>\n'
            f'<navMap>\n{points}</navMap>\n<pageList><pageTarget><navLabel><text>1</text></navLabel><content src="x#p1"/></pageTarget></pageList></ncx>\n')


def harbour_ncx(up):
    chapters = (point("Salt &amp; Rope", up + "text/ch-1.xhtml") + point("The Bell", up + "text/ch-2-3.xhtml#two", closed=True)
                + point("<![CDATA[The Tern]]>", up + "text/ch-2-3.xhtml#three"))
    watch = point("Night Watch", up + "text/ch-4.xhtml") + point("Morning", up + "text/ch-5.xhtml")
    return ncx_page(point("Cover", up + "text/cover.xhtml") + point("Part One: The Outer Wall", up + "text/part-1.xhtml", chapters)
                    + point("Part Two", up + "text/ch-4.xhtml", watch) + point("Tide Tables", up + "text/notes.xhtml#tide%20tables"))


def simple(names):
    return [(n, f"<p>{t}</p>" + prose(3)) for n, t in names]


def links(names):
    return "".join(f'<li><a href="../text/{n}">{t}</a></li>' for n, t in names)


def hostile():
    files = simple([(f"p{i}.xhtml", "Page") for i in range(1, 9)])
    deep = '<li><a href="../text/p7.xhtml">Deep</a>' + "".join(
        f'<ol><li><a href="../text/p7.xhtml">Level {i}</a>' for i in range(1, 201)) + "</li></ol>" * 200 + "</li>"
    items = (
        '<li><a href="../text/p1.xhtml">&lt;script&gt;alert(1)&lt;/script&gt;&lt;b&gt;Bold&lt;/b&gt; Option&lt;T&gt;</a></li>'
        '<li><a href="../text/p2.xhtml">Left\u202eright\u2066\u200b\u0007 a\u0085\u2028b</a></li>'
        f'<li><a href="../text/p3.xhtml">{"long " * 1800}</a></li>'
        '<li><a href="../text/p4.xhtml"> \u2014 * \u2014 </a></li>'
        '<li><a href="../../../../etc/passwd">Outside</a></li><li><a href="https://example.com/">Web</a></li>'
        '<li><a href="javascript:alert(1)">Script</a></li><li><a href="../text/p5.xhtml#%zz">Bad fragment</a></li>'
        '<li><a href="../text/%zz.xhtml">Bad path</a></li><li><a href="../text/p6.xhtml#nowhere">Missing place</a></li>'
        + deep + "".join(f'<li><a href="../text/p8.xhtml">Entry {i}</a></li>' for i in range(5000)))
    return book(files, nav=nav_page(items))


def nested_fb2():
    def section(title, body, inside=""):
        head = f"<title>{title}</title>" if title else ""
        return f"<section>{head}<p>{body}</p>{inside}</section>"

    def part(title, inside):
        return f"<section><title>{title}</title>{inside}</section>"

    return ('<?xml version="1.0" encoding="UTF-8"?>\n<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0"><description><title-info>'
            "<book-title>The Harbour Wall</book-title><lang>en</lang></title-info></description>\n<body><title><p>The Harbour Wall</p></title>\n"
            + part("<p>Part One</p><p>The Outer Wall</p>", section("<p>Salt</p>", PROSE * 5) + section("<p>Rope</p>", PROSE * 5))
            + section("", PROSE * 5) + section("<p>Morning</p>", PROSE * 5) + "\n</body></FictionBook>\n").encode()


def nested_pdf(total=6):
    objects = []

    def add(data):
        objects.append(data)
        return len(objects)

    pages = total
    first_page = 4
    outline = first_page + 2 * total
    marks = [("Part One", 1, None), ("Salt", 1, 0), ("The knot", 2, 1), ("Rope", 3, 0), ("Part Two", 5, None), ("Night Watch", 5, 4)]
    number = {i: outline + 1 + i for i in range(len(marks))}
    add("<< /Type /Catalog /Pages 2 0 R /Outlines %d 0 R >>" % outline)
    add("<< /Type /Pages /Count %d /Kids [%s] >>" % (pages, " ".join(f"{first_page + 2 * i} 0 R" for i in range(total))))
    add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    for i in range(total):
        add(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {first_page + 2 * i + 1} 0 R >>")
        lines = "".join(f"BT /F1 12 Tf 72 {700 - 16 * n} Td ({PROSE.strip()}) Tj ET\n" for n in range(6))
        add(f"<< /Length {len(lines)} >>\nstream\n{lines}endstream")
    top = [i for i, m in enumerate(marks) if m[2] is None]
    add(f"<< /Type /Outlines /First {number[top[0]]} 0 R /Last {number[top[-1]]} 0 R /Count {len(top)} >>")
    for i, (title, at, parent) in enumerate(marks):
        peers = [j for j, m in enumerate(marks) if m[2] == parent]
        inside = [j for j, m in enumerate(marks) if m[2] == i]
        where = peers.index(i)
        links = f" /Prev {number[peers[where - 1]]} 0 R" if where else ""
        links += f" /Next {number[peers[where + 1]]} 0 R" if where + 1 < len(peers) else ""
        links += f" /First {number[inside[0]]} 0 R /Last {number[inside[-1]]} 0 R /Count {len(inside)}" if inside else ""
        add(f"<< /Title ({title}) /Parent {number[parent] if parent is not None else outline} 0 R{links} "
            f"/Dest [{first_page + 2 * (at - 1)} 0 R /Fit] >>")
    out, offsets = b"%PDF-1.4\n", []
    for n, data in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{n} 0 obj\n{data}\nendobj\n".encode("latin-1")
    table = "".join(f"{o:010d} 00000 n \n" for o in offsets)
    return out + (f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n{table}trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\n"
                  f"startxref\n{len(out)}\n%%EOF\n").encode()


def png(shade):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    rows = (b"\x00" + bytes([shade]) * 40) * 60
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 40, 60, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def comic():
    info = ('<?xml version="1.0"?>\n<ComicInfo><Series>Harbour</Series><Pages><Page Image="0" Type="FrontCover"/>'
            '<Page Image="1" Bookmark="The Bell"/><Page Image="3" Bookmark="The Tern"/><Page Image="90" Bookmark="Past the end"/></Pages></ComicInfo>')
    return archive([(f"{i:02d}.png", png(40 * i)) for i in range(1, 6)] + [("ComicInfo.xml", info)])


def files():
    names = [("a1.xhtml", "One"), ("a2.xhtml", "Two"), ("a3.xhtml", "Three"), ("a4.xhtml", "Four")]
    return {
        "harbour-nav.epub": book(HARBOUR, nav=nav_page(HARBOUR_NAV)),
        "harbour-ncx.epub": book(HARBOUR, ncx=harbour_ncx("../"), ncx_at="toc/toc.ncx"),
        "harbour-both.epub": book(HARBOUR, nav=nav_page(""), ncx=harbour_ncx("")),
        "plain.epub": book(HARBOUR),
        "all-chapter.epub": book(simple(names), nav=nav_page(links([(n, "Chapter") for n, _ in names]))),
        "file-names.epub": book(simple(names), nav=nav_page(links(
            [("a1.xhtml", "a1"), ("a2.xhtml", "a2.xhtml"), ("a3.xhtml", "Preface"), ("a4.xhtml", "1984")]))),
        "hostile.epub": hostile(),
        "nested.fb2": nested_fb2(),
        "nested.pdf": nested_pdf(),
        "bookmarks.cbz": comic(),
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
        sys.exit("Contents fixtures differ: " + ", ".join(bad) + ". Run python3 -I tests/fixtures/contents.py.")
    print(f"{len(files())} contents fixtures {'match' if check else 'written'}")


if __name__ == "__main__":
    main()
