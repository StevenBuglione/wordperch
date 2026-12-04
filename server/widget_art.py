"""Render the dashboard's progress ring around the FlowRead bookmark artwork."""
from base64 import b64encode
from functools import lru_cache
from math import atan2, hypot, tau
from pathlib import Path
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
