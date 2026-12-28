"""A reader gives a book a cover from a picture of their own, in the browser.

    python3 tests/integration/flutter_own_cover.py

Chromium and WebKit open pictures in different ways. WebKit once turned a phone's 48-megapixel photo into a black cover
and kept it, so this looks at the colours the server got. Every picture here is made on the spot: dark blue at its top
and orange at its bottom.
"""
import struct
import zlib

from browser import expect, sync_playwright
from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS

TOP, FOOT = (0, 0, 128), (255, 165, 0)
LONGEST, WIDEST = 1600, 1200
NEAR = 24
COVER = 126, 280
PHOTO = """async ([width, height, top, foot]) => {
    const canvas = new OffscreenCanvas(width, height), brush = canvas.getContext('2d');
    brush.fillStyle = `rgb(${top})`; brush.fillRect(0, 0, width / 2, height);
    brush.fillStyle = `rgb(${foot})`; brush.fillRect(width / 2, 0, width / 2, height);
    const photo = await canvas.convertToBlob({type: 'image/jpeg', quality: .8});
    return Array.from(new Uint8Array(await photo.arrayBuffer()));
}"""
KEPT = """async path => {
    const picture = await createImageBitmap(await (await fetch(path, {cache: 'no-store'})).blob());
    const canvas = new OffscreenCanvas(picture.width, picture.height), brush = canvas.getContext('2d');
    brush.drawImage(picture, 0, 0);
    const at = part => Array.from(brush.getImageData(picture.width / 2, Math.floor(picture.height * part), 1, 1).data).slice(0, 3);
    return {width: picture.width, height: picture.height, top: at(.1), foot: at(.9)};
}"""


def png(width, height, *, told=None):
    """A picture of two colours. [told] is the size it claims, for one too large to make."""
    def part(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    rows = b"".join((b"\0" + bytes([shade]) * width) * (height // 2) for shade in (0, 1))
    return (b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", *(told or (width, height)), 8, 3, 0, 0, 0))
            + part(b"PLTE", bytes(TOP + FOOT)) + part(b"IDAT", zlib.compress(rows, 1)) + part(b"IEND", b""))


def turned(jpeg):
    """The JPEG a camera held upright writes: it lies on its side and asks to be turned (EXIF orientation 6)."""
    exif = b"Exif\0\0MM\0*\0\0\0\x08" + struct.pack(">HHHIHHI", 1, 0x0112, 3, 1, 6, 0, 0)
    return jpeg[:2] + b"\xff\xe1" + struct.pack(">H", len(exif) + 2) + exif + jpeg[2:]


def near(seen, wanted):
    return all(abs(a - b) <= NEAR for a, b in zip(seen, wanted, strict=True))


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")
        click(page, WORDS.clientCloseBook)
        page.goto(wp.origin + "/reader/#/library")
        expect(button(page, "The Lantern")).to_be_visible()
        page.wait_for_timeout(1500)
        page.mouse.click(*COVER, button="right")
        click(page, WORDS.readerAboutBook)
        page.wait_for_timeout(1000)
        click(page, WORDS.clientBookActions)
        click(page, WORDS.addingDetails)
        refused = page.get_by_text(WORDS.libraryPictureRefused, exact=True).first

        def choose(name, data):
            click(page, WORDS.addingCoverChange)
            with page.expect_file_chooser() as asked:
                click(page, WORDS.libraryChoosePicture)
            asked.value.set_files(dict(name=name, mimeType="application/octet-stream", buffer=data))

        def keeps(name, data, shape):
            choose(name, data)
            keep = button(page, WORDS.addingCoverKeep)
            expect(keep).to_be_visible(timeout=30000)
            with page.expect_response(lambda reply: reply.request.method == "PUT" and "cover" in reply.url) as saved:
                keep.click()
            assert saved.value.ok, f"{name}: the server answered {saved.value.status}"
            page.wait_for_timeout(1000)
            kept = page.evaluate(KEPT, f"/api/v2/books/{book}/cover")
            assert (kept["width"], kept["height"]) == shape, f"{name}: {kept}"
            assert near(kept["top"], TOP) and near(kept["foot"], FOOT), f"{name} lost its colours: {kept}"

        def refuses(name, data):
            choose(name, data)
            expect(refused).to_be_visible(timeout=30000)
            expect(button(page, WORDS.addingCoverKeep)).to_have_count(0)
            page.keyboard.press("Escape")
            expect(refused).to_have_count(0)

        keeps("small.png", png(400, 600), (400, 600))
        keeps("phone.png", png(8064, 6048), (WIDEST, 900))
        photo = bytes(page.evaluate(PHOTO, [3000, 2000, TOP, FOOT]))
        keeps("upright.jpg", turned(photo), (1067, LONGEST))
        refuses("words.jpg", b"This is no picture. " * 400)
        refuses("vast.png", png(400, 600, told=(16000, 12000)))
        assert not errors, errors
        print(engine.name, f"{width}x{height}: three pictures became the cover, two files were refused", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 1194, 834)
