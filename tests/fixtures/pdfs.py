"""Write WordPerch's synthetic PDF fixtures (#124): a text PDF with an outline and an image-only "scanned" PDF,
and the corpus in pdf/corpus/ that compares `wp-pdf-text-2` with the recorded `wp-pdf-text-1` text (#266): columns,
indents and lists, hyphenation, ligatures, right-to-left text, rotated pages and text, and a scan with an outline.

    python3 -I tests/fixtures/pdfs.py           # rewrite tests/fixtures/pdf/*.pdf and pdf/corpus/*.pdf
    python3 -I tests/fixtures/pdfs.py --check   # fail if the committed files differ from what this writes

The PDFs are written by hand with no library, so every byte is fixed: no dates, no IDs, no compression
choices left to a tool. The prose is original and, like the rest of this directory, CC0.
"""
import hashlib
import json
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).parent
SPEC = json.loads((HERE / "pdf.json").read_text(encoding="utf-8"))
OUT = HERE / "pdf"

WIDTH, HEIGHT = 612, 792
LEFT, TOP, LEADING, PARAGRAPH_GAP, LINE_CHARS = 72, 720, 16, 12, 72


def escape(text):
    return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


class Writer:
    """Numbered objects, then a cross-reference table with each object's byte offset."""

    def __init__(self):
        self.objects = []

    def reserve(self):
        self.objects.append(None)
        return len(self.objects)

    def put(self, number, body):
        self.objects[number - 1] = body if isinstance(body, bytes) else body.encode("latin-1")

    def add(self, body):
        number = self.reserve()
        self.put(number, body)
        return number

    def stream(self, data, extra=""):
        return self.add(f"<< /Length {len(data)}{extra} >>\nstream\n".encode("latin-1") + data + b"\nendstream")

    def bytes(self, root, info, trailer=""):
        out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        offsets = []
        for number, body in enumerate(self.objects, start=1):
            offsets.append(len(out))
            out += f"{number} 0 obj\n".encode("latin-1") + body + b"\nendobj\n"
        xref = len(out)
        out += f"xref\n0 {len(self.objects) + 1}\n0000000000 65535 f \n".encode("latin-1")
        for offset in offsets:
            out += f"{offset:010d} 00000 n \n".encode("latin-1")
        out += f"trailer\n<< /Size {len(self.objects) + 1} /Root {root} 0 R /Info {info} 0 R{trailer} >>\nstartxref\n{xref}\n%%EOF\n".encode("latin-1")
        return bytes(out)


def wrap(paragraph, chars=LINE_CHARS):
    """Lines of at most `chars` characters. A word written as "light|house" is split there with a hyphen."""
    lines, line = [], ""
    for word in paragraph.split(" "):
        if "|" in word:
            head, tail = word.split("|", 1)
            lines.append((line + " " + head if line else head) + "-")
            line = tail
            continue
        candidate = line + " " + word if line else word
        if len(candidate) > chars and line:
            lines.append(line)
            line = word
        else:
            line = candidate
    if line:
        lines.append(line)
    return lines


def page_content(page):
    ops, y = [], TOP
    for block in page["blocks"]:
        size = 18 if block.get("heading") else 12
        for line in wrap(block["text"]):
            ops.append(f"BT /F1 {size} Tf {LEFT} {y} Td ({escape(line)}) Tj ET")
            y -= LEADING + (6 if size == 18 else 0)
        y -= PARAGRAPH_GAP
    if page.get("number"):
        ops.append(f"BT /F1 10 Tf {WIDTH // 2} 40 Td ({page['number']}) Tj ET")
    return "\n".join(ops).encode("latin-1")


def text_pdf():
    w = Writer()
    catalog, pages, outlines = w.reserve(), w.reserve(), w.reserve()
    font = w.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    kids = []
    for page in SPEC["text"]["pages"]:
        content = w.stream(page_content(page))
        kids.append(w.add(f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] "
                          f"/Resources << /Font << /F1 {font} 0 R >> >> /Contents {content} 0 R >>"))
    w.put(pages, f"<< /Type /Pages /Kids [{' '.join(f'{k} 0 R' for k in kids)}] /Count {len(kids)} >>")
    items = SPEC["text"]["outline"]
    numbers = [w.reserve() for _ in items]
    for i, (number, item) in enumerate(zip(numbers, items)):
        links = "".join([f" /Prev {numbers[i - 1]} 0 R" if i > 0 else "", f" /Next {numbers[i + 1]} 0 R" if i + 1 < len(numbers) else ""])
        w.put(number, f"<< /Title ({escape(item['title'])}) /Parent {outlines} 0 R{links} "
                      f"/Dest [{kids[item['page'] - 1]} 0 R /XYZ null null null] >>")
    w.put(outlines, f"<< /Type /Outlines /First {numbers[0]} 0 R /Last {numbers[-1]} 0 R /Count {len(numbers)} >>")
    w.put(catalog, f"<< /Type /Catalog /Pages {pages} 0 R /Outlines {outlines} 0 R /Lang (en) >>")
    info = w.add(f"<< /Title ({escape(SPEC['text']['title'])}) /Author ({escape(SPEC['text']['author'])}) >>")
    return w.bytes(catalog, info)


def scanned_pdf():
    """Pages that are only pictures, as a scanner makes them: no font and no text operators."""
    w = Writer()
    catalog, pages = w.reserve(), w.reserve()
    side = 64
    kids = []
    for index in range(SPEC["scanned"]["pages"]):
        # A grey page with dark bands where lines of print would be.
        rows = b"".join((b"\x30" if (y // 4) % 3 == (index % 3) else b"\xe8") * side for y in range(side))
        image = w.stream(zlib.compress(rows, 9), f" /Type /XObject /Subtype /Image /Width {side} /Height {side} "
                                                  "/ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode")
        content = w.stream(f"q {WIDTH - 144} 0 0 {HEIGHT - 144} 72 72 cm /Im1 Do Q".encode("latin-1"))
        kids.append(w.add(f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] "
                          f"/Resources << /XObject << /Im1 {image} 0 R >> >> /Contents {content} 0 R >>"))
    w.put(pages, f"<< /Type /Pages /Kids [{' '.join(f'{k} 0 R' for k in kids)}] /Count {len(kids)} >>")
    w.put(catalog, f"<< /Type /Catalog /Pages {pages} 0 R >>")
    info = w.add(f"<< /Title ({escape(SPEC['scanned']['title'])}) >>")
    return w.bytes(catalog, info)


def to_unicode(pairs):
    """A ToUnicode CMap mapping one-byte codes to text (several characters for a ligature)."""
    lines = "\n".join(f"<{code:02X}> <{''.join(f'{ord(c):04X}' for c in text)}>" for code, text in pairs)
    return (f"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n"
            f"/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n"
            f"/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n{len(pairs)} beginbfchar\n{lines}\n"
            f"endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend").encode("latin-1")


# Hebrew drawn with Helvetica's capitals: the ToUnicode map says which letter each one is.
HEBREW = {chr(0x5D0 + i): chr(ord("A") + i) for i in range(26)} | {"\u05ea": "a"}


def hebrew_visual(line):
    """A right-to-left line as it is drawn, left to right: reversed, each letter as the capital standing for it."""
    return "".join(HEBREW.get(c, c) for c in reversed(line))


def fonts(w):
    standard = "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>"
    ligatures = w.stream(to_unicode([(0x80, "fi")]))
    hebrew = w.stream(to_unicode([(ord(code), letter) for letter, code in HEBREW.items()]))
    return {
        "F1": w.add(standard.format("Helvetica")),
        "F2": w.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding "
                    f"/Differences [128 /fi /fl] >> /ToUnicode {ligatures} 0 R >>"),
        "F3": w.add(f"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding /ToUnicode {hebrew} 0 R >>"),
        "F4": w.add(standard.format("Times-Roman")),
    }


def text_ops(lines):
    """`(font, size, x, y, text)` lines; a 6-tuple adds a text matrix's a b c d for turned text."""
    ops = []
    for line in lines:
        font, size, x, y, text = line[:5]
        place = f"{' '.join(map(str, line[5]))} {x} {y} Tm" if len(line) > 5 else f"{x} {y} Td"
        ops.append(f"BT /{font} {size} Tf {place} ({escape(text)}) Tj ET")
    return "\n".join(ops).encode("latin-1")


def document(pages, title, outline=(), lang="en", encrypt=False):
    """Pages of `{"lines": [...], "box": [...], "crop": [...], "rotate": n, "image": True}` with a flat outline of
    `(title, page, via)`, `via` "dest" or "action"."""
    w = Writer()
    catalog, parent = w.reserve(), w.reserve()
    font_refs = fonts(w)
    font_dict = " ".join(f"/{name} {ref} 0 R" for name, ref in font_refs.items())
    kids = []
    for index, page in enumerate(pages):
        box = page.get("box", [0, 0, WIDTH, HEIGHT])
        resources = f"/Font << {font_dict} >>"
        ops = text_ops(page.get("lines", []))
        if page.get("image"):
            rows = b"".join((b"\x30" if (y // 4) % 3 == (index % 3) else b"\xe8") * 64 for y in range(64))
            image = w.stream(zlib.compress(rows, 9), " /Type /XObject /Subtype /Image /Width 64 /Height 64 "
                                                     "/ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode")
            resources += f" /XObject << /Im1 {image} 0 R >>"
            ops = f"q {box[2] - 144} 0 0 {box[3] - 144} 72 72 cm /Im1 Do Q\n".encode("latin-1") + ops
        content = w.stream(ops)
        extra = "".join([f" /CropBox [{' '.join(map(str, page['crop']))}]" if "crop" in page else "",
                         f" /Rotate {page['rotate']}" if "rotate" in page else ""])
        kids.append(w.add(f"<< /Type /Page /Parent {parent} 0 R /MediaBox [{' '.join(map(str, box))}]{extra} "
                          f"/Resources << {resources} >> /Contents {content} 0 R >>"))
    w.put(parent, f"<< /Type /Pages /Kids [{' '.join(f'{k} 0 R' for k in kids)}] /Count {len(kids)} >>")
    outlines = ""
    if outline:
        root = w.reserve()
        numbers = [w.reserve() for _ in outline]
        for i, (number, (name, page, via)) in enumerate(zip(numbers, outline)):
            links = "".join([f" /Prev {numbers[i - 1]} 0 R" if i > 0 else "", f" /Next {numbers[i + 1]} 0 R" if i + 1 < len(numbers) else ""])
            target = f"[{kids[page - 1]} 0 R /Fit]"
            goto = f"/Dest {target}" if via == "dest" else f"/A << /S /GoTo /D {target} >>"
            w.put(number, f"<< /Title ({escape(name)}) /Parent {root} 0 R{links} {goto} >>")
        w.put(root, f"<< /Type /Outlines /First {numbers[0]} 0 R /Last {numbers[-1]} 0 R /Count {len(numbers)} >>")
        outlines = f" /Outlines {root} 0 R"
    w.put(catalog, f"<< /Type /Catalog /Pages {parent} 0 R{outlines} /Lang ({lang}) >>")
    info = w.add(f"<< /Title ({escape(title)}) /Author (WordPerch Fixtures) >>")
    trailer = ""
    if encrypt:
        # The standard security handler with a user password: these O and U values match no password at all, so
        # no reader opens it, as with a book whose password nobody gave WordPerch.
        key = w.add(f"<< /Filter /Standard /V 1 /R 2 /O <{'4f' * 32}> /U <{'55' * 32}> /P -4 >>")
        trailer = f" /Encrypt {key} 0 R /ID [<{'00' * 16}> <{'00' * 16}>]"
    return w.bytes(catalog, info, trailer)


def flow(paragraphs, x=LEFT, top=TOP, chars=LINE_CHARS, font="F1", size=12, gap=PARAGRAPH_GAP, indent=0):
    """Paragraphs set as lines from `top` down: a gap between paragraphs, or a first-line indent instead."""
    lines, y = [], top
    for paragraph in paragraphs:
        for i, line in enumerate(wrap(paragraph, chars)):
            lines.append((font, size, x + (indent if i == 0 else 0), y, line))
            y -= LEADING
        y -= gap
    return lines


COLUMNS = [
    "The ferry left at six whether or not anyone was on it. The pilot said a boat that waited for people would "
    "soon wait for the weather too, and then it would never leave at all.",
    "On the far shore the market opened when the ferry's horn sounded across the water, two short notes and "
    "a long one, and closed when the last crate of pears was gone.",
    "Children counted the gulls that followed the wake. Nobody agreed on the number, which was the point of "
    "counting them, and the argument lasted the whole crossing.",
    "In fog the pilot steered by the bell on the breakwater. He said he could hear the difference between the "
    "bell and its echo, though nobody else ever could.",
]

INDENTS = [
    "The tower kept three rules. The first was that the lamp was lit before the bell was rung, so that anyone "
    "who heard the bell could look up and find the light.",
    "The second rule was that the keeper wrote the weather in the log every hour, even when the weather was "
    "the same as the hour before, because sameness was also news.",
    "The third rule was never written down, and every keeper learned it the same way, on the first night "
    "alone, when the wind found the gap under the door.",
]

LIST = ["1. Trim the wick before dusk.", "2. Wind the clock at the change of tide.", "3. Ring the bell in fog.",
        "4. Write the log every hour."]

HYPHENS = [
    "The harbor master kept a well|known chart of the shoals, drawn by her grandfather in an ink that had "
    "turned brown, and she corrected it every spring with a sharp pencil.",
    "Sailors from the Anglo|Saxon coast called the shoals the Teeth. Older charts from the 1990|era surveys "
    "showed them further out, which nobody believed any more.",
    "She marked a sand|bar that moved each winter and a channel that silted over, and she wrote the depths in "
    "fathoms because feet had never seemed serious enough for the sea.",
]

LIGATURES = [
    "The \x80sh market \x81oated on old barges, and the \x80rst stall to open sold \x81our cakes to the \x80shermen.",
    "A \x81ock of terns \x80lled the sky over the \x80eld of masts, and the of\x80ce clerk \x81ed indoors.",
    "Every \x80fth morning the \x81agpole on the quay \x81ew the signal for a \x80ne, calm sea.",
]

RTL = ["\u05d4\u05d9\u05dd \u05e2\u05dc\u05d4 \u05dc\u05d0\u05d8", "\u05d4\u05e9\u05e2\u05d5\u05df \u05e2\u05de\u05d3 \u05d1\u05dc\u05d9\u05dc\u05d4",
       "\u05d4\u05e9\u05d5\u05de\u05e8\u05ea \u05db\u05ea\u05d1\u05d4 \u05d1\u05d9\u05d5\u05de\u05df"]


def corpus():
    footer = lambda n: [("F1", 10, WIDTH // 2, 40, str(n))]
    left = flow(COLUMNS[:2], chars=36)
    right = flow(COLUMNS[2:], x=324, chars=36)
    columns = document([{"lines": left + right + footer(1)}, {"lines": flow(COLUMNS[::-1], chars=36) + footer(2)}],
                       "Ferry Columns", outline=[("The Ferry", 1, "dest"), ("Reversed", 2, "dest")])
    rules = [("F4", 18, LEFT, TOP, "Rules of the Tower")] + flow(INDENTS, top=TOP - 30, font="F4", gap=0, indent=24)
    lists = [("F1", 12, LEFT, TOP - 16 * i, item) for i, item in enumerate(LIST)]
    lists += [("F1", 12, LEFT, TOP - 100, "A footnote marker follows this word"), ("F1", 7, 268, TOP - 96, "1")]
    indents = document([{"lines": rules + [("F1", 10, WIDTH // 2, 40, "Page 1 of 2")]},
                        {"lines": lists + [("F1", 10, WIDTH // 2, 40, "Page 2 of 2")]}],
                       "Tower Rules", outline=[(" Rules\tof  the\nTower ", 1, "action"), ("Lists", 2, "dest")])
    hyphens = document([{"lines": flow(HYPHENS[:2]) + footer("ix")}, {"lines": flow(HYPHENS[2:]) + footer("x")}],
                       "Harbor Chart")
    ligatures = document([{"lines": flow(LIGATURES, font="F2") + footer(1)}], "Fish Market")
    rtl_lines = [("F3", 14, LEFT, TOP - 20 * i, hebrew_visual(line)) for i, line in enumerate(RTL)]
    rtl = document([{"lines": rtl_lines + flow(COLUMNS[:1], top=TOP - 80)}], "Night Watch", lang="he")
    turned = [("F1", 12, 300 + 16 * i, 100, line, (0, 1, -1, 0)) for i, line in enumerate(wrap(COLUMNS[1], 50))]
    rotated = document([{"lines": flow(COLUMNS[:1]), "rotate": 90},
                        {"lines": turned},
                        {"lines": flow(COLUMNS[2:3], x=72, top=520), "box": [0, 0, 792, 612], "crop": [36, 36, 756, 576]},
                        {"lines": flow(COLUMNS[3:]), "rotate": 270}],
                       "Turned Pages")
    plates = document([{"image": True}, {"image": True}, {"image": True}], "Harbor Plates",
                      outline=[("Plate One: the northern breakwater and its bell", 1, "dest"),
                               ("Plate Two: the ferry slip at low water", 2, "dest")])
    locked = document([{"lines": flow(COLUMNS[:1])}], "Locked Log", encrypt=True)
    damaged = b"%PDF-1.7\n" + bytes(range(256)) * 4 + b"\n%%EOF\n"
    return {"encrypted.pdf": locked, "damaged.pdf": damaged, "columns.pdf": columns, "indents.pdf": indents, "hyphenation.pdf": hyphens, "ligatures.pdf": ligatures,
            "rtl.pdf": rtl, "rotated.pdf": rotated, "images.pdf": plates}


def main():
    files = {"text.pdf": text_pdf(), "scanned.pdf": scanned_pdf()} | {f"corpus/{n}": d for n, d in corpus().items()}
    if "--check" in sys.argv[1:]:
        stale = [name for name, data in files.items() if not (OUT / name).is_file() or (OUT / name).read_bytes() != data]
        if stale:
            sys.exit(f"Out of date: {', '.join(stale)}. Run python3 -I tests/fixtures/pdfs.py")
    else:
        (OUT / "corpus").mkdir(parents=True, exist_ok=True)
        for name, data in files.items():
            (OUT / name).write_bytes(data)
    for name, data in files.items():
        print(f"{name} {len(data)} bytes sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
