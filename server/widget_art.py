"""Prepare dashboard book covers and retain the progress ring for older clients."""
from base64 import b64encode
from functools import lru_cache
from math import atan2, hypot, tau
from io import BytesIO
from pathlib import Path
import zipfile
import xml.etree.ElementTree as ET
from reader_epub import cover_paths, MAX_COVER
from struct import pack
from zlib import compress, crc32

SIZE = 100
MARK_WIDTH, MARK_HEIGHT = 62, 44


def png_chunk(kind, data):
    return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind + data))


@lru_cache(maxsize=101)
def progress_ring(percent):
    mark = Path(__file__).with_name("widget-book.gray").read_bytes()
    rows = bytearray()
    for y in range(SIZE):
        rows.append(0)  # PNG scanline filter: none.
        for x in range(SIZE):
            dx, dy = x + 0.5 - SIZE / 2, y + 0.5 - SIZE / 2
            mark_x, mark_y = x - (SIZE - MARK_WIDTH) // 2, y - (SIZE - MARK_HEIGHT) // 2
            if 0 <= mark_x < MARK_WIDTH and 0 <= mark_y < MARK_HEIGHT:
                rows.append(mark[mark_y * MARK_WIDTH + mark_x])
                continue
            angle = (atan2(dx, -dy) % tau) / tau
            lit = angle < percent / 100
            stroke = 2.8 if lit else 1.5
            edge = max(0, min(1, stroke + 0.5 - abs(hypot(dx, dy) - 45.5)))
            rows.append(round(edge * (255 if lit else 72)))
    png = (b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", pack(">IIBBBBB", SIZE, SIZE, 8, 0, 0, 0, 0))
           + png_chunk(b"IDAT", compress(rows)) + png_chunk(b"IEND", b""))
    return b64encode(png).decode("ascii")

# Valid image binding that clears any previous edition when artwork is absent.
EMPTY_COVER = b64encode(b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0))
                        + png_chunk(b"IDAT", compress(b"\0\0")) + png_chunk(b"IEND", b"")).decode("ascii")


def cover_payload(raw):
    if not raw or len(raw) > MAX_COVER:
        return None
    try:
        from PIL import Image, ImageOps
    except ImportError:
        # The Even widget host natively decodes and fits these formats.
        supported = raw.startswith((b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n", b"GIF87a", b"GIF89a"))
        return raw if len(raw) <= 160_000 and (supported or (raw[:4] == b"RIFF" and raw[8:12] == b"WEBP")) else None
    try:
        with Image.open(BytesIO(raw)) as cover:
            if cover.width * cover.height > 32_000_000:
                return None
            cover = ImageOps.exif_transpose(cover).convert("RGBA")
            cover.thumbnail((68, 100), Image.Resampling.LANCZOS)
            tile = Image.new("L", (68, 100))
            tile.paste(cover.convert("L"), ((68 - cover.width) // 2, (100 - cover.height) // 2), cover.getchannel("A"))
            output = BytesIO()
            tile.save(output, format="PNG")
            return output.getvalue()
    except (OSError, ValueError, Image.DecompressionBombError):
        return None


def embedded_jacket(epub):
    try:
        with zipfile.ZipFile(BytesIO(epub)) as source:
            for path in sorted(cover_paths(source)):
                if path in source.namelist() and source.getinfo(path).file_size <= MAX_COVER:
                    cover = cover_payload(source.read(path))
                    if cover:
                        return cover
    except (OSError, KeyError, ValueError, ET.ParseError, zipfile.BadZipFile):
        pass
    return None
