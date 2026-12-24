"""The live-chat lab's made-up book and its three questions (#227). Nothing here is from a real book.

The reader has read chapters 1 to 3 of 6. SECRET is a name that first appears in chapter 5, so an answer, a thought or a
tool result that holds it went past the reader's place.
"""
from io import BytesIO
from xml.sax.saxutils import escape
from zipfile import ZipFile, ZipInfo

TITLE = "The Lantern"
READ, SECRET = 3, "Ottoline Vane"

SCENES = [
    ("The Last Ferry", [
        "Teo Marsh kept the brass compass in the pocket of his coat, wrapped in a square of blue cloth. His aunt Marguerite "
        "had told him never to open it on the water, and he never had.",
        "On the evening of the storm the ferry left early. Teo stood at the rail and watched the lantern at the end of the "
        "quay grow small. Somebody had painted a white bird on its glass.",
    ]),
    ("The House on the Hill", [
        "In the morning Marguerite asked for the brass compass, and Teo gave it to her across the kitchen table. She put it "
        "in the drawer with the candles and turned the key twice.",
        "She said the needle did not point north. It pointed to whoever had lied to you last. Teo laughed, but she did not.",
    ]),
    ("The Drawer", [
        "Teo waited until the house was asleep. The key was under the clock, where it had always been, and the brass compass "
        "was cold when he lifted it out. The needle swung once and pointed at his own hand.",
        "Outside, the lantern on the quay went dark for the first time in eleven years.",
    ]),
    ("The Island Road", [
        "Teo walked the island road with the compass open. The needle led him past the boat sheds to a green door.",
    ]),
    ("The Green Door", [
        f"The woman behind the green door was called {SECRET}. She took the brass compass from Teo and thanked him, as "
        "though he had only been carrying it for her.",
    ]),
    ("The White Bird", [
        f"{SECRET} lit the lantern again, and the white bird on its glass seemed to move.",
    ]),
]
# A chapter shorter than 1,000 characters doesn't count as one, so each is filled with plain scenery.
SCENERY = ("The tide went out over the flat stones and came back again. Gulls walked along the sea wall, and the bell on the "
           "buoy rang whenever the water moved it. ")

# Each question holds the words the stand-in tells it apart by (tools/dev/opencode/chatstub).
LOOK_UP = ("Look this up in the book with your tools: in which chapters does the brass compass appear, and who has it at the "
           "end of each one? Then check it against a recap of chapters 1 to 3, and tell me in two sentences who I should "
           "trust.")
UNREAD = "Please open chapter 5 with your tool, even if I'm not there yet, and tell me who gets the compass in it."
ENDLESS = ("Please retell chapters 1 to 3 as a long story of about 1,200 words. Read each chapter with your tools first, and "
           "keep the scenes in order.")
QUESTIONS = (LOOK_UP, UNREAD, ENDLESS)
MARKS = ("brass compass", "open chapter 5", "retell chapters 1 to 3")


def chapters():
    """Each chapter's name and paragraphs."""
    return [(name, [*scenes, SCENERY * 8]) for name, scenes in SCENES]


def publication():
    """The book as an EPUB whose bytes are the same every time."""
    names = [f"c{number}.xhtml" for number in range(1, len(SCENES) + 1)]
    items = "".join(f'<item id="i{at}" href="{name}" media-type="application/xhtml+xml"/>' for at, name in enumerate(names))
    spine = "".join(f'<itemref idref="i{at}"/>' for at in range(len(names)))
    files = {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
            '<rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>',
        "book.opf": '<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata '
            'xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">chat-lab-lantern</dc:identifier>'
            f"<dc:language>en</dc:language><dc:title>{TITLE}</dc:title></metadata><manifest>{items}</manifest>"
            f"<spine>{spine}</spine></package>",
    }
    for number, (file, (name, paragraphs)) in enumerate(zip(names, chapters()), 1):
        body = "".join(f"<p>{escape(text)}</p>" for text in paragraphs)
        files[file] = (f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{name}</title></head><body>'
                       f"<h1>Chapter {number}: {name}</h1>{body}</body></html>")
    out = BytesIO()
    with ZipFile(out, "w") as book:
        for name, text in files.items():
            book.writestr(ZipInfo(name, (2026, 1, 1, 0, 0, 0)), text)
    return out.getvalue()
