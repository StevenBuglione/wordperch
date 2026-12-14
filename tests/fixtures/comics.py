"""Write WordPerch's synthetic comic fixtures (#125): a CBZ, a CB7 and a right-to-left CBR.

    python3 -I tests/fixtures/comics.py           # rewrite tests/fixtures/comics/*
    python3 -I tests/fixtures/comics.py --check   # fail if the committed files differ from what this writes

Every page is drawn here from flat shapes: panels, a large page number and an arrow pointing the way the pages
are read. There is no real comic art or text. The archives are written by hand with stored (uncompressed)
entries and no dates, so every byte is fixed and no archiving program is needed. Like the rest of this
directory, the pages are CC0.
"""
import colorsys
import io
import json
import struct
import sys
import zipfile
import zlib
from pathlib import Path

HERE = Path(__file__).parent
SPEC = json.loads((HERE / "comics.json").read_text(encoding="utf-8"))
OUT = HERE / "comics"

PAGE_W, PAGE_H = 480, 720

# Seven-segment digits: segments a b c d e f g.
SEGMENTS = {
    "0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc",
    "5": "afgcd", "6": "afgedc", "7": "abc", "8": "abcdefg", "9": "abcdfg",
}


def rgb(hue, saturation, value):
    r, g, b = colorsys.hsv_to_rgb((hue % 360) / 360, saturation, value)
    return int(r * 255), int(g * 255), int(b * 255)


class Canvas:
    def __init__(self, width, height, color):
        self.width, self.height = width, height
        self.pixels = bytearray(bytes(color) * (width * height))

    def rect(self, x, y, w, h, color):
        x0, y0 = max(0, x), max(0, y)
        x1, y1 = min(self.width, x + w), min(self.height, y + h)
        if x1 <= x0 or y1 <= y0:
            return
        row = bytes(color) * (x1 - x0)
        for yy in range(y0, y1):
            start = (yy * self.width + x0) * 3
            self.pixels[start:start + len(row)] = row

    def frame(self, x, y, w, h, thickness, color):
        self.rect(x, y, w, thickness, color)
        self.rect(x, y + h - thickness, w, thickness, color)
        self.rect(x, y, thickness, h, color)
        self.rect(x + w - thickness, y, thickness, h, color)

    def digit(self, ch, x, y, size, color):
        t = max(4, size // 6)
        w, h = size, size * 2
        parts = {
            "a": (x, y, w, t), "d": (x, y + h - t, w, t), "g": (x, y + (h - t) // 2, w, t),
            "f": (x, y, t, h // 2), "b": (x + w - t, y, t, h // 2),
            "e": (x, y + h // 2, t, h // 2), "c": (x + w - t, y + h // 2, t, h // 2),
        }
        for s in SEGMENTS[ch]:
            self.rect(*parts[s], color)

    def number(self, text, cx, cy, size, color):
        gap = size // 3
        total = len(text) * size + (len(text) - 1) * gap
        x = cx - total // 2
        for ch in text:
            self.digit(ch, x, cy - size, size, color)
            x += size + gap

    def arrow(self, cx, cy, size, rtl, color):
        """A solid triangle pointing the way the pages turn."""
        for i in range(size):
            half = (size - i) // 2
            x = cx + (size // 2 - i if rtl else i - size // 2)
            self.rect(x, cy - half, 1, half * 2 + 1, color)

    def png(self):
        raw = bytearray()
        stride = self.width * 3
        for y in range(self.height):
            raw.append(0)
            raw += self.pixels[y * stride:(y + 1) * stride]

        def chunk(kind, data):
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

        return (b"\x89PNG\r\n\x1a\n"
                + chunk(b"IHDR", struct.pack(">IIBBBBB", self.width, self.height, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
                + chunk(b"IEND", b""))


def draw_page(comic, index, page):
    hue, rtl = comic["hue"], comic.get("rtl", False)
    ink, paper = (24, 24, 32), (250, 248, 242)
    width = PAGE_W * 2 if page.get("spread") else PAGE_W
    c = Canvas(width, PAGE_H, paper)
    label = str(index + 1)
    if page.get("cover"):
        c.rect(0, 0, width, PAGE_H, rgb(hue, 0.55, 0.85))
        c.rect(0, PAGE_H * 2 // 3, width, PAGE_H // 3, rgb(hue + 30, 0.65, 0.45))
        c.rect(40, 60, width - 80, 90, paper)
        c.number(comic["info"]["Number"], width // 2, 450, 90, paper)
        c.arrow(width - 70 if not rtl else 70, PAGE_H - 60, 48, rtl, paper)
        return c.png()
    margin, gutter = 24, 16
    inner_w, inner_h = width - 2 * margin, PAGE_H - 2 * margin - 70
    if page.get("spread"):
        c.rect(margin, margin, inner_w, inner_h, rgb(hue + 180, 0.35, 0.95))
        c.frame(margin, margin, inner_w, inner_h, 6, ink)
        for i in range(5):
            c.rect(margin + 60 + i * (inner_w - 120) // 5, margin + inner_h // 2 - 40 + (i % 2) * 60, 80, 80, rgb(hue + i * 40, 0.6, 0.8))
    else:
        rows = page["panels"]
        panel_h = (inner_h - (rows - 1) * gutter) // rows
        for r in range(rows):
            y = margin + r * (panel_h + gutter)
            split = r % 2 == 1 and rows > 1
            widths = [(inner_w - gutter) // 3, inner_w - gutter - (inner_w - gutter) // 3] if split else [inner_w]
            if split and rtl:
                widths.reverse()
            x = margin
            for j, w in enumerate(widths):
                c.rect(x, y, w, panel_h, rgb(hue + 25 * (r + j), 0.18, 0.97))
                c.frame(x, y, w, panel_h, 5, ink)
                x += w + gutter
    # A digit runs from its centre line one size up and one down: this keeps the number on the page.
    c.number(label, width // 2, PAGE_H - 46, 22, ink)
    c.arrow(width - 50 if not rtl else 50, PAGE_H - 42, 28, rtl, rgb(hue, 0.7, 0.6))
    return c.png()


def comic_info(info):
    fields = "".join(f"  <{k}>{v}</{k}>\n" for k, v in info.items())
    return f'<?xml version="1.0" encoding="utf-8"?>\n<ComicInfo>\n{fields}</ComicInfo>\n'.encode()


def entries(comic):
    # Stored in plain name order (page10 before page2), so a reader must put them in natural order itself.
    pages = sorted(((page["name"], draw_page(comic, i, page)) for i, page in enumerate(comic["pages"])), key=lambda e: e[0])
    out = [("ComicInfo.xml", comic_info(comic["info"]))] + pages
    for name in comic["extra"]:
        out.append((name, b"Not a page.\n"))
    return out


def write_zip(files):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_STORED) as z:
        for name, data in files:
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.external_attr = 0o644 << 16
            z.writestr(info, data)
    return buffer.getvalue()


def write_rar(files):
    """A RAR 4 archive with stored entries: marker, archive header, one header and its bytes per file, end."""

    def block(kind, flags, body, extra=b""):
        head = struct.pack("<BHH", kind, flags, 7 + len(body)) + body
        return struct.pack("<H", zlib.crc32(head) & 0xFFFF) + head + extra

    out = b"Rar!\x1a\x07\x00" + block(0x73, 0, struct.pack("<HI", 0, 0))
    for name, data in files:
        encoded = name.replace("/", "\\").encode("ascii")
        body = struct.pack("<IIBIIBBHI", len(data), len(data), 0, zlib.crc32(data) & 0xFFFFFFFF,
                           0x00210000, 20, 0x30, len(encoded), 0x20) + encoded
        out += block(0x74, 0x8000, body, data)
    return out + block(0x7B, 0x4000, b"")


def number(value):
    """A 7z NUMBER: a first byte whose leading ones count the little-endian bytes after it."""
    for extra in range(8):
        if value < (1 << (7 * (extra + 1))):
            high = value >> (8 * extra)
            mask = (0xFF << (8 - extra)) & 0xFF
            return bytes([mask | high]) + value.to_bytes(8, "little")[:extra]
    return b"\xff" + value.to_bytes(8, "little")


def write_7z(files):
    """A 7z archive: each file its own folder with the Copy coder, and a plain (uncompressed) header."""
    packed = b"".join(data for _, data in files)
    n = len(files)
    header = b"\x01\x04"
    header += b"\x06" + number(0) + number(n) + b"\x09" + b"".join(number(len(d)) for _, d in files) + b"\x00"
    header += b"\x07\x0b" + number(n) + b"\x00" + b"\x01\x01\x00" * n
    header += b"\x0c" + b"".join(number(len(d)) for _, d in files) + b"\x00"
    header += b"\x08\x0a\x01" + b"".join(struct.pack("<I", zlib.crc32(d) & 0xFFFFFFFF) for _, d in files) + b"\x00"
    header += b"\x00"
    names = b"\x00" + b"".join(name.encode("utf-16-le") + b"\x00\x00" for name, _ in files)
    header += b"\x05" + number(n) + b"\x11" + number(len(names)) + names + b"\x00"
    header += b"\x00"
    start = struct.pack("<QQI", len(packed), len(header), zlib.crc32(header) & 0xFFFFFFFF)
    return b"7z\xbc\xaf\x27\x1c\x00\x04" + struct.pack("<I", zlib.crc32(start) & 0xFFFFFFFF) + start + packed + header


WRITERS = {"zip": write_zip, "7z": write_7z, "rar": write_rar}


def build():
    return {c["file"]: WRITERS[c["archive"]](entries(c)) for c in SPEC["comics"]}


def main():
    built = build()
    if "--check" in sys.argv:
        stale = [name for name, data in built.items() if not (OUT / name).is_file() or (OUT / name).read_bytes() != data]
        if stale:
            sys.exit("Comic fixtures differ from comics.py: " + ", ".join(stale))
        print(f"{len(built)} comic fixtures match")
        return
    OUT.mkdir(exist_ok=True)
    for name, data in built.items():
        (OUT / name).write_bytes(data)
        print(f"{name}: {len(data)} bytes")


if __name__ == "__main__":
    main()
