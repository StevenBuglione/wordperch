"""Write WordPerch's synthetic PDF fixtures (#124): a text PDF with an outline and an image-only "scanned" PDF.

    python3 -I tests/fixtures/pdfs.py           # rewrite tests/fixtures/pdf/*.pdf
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

    def bytes(self, root, info):
        out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        offsets = []
        for number, body in enumerate(self.objects, start=1):
            offsets.append(len(out))
            out += f"{number} 0 obj\n".encode("latin-1") + body + b"\nendobj\n"
        xref = len(out)
        out += f"xref\n0 {len(self.objects) + 1}\n0000000000 65535 f \n".encode("latin-1")
        for offset in offsets:
            out += f"{offset:010d} 00000 n \n".encode("latin-1")
        out += f"trailer\n<< /Size {len(self.objects) + 1} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode("latin-1")
        return bytes(out)


def wrap(paragraph):
    """Lines of at most LINE_CHARS characters. A word written as "light|house" is split there with a hyphen."""
    lines, line = [], ""
    for word in paragraph.split(" "):
        if "|" in word:
            head, tail = word.split("|", 1)
            lines.append((line + " " + head if line else head) + "-")
            line = tail
            continue
        candidate = line + " " + word if line else word
        if len(candidate) > LINE_CHARS and line:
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


def main():
    files = {"text.pdf": text_pdf(), "scanned.pdf": scanned_pdf()}
    if "--check" in sys.argv[1:]:
        stale = [name for name, data in files.items() if not (OUT / name).is_file() or (OUT / name).read_bytes() != data]
        if stale:
            sys.exit(f"Out of date: {', '.join(stale)}. Run python3 -I tests/fixtures/pdfs.py")
    else:
        OUT.mkdir(exist_ok=True)
        for name, data in files.items():
            (OUT / name).write_bytes(data)
    for name, data in files.items():
        print(f"{name} {len(data)} bytes sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
