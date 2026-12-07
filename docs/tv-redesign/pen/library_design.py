"""Editable Pen layouts for a private, read-only review of a real library."""

import hashlib
import re
import textwrap
from itertools import count
from copy import deepcopy

BG = "#101115"
PANEL = "#1B1D23"
PAPER = "#F4EFE7"
INK = "#221F1B"
WHITE = "#FAF7F3"
MUTED = "#C0BEC5"
LILAC = "#D8C9FA"
GOLD = "#E7C894"
SAGE = "#B7D7C8"
LINE = "#3B3B44"
CLEAR = "#00000000"
SERIF = "Playfair Display"
TYPES = {
    "recap": "Chapter recaps",
    "tree": "Relationships",
    "image": "Illustrations",
    "guide": "Guides",
}
SINGULAR = {
    "recap": "Chapter recap",
    "tree": "Relationship map",
    "image": "Illustration",
    "guide": "Guide",
}
ICONS = {
    "brand": "M2 4q5-2 10 1 5-3 10-1v15q-5-2-10 1-5-3-10-1z M12 5v15",
    "note": "M5 3h14v18H5z M8 8h8 M8 12h8 M8 16h5",
    "boards": "M3 3h8v8H3z M15 3h6v8h-6z M3 15h8v6H3z M15 15h6v6h-6z",
    "search": "M16 16l6 6 M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0",
    "next": "M9 4l8 8-8 8",
    "back": "M15 4l-8 8 8 8",
    "tree": "M4 3h6v5H4z M3 17h6v5H3z M15 17h6v5h-6z M7 8v5h11v4 M6 13v4",
    "guide": "M2 18l6-11 6 8 8-12 M3 21h18",
}


def key(text):
    return hashlib.sha256(text.encode()).hexdigest()[:14]


def flat(value):
    return " ".join(str(value or "").split())


def short(value, limit):
    value = flat(value)
    if len(value) <= limit:
        return value
    cut = value[: limit - 1].rsplit(" ", 1)[0] or value[: limit - 1]
    return cut.rstrip(".,:;") + "…"


def paragraphs(value, columns, lines):
    """Keep every word; fit long records over multiple reader pages."""
    rows = []
    for p in str(value or "").splitlines():
        rows.extend(textwrap.wrap(p, columns) or [""])
    return [
        "\n".join(rows[i : i + lines]).strip() for i in range(0, len(rows), lines)
    ] or [""]


def book_title(raw):
    plain = raw.lstrip(" ◑◔◕⭘◯●○")
    # The gateway concatenates series and volume; the final segment is the edition title.
    return plain.rsplit(" - ", 1)[-1].strip() or plain


def note_is_blank(note):
    return flat(note.get("text")).upper() in {"", "[BLANK_AUDIO]"}


def note_title(note):
    if note_is_blank(note):
        return "Capture needs review"
    return note.get("headline") or short(note.get("text", "").split("\n")[0], 76)


def qty(n, singular, plural=None):
    return f"{n} {singular if n == 1 else (plural or singular+'s')}"


def text(
    value,
    x,
    y,
    width,
    size,
    color=WHITE,
    weight=500,
    serif=False,
    tracking=0,
    lead=1.16,
):
    return dict(
        type="text",
        name=flat(value)[:72],
        content=value,
        x=x,
        y=y,
        width=width,
        fontFamily=SERIF if serif else "Inter",
        fontSize=size,
        fontWeight=str(weight),
        lineHeight=lead,
        letterSpacing=tracking,
        textGrowth="fixed-width",
        fill=color,
    )


def rect(name, x, y, w, h, fill, radius=0):
    return dict(
        type="rectangle",
        name=name,
        x=x,
        y=y,
        width=w,
        height=h,
        fill=fill,
        cornerRadius=radius,
    )


def gradient(top, bottom, rotation=180):
    return dict(
        type="gradient",
        gradientType="linear",
        rotation=rotation,
        colors=[dict(position=0, color=top), dict(position=1, color=bottom)],
    )


def frame(name, x, y, w, h, children, fill=CLEAR, radius=0, action=None, initial=False):
    n = dict(
        type="frame",
        name=name,
        x=x,
        y=y,
        width=w,
        height=h,
        fill=fill,
        children=children,
        layout="none",
        cornerRadius=radius,
        clip=True,
    )
    if action is not None:
        n["metadata"] = dict(
            type="tv-action", action=action, label=name, initial=initial
        )
    return n


def icon(shape, x, y, size, col):
    return dict(
        type="path",
        name=shape,
        x=x,
        y=y,
        width=size,
        height=size,
        viewBox=[0, 0, 24, 24],
        geometry=ICONS[shape],
        fill=CLEAR,
        stroke=col,
        strokeWidth=1.65,
        strokeLinecap="round",
        strokeLinejoin="round",
    )


def label(value, x, y, w=770, color=LILAC):
    return text(value.upper(), x, y, w, 15, color, 650, tracking=1.55)


def picture(asset, x, y, w, h, radius=0, contain=False):
    fill = dict(
        type="image",
        mode="contain" if contain else "cover",
        enabled=True,
        url=f"assets/{asset}.webp",
    )
    return rect("Original artwork", x, y, w, h, fill, radius)


def cover(book, x, y, w, h):
    if book and book["art"]:
        return [picture(book["art"], x, y, w, h, 3, contain=True)]
    title = book["display"] if book else "Unlinked source"
    return [
        rect("Cloth binding", x, y, w, h, "#34363E", 4),
        icon("brand", x + 14, y + 18, 24, GOLD),
        text(
            short(title, 42),
            x + 14,
            y + h * 0.52,
            w - 28,
            min(20, w / 7),
            PAPER,
            550,
            True,
        ),
    ]


def chip(name, x, y, w, dest, on=False):
    return frame(
        name,
        x,
        y,
        w,
        40,
        [text(name, 15, 10, w - 20, 16, INK if on else WHITE, 620)],
        PAPER if on else PANEL,
        20,
        dest,
    )


def row(title, meta, x, y, w, dest, accent=LILAC, active=False, symbol="note"):
    return frame(
        title,
        x,
        y,
        w,
        80,
        [
            rect("Icon ground", 10, 15, 50, 50, "#2D2D37", 12),
            icon(symbol, 23, 28, 24, accent),
            text(
                short(title, max(24, int((w - 140) / 11))),
                77,
                11,
                w - 124,
                22,
                WHITE,
                600,
            ),
            text(short(meta, max(27, int((w - 120) / 8))), 78, 44, w - 125, 16, MUTED),
            icon("next", w - 29, 31, 15, MUTED),
            rect("Divider", 77, 78, w - 85, 1, LINE),
        ],
        PANEL,
        10,
        dest,
        active,
    )


def header(active):
    nodes = [
        icon("brand", 52, 28, 29, PAPER),
        text("Wordperch", 92, 25, 185, 24, WHITE, 680, tracking=-1),
    ]
    x = 282
    active = "Saved" if active in {"Notebook", "Boards"} else active
    for name, w in [("Home", 82), ("Library", 97), ("Saved", 96)]:
        layers = [text(name, 4, 10, w - 8, 19, WHITE if name == active else MUTED, 620)]
        if name == active:
            layers.append(rect("Selected tab", 4, 38, len(name) * 10, 2, WHITE))
        nodes.append(frame(name, x, 18, w, 46, layers, CLEAR, 4, name))
        x += w + 11
    nodes.append(
        frame(
            "Search library",
            1178,
            21,
            49,
            44,
            [icon("search", 14, 10, 22, WHITE)],
            CLEAR,
            8,
            "Search",
        )
    )
    return nodes


def title_block(title, meta=None, color=LILAC):
    return [
        text(title, 48, 106, 1170, 57, WHITE, 640, tracking=-2.6),
        *([text(meta, 54, 184, 1170, 20, MUTED)] if meta else []),
    ]


def stamp(nodes, route):
    seq = count()

    def visit(n):
        n["id"] = "n" + key(route + ":" + str(next(seq)))
        for child in n.get("children", []):
            visit(child)

    for node in nodes:
        visit(node)


def build(library, notes, boards, resume, assets, readers=None):
    readers = readers or {}
    books = []
    for item in library:
        book = {**item, "id": str(item["id"]), "display": book_title(item["title"])}
        art = "cover-" + book["id"]
        book["art"] = art if art in assets else ""
        books.append(book)
    books.sort(key=lambda b: b["display"].casefold())
    by_id = {b["id"]: b for b in books}
    current = by_id.get(str(resume.get("id", "")))
    notes = sorted(notes, key=lambda n: -n.get("created", 0))

    def match(title):
        exact = [
            b
            for b in books
            if flat(title).casefold()
            in {
                b["display"].casefold(),
                b["title"].lstrip(" ◑◔◕⭘◯●○").split(" - ")[0].casefold(),
            }
        ]
        return exact[0] if len(exact) == 1 else None

    def links(item):
        return match(item.get("title", ""))

    def notes_for(book):
        return [n for n in notes if links(n) is book]

    def boards_for(book):
        return [b for b in boards if links(b.get("source") or {}) is book]

    def count_line(book):
        return "   ·   ".join(
            [qty(len(notes_for(book)), "note"), qty(len(boards_for(book)), "board")]
        )

    def book_route(book):
        return "Edition " + book["id"]

    def note_route(note):
        return "Note " + note["id"]

    def board_route(board):
        return "Board " + board["id"]

    def note_list_row(n, x, y, w, active=False):
        return row(
            note_title(n),
            n["title"] + "   ·   " + n.get("chapter", "Book overview"),
            x,
            y,
            w,
            note_route(n),
            GOLD if note_is_blank(n) else LILAC,
            active,
        )

    def paginate(items, size):
        return [items[i : i + size] for i in range(0, len(items), size)] or [[]]

    def paged(root, i):
        return root if not i else f"{root} / {i+1}"

    def pager(root, i, total, y=650):
        if total <= 1:
            return []
        return [
            text(f"{i+1} of {total}", 1026, y + 11, 85, 17, MUTED),
            *(
                [
                    frame(
                        "Previous page",
                        958,
                        y,
                        51,
                        41,
                        [icon("back", 15, 10, 21, WHITE)],
                        PANEL,
                        19,
                        paged(root, i - 1),
                    )
                ]
                if i
                else []
            ),
            *(
                [
                    frame(
                        "Next page",
                        1137,
                        y,
                        64,
                        41,
                        [icon("next", 22, 10, 21, WHITE)],
                        PANEL,
                        19,
                        paged(root, i + 1),
                    )
                ]
                if i + 1 < total
                else []
            ),
        ]

    pages = []

    def screen(route, name, section, content, backdrop=None, chrome=True):

        nodes = deepcopy(backdrop or []) + (header(section) if chrome else []) + content
        stamp(nodes, route)
        idx = len(pages)
        board = frame(name, idx % 6 * 1360, idx // 6 * 800, 1280, 720, nodes, BG)
        board.update(id="s" + key(route), metadata=dict(type="tv-screen", route=route))
        pages.append(board)

    def source_label(n):
        b = links(n)
        if not b:
            return "Outside the Kavita catalog"
        if current is b and n.get("edition") and resume.get("edition") != n["edition"]:
            return "Saved with a different edition"
        return "Book matched by title"

    # The current bookmark anchors the landing page; the book's cover is never stretched into a landscape.
    if current:
        b = current
        fraction = max(0, min(1, float(resume.get("fraction") or 0)))
        intro = [
            rect(
                "Cover mount",
                713,
                108,
                512,
                545,
                gradient("#3C3430", "#1D2027", 130),
                24,
            ),
            *cover(b, 793, 131, 349, 496),
            label("Continue reading", 54, 153),
            text(
                short(b["display"], 62), 49, 200, 630, 67, WHITE, 550, True, tracking=-2
            ),
            text(b["author"] or "", 54, 376, 630, 25, MUTED),
            text(resume.get("chapter") or "Bookmark", 54, 433, 650, 28),
            rect("Reading progress", 55, 488, 352, 4, LINE, 2),
            rect("Progress", 55, 488, max(2, 352 * fraction), 4, LILAC, 2),
            text(f"{fraction:.0%} read", 55, 509, 350, 19, MUTED),
            chip("Book details", 54, 592, 154, book_route(b), True),
            chip("Browse library", 223, 592, 178, "Library"),
        ]
    else:
        intro = title_block("Your library", qty(len(books), "book")) + [
            chip("Browse library", 54, 322, 180, "Library", True)
        ]
    from cinematic import book_feature, eligible_art, cast_screens, reader_screens

    def feature(book, section, route):
        reader = readers.get(book["id"])
        if not reader:
            return False
        verified_position = (
            resume
            if current is book and resume.get("edition") == reader["edition"]
            else {}
        )
        art = eligible_art(reader.get("art"), verified_position.get("textOffset", 0))
        scoped_boards = [
            item
            for item in boards_for(book)
            if item.get("source", {}).get("edition") == reader["edition"]
            and not item["source"].get("libraryOffsets")
            and 0
            < item["source"].get("cutoff", 0)
            <= verified_position.get("textOffset", 0)
        ]
        fg, bg = book_feature(
            book,
            reader,
            verified_position,
            art,
            scoped_boards,
            notes_for(book),
            section,
            [b for b in books if "fiction" in b.get("genres", [])],
        )
        if reader.get("guide") and section == "Library":
            from chapter_guide import extras

            extras(
                book,
                (art.get("hero") or {}).get("asset"),
                art.get("people"),
                scoped_boards,
                notes_for(book),
                screen,
            )
        screen(route, book["display"], section, fg, bg)
        return True

    if not current or not feature(current, "Home", "Home"):
        screen("Home", "Wordperch · Continue reading", "Home", intro)

    # Shared shelves support every catalog title, including books without notes.
    def book_shelf(name, selection):
        shelves = paginate(selection, 6)
        for i, batch in enumerate(shelves):
            ui = [
                text(name, 50, 100, 1000, 52, WHITE, 600, tracking=-2),
                text(
                    qty(len(selection), "book") + " in Kavita", 54, 165, 500, 18, MUTED
                ),
            ]
            for choice, x, w in [
                ("Fiction", 53, 108),
                ("History", 171, 110),
                ("Library", 291, 137),
            ]:
                ui.append(
                    chip(
                        "All books" if choice == "Library" else choice,
                        x,
                        192,
                        w,
                        choice,
                        choice == name,
                    )
                )
            for j, b in enumerate(batch):
                x = 52 + j * 199
                ui.append(
                    frame(
                        b["display"],
                        x,
                        252,
                        178,
                        369,
                        [
                            rect("Cover mount", 0, 0, 178, 241, "#222329", 10),
                            *cover(b, 8, 8, 162, 225),
                            text(
                                short(b["display"], 49),
                                2,
                                255,
                                174,
                                22,
                                WHITE,
                                580,
                                lead=1.1,
                            ),
                            text(short(b["author"], 23), 2, 338, 174, 16, MUTED),
                        ],
                        CLEAR,
                        8,
                        book_route(b),
                        j == 0,
                    )
                )
            screen(
                paged(name, i),
                f"{name} · Page {i+1}",
                "Library",
                ui + pager(name, i, len(shelves)),
            )

    saved = [
        label("Your library", 54, 139, 1000, GOLD),
        text("Saved", 48, 177, 1100, 76, WHITE, 550, True, tracking=-2),
    ]
    for j, (title, count, dest, symbol, color) in enumerate(
        [
            ("Notes", qty(len(notes), "note"), "Notebook", "note", "#35423F"),
            ("Visual boards", qty(len(boards), "board"), "Boards", "boards", "#3D3846"),
        ]
    ):
        saved.append(
            frame(
                title,
                53 + j * 596,
                335,
                572,
                221,
                [
                    rect(
                        "Material", 0, 0, 572, 221, gradient(color, "#1C1D22", 145), 15
                    ),
                    icon(symbol, 28, 25, 35, PAPER),
                    text(title, 25, 105, 508, 37, WHITE, 580, True),
                    text(count, 28, 164, 510, 19, MUTED),
                ],
                CLEAR,
                15,
                dest,
                j == 0,
            )
        )
    screen("Saved", "Saved", "Saved", saved)
    book_shelf("Library", books)
    book_shelf(
        "Fiction",
        [b for b in books if "fiction" in {s.lower() for s in b.get("genres", [])}],
    )
    book_shelf(
        "History",
        [b for b in books if any("histor" in s.lower() for s in b.get("genres", []))],
    )
    screen(
        "Search",
        "Search Kavita",
        "Library",
        title_block(
            "Search your library",
            qty(len(books), "book") + "   ·   Search by title or author",
        )
        + [
            row(
                "Search titles and authors",
                "Enter a title, an author or part of a name",
                52,
                280,
                963,
                "Input",
                LILAC,
                True,
                "search",
            )
        ],
    )
    for b in books:
        if feature(b, "Library", book_route(b)):
            meta = readers[b["id"]]
            offset = (
                resume.get("textOffset", 0)
                if current is b and resume.get("edition") == meta["edition"]
                else 0
            )
            cast_screens(b, eligible_art(meta.get("art"), offset), screen)
            reader_screens(b, meta, screen)
            continue
        ns, bs = notes_for(b), boards_for(b)
        titlepages = paragraphs(b["display"], 40, 3)
        ui = [
            rect(
                "Edition mount",
                55,
                127,
                325,
                516,
                gradient("#35363E", "#212126", 135),
                18,
            ),
            *cover(b, 79, 149, 277, 472),
            label("Kavita edition", 424, 144),
            text(titlepages[0], 420, 191, 775, 39, WHITE, 550, True),
            text(b["author"] or "Author unavailable", 425, 355, 730, 24, MUTED),
            text("  ·  ".join(b.get("genres", [])[:3]), 425, 401, 727, 17, LILAC),
            row(
                qty(len(ns), "note"),
                "Open the book notebook",
                424,
                472,
                770,
                "Book notes " + b["id"],
                LILAC,
                True,
            ),
            row(
                qty(len(bs), "board"),
                "Saved visuals linked to this book",
                424,
                563,
                770,
                "Book boards " + b["id"],
                SAGE,
                False,
                "boards",
            ),
        ]
        screen(book_route(b), b["display"], "Library", ui)

    def tabs(active, labels, y=218):
        nodes = []
        x = 54
        for name, dest, w in labels:
            nodes.append(chip(name, x, y, w, dest, active == dest))
            x += w + 9
        return nodes

    def note_tabs(which):
        return tabs(
            which,
            [
                ("By book", "Notebook", 107),
                ("All notes", "All notes", 122),
                ("Needs review", "Needs review", 166),
            ],
        )

    with_notes = [b for b in books if notes_for(b)]
    orphan = [n for n in notes if not links(n)]
    review = [n for n in notes if note_is_blank(n) or not links(n)]
    # Lead with the latest readable note, even if the most recent recording was silent.
    featured_note = next((n for n in notes if not note_is_blank(n) and links(n)), None)
    groups = sorted(
        with_notes, key=lambda b: -max(n.get("created", 0) for n in notes_for(b))
    )
    group_pages = paginate(groups, 2)
    for i, group in enumerate(group_pages):
        ui = title_block(
            "Notebooks",
            qty(len(notes), "saved note")
            + "   ·   "
            + qty(len(with_notes), "linked book"),
        ) + note_tabs("Notebook")
        ui.append(label("Book notebooks", 54, 284, 605, SAGE))
        for j, b in enumerate(group):
            ns = notes_for(b)
            title = b["display"]
            body = [
                rect(
                    "Bound volume",
                    0,
                    0,
                    316,
                    284,
                    gradient(["#483B42", "#364647"][j], "#222328", 130),
                    14,
                ),
                rect("Spine", 11, 10, 2, 264, "#FFFFFF29"),
                *cover(b, 90, 17, 136, 165),
                text(short(title, 43), 24, 193, 276, 23, PAPER, 550, True, lead=1.05),
                text(
                    qty(len(ns), "note")
                    + "   ·   "
                    + (ns[0].get("chapter") or "Book overview"),
                    25,
                    251,
                    274,
                    16,
                    "#DDD9DD",
                ),
            ]
            ui.append(
                frame(
                    title,
                    53 + 333 * j,
                    321,
                    316,
                    284,
                    body,
                    CLEAR,
                    14,
                    "Book notes " + b["id"],
                    j == 0,
                )
            )
        if not group:
            ui.append(text("No linked book notebooks", 54, 353, 620, 29, MUTED))
        if featured_note:
            n = featured_note
            ui.append(
                frame(
                    "Open latest note",
                    735,
                    285,
                    491,
                    320,
                    [
                        label("Latest note", 26, 24, 425, "#6F6255"),
                        text(
                            short(n.get("text", ""), 126),
                            25,
                            71,
                            443,
                            26,
                            INK,
                            480,
                            True,
                            lead=1.22,
                        ),
                        rect("Paper rule", 26, 240, 435, 1, "#CBC1B4"),
                        text(short(n["title"], 42), 26, 255, 437, 18, INK, 620),
                        text(n.get("chapter", ""), 26, 282, 437, 15, "#6E655D"),
                    ],
                    PAPER,
                    15,
                    note_route(n),
                )
            )
        elif notes:
            ui.append(
                row(
                    "Review a capture",
                    note_title(notes[0]),
                    734,
                    325,
                    490,
                    note_route(notes[0]),
                    GOLD,
                )
            )
        if orphan:
            ui.append(
                chip(
                    "Unlinked notes · " + str(len(orphan)),
                    54,
                    641,
                    226,
                    "Unlinked notes",
                )
            )
        screen(
            paged("Notebook", i),
            "Notebooks · By book",
            "Notebook",
            ui + pager("Notebook", i, len(group_pages)),
        )

    def empty_list(title, detail):
        return [
            text(title, 57, 350, 1100, 35, WHITE, 530, True),
            text(detail, 59, 411, 1080, 21, MUTED),
        ]

    def note_listing(root, name, items, subtitle, b=None, show_tabs=False):
        batches = paginate(items, 4)
        for i, batch in enumerate(batches):
            ui = title_block(short(name, 55), subtitle)
            if show_tabs:
                ui += note_tabs(root)
            elif b:
                ui.append(chip("Book details", 54, 218, 151, book_route(b)))
                if boards_for(b):
                    ui.append(
                        chip("Related boards", 220, 218, 179, "Book boards " + b["id"])
                    )
            for j, n in enumerate(batch):
                ui.append(
                    note_list_row(n, 53, 281 + j * 85, 677 if b else 1171, j == 0)
                )
            if b and batch:
                n = batch[0]
                aside = [
                    label(
                        "Attached passage" if n.get("quote") else "Saved note",
                        25,
                        25,
                        405,
                        "#6F6255",
                    ),
                    text(
                        short(n.get("quote") or n.get("text"), 142),
                        25,
                        76,
                        417,
                        26,
                        INK,
                        470,
                        True,
                        lead=1.22,
                    ),
                    text(
                        n.get("chapter") or "Book overview", 25, 270, 419, 17, "#6F6255"
                    ),
                ]
                ui.append(
                    frame(
                        "Open attached passage" if n.get("quote") else "Open note",
                        761,
                        280,
                        464,
                        314,
                        aside,
                        PAPER,
                        15,
                        note_route(n) + (" source" if n.get("quote") else ""),
                    )
                )
            if not batch:
                ui += empty_list(
                    "No notes here yet",
                    (
                        "Notes captured for this book will appear here."
                        if b
                        else "There are no notes in this view."
                    ),
                )
            screen(paged(root, i), name, "Notebook", ui + pager(root, i, len(batches)))

    note_listing(
        "All notes",
        "Notebooks",
        notes,
        qty(len(notes), "saved note") + "   ·   Most recent first",
        show_tabs=True,
    )
    note_listing(
        "Needs review",
        "Needs review",
        review,
        qty(len(review), "capture") + "   ·   Missing transcript or library link",
        show_tabs=True,
    )
    note_listing(
        "Unlinked notes",
        "Unlinked notes",
        orphan,
        "These saved sources have no unique Kavita title match.",
    )
    for b in books:
        note_listing(
            "Book notes " + b["id"],
            b["display"],
            notes_for(b),
            "Notebook   /   " + qty(len(notes_for(b)), "saved note"),
            b,
        )
    for n in notes:
        root = note_route(n)
        book = links(n)
        missing = note_is_blank(n)
        body = (
            "No speech was transcribed. The passage is still saved with this capture."
            if missing
            else n["text"]
        )
        sheets = paragraphs(body, 43, 7)
        for i, s in enumerate(sheets):
            title = short(
                n.get("headline")
                or ("Capture needs review" if missing else "Reading note"),
                55,
            )
            ui = [
                label("Notebook   /   " + n.get("chapter", "Book overview"), 54, 116),
                text(title, 51, 149, 1180, 51, WHITE, 600, tracking=-1.7),
                rect("Note paper", 53, 234, 752, 378, PAPER, 18),
                rect("Paper margin", 80, 265, 3, 310, "#D4C9B7", 2),
                label(
                    "Capture" if missing else "Saved words", 108, 261, 640, "#675743"
                ),
                text(s, 107, 315, 667, 26, INK, 470, True, lead=1.25),
                label("Source", 843, 255, 350, GOLD),
                text(n["title"], 842, 295, 365, 30, WHITE, 560, True),
                text(n.get("chapter", ""), 844, 401, 363, 22, MUTED),
                text(source_label(n), 844, 445, 365, 17, GOLD),
            ]
            if n.get("quote"):
                ui.append(chip("Read passage", 842, 509, 174, root + " source", True))
            if book:
                ui.append(
                    chip("Book notebook", 842, 560, 182, "Book notes " + book["id"])
                )
            screen(
                paged(root, i),
                title + " · " + n["title"],
                "Notebook",
                ui + pager(root, i, len(sheets)),
            )
        if n.get("quote"):
            quote_screens(
                root + " source",
                n["title"],
                n.get("chapter", ""),
                n["quote"],
                "Notebook",
                root,
                screen,
                pager,
                paged,
            )

    def art_for(b):
        asset = "art-" + str(b["id"])
        return asset if asset in assets else None

    def board_name(b):
        return (
            "Chapter recap" if b["kind"] == "recap" and not b["title"] else b["title"]
        )

    def board_meta(b):
        s = b.get("source") or {}
        if s.get("title"):
            return "   ·   ".join(v for v in [s["title"], s.get("chapter")] if v)
        return b.get("subtitle") or "Independent board"

    def preview(b, w, h):
        kind = b["kind"]
        img = art_for(b)
        book = links(b.get("source") or {})
        if img:
            return [picture(img, 0, 0, w, h, 11)]
        if kind == "tree":
            return miniature_tree(w, h)
        if book:
            return [
                rect(
                    "Jacket mount", 0, 0, w, h, gradient("#685046", "#322D36", 135), 11
                ),
                *cover(book, (w - h * 0.566) / 2, h * 0.055, h * 0.566, h * 0.89),
            ]
        return [
            rect("Board mount", 0, 0, w, h, gradient("#3E515E", "#242933", 135), 11),
            icon("guide", w / 2 - 24, h / 2 - 24, 48, SAGE),
        ]

    def board_card(b, x, y, w, h, active):
        kind = b["kind"]
        title = board_name(b)
        image_h = h - 85
        return frame(
            title,
            x,
            y,
            w,
            h,
            [
                *preview(b, w, image_h),
                text(
                    short(title, max(18, int((w - 12) / 11))),
                    3,
                    image_h + 12,
                    w - 7,
                    23,
                    WHITE,
                    630,
                ),
                text(
                    short(board_meta(b), max(20, int((w - 12) / 8))),
                    4,
                    image_h + 50,
                    w - 8,
                    16,
                    MUTED,
                ),
            ],
            CLEAR,
            12,
            board_route(b),
            active,
        )

    def filters(active):
        kinds = list(dict.fromkeys(b["kind"] for b in boards))
        names = [("All boards", "Boards", 131)]
        for k in kinds:
            name = TYPES.get(k, k.title())
            names.append((name, "Boards " + k, max(112, len(name) * 10 + 37)))
        return tabs(active, names)

    def gallery(root, name, items, book=None):
        batches = paginate(items, 5)
        for i, batch in enumerate(batches):
            ui = title_block(
                short(name, 56),
                (
                    (qty(len(items), "saved board") + "   ·   " + book["display"])
                    if book
                    else qty(len(items), "saved board")
                    + (
                        "   ·   From the Wordperch workspace"
                        if root == "Boards"
                        else ""
                    )
                ),
            )
            ui += (
                [chip("Book details", 54, 218, 151, book_route(book))]
                if book
                else filters(root)
            )
            if batch:
                featured = batch[0]
                bk = links(featured.get("source") or {})
                title = board_name(featured)
                mount = "#443933" if bk else "#283740"
                items_left = [
                    rect("Feature", 0, 0, 493, 350, gradient(mount, "#222229", 138), 16)
                ]
                image = art_for(featured)
                if image:
                    items_left.extend(
                        [
                            picture(image, 0, 0, 493, 350, 16),
                            rect(
                                "Contrast",
                                0,
                                0,
                                493,
                                350,
                                gradient("#11111100", "#101118F7"),
                                16,
                            ),
                        ]
                    )
                elif bk:
                    items_left += cover(bk, 308, 23, 149, 211)
                elif featured["kind"] == "tree":
                    items_left.append(
                        frame(
                            "Relationship preview",
                            241,
                            22,
                            220,
                            158,
                            miniature_tree(220, 158),
                        )
                    )
                else:
                    items_left.append(icon("guide", 345, 54, 68, SAGE))
                items_left.extend(
                    [
                        label(
                            SINGULAR.get(featured["kind"], "Board"), 24, 25, 271, GOLD
                        ),
                        text(short(title, 52), 23, 220, 450, 35, WHITE, 560, True),
                        text(
                            short(board_meta(featured), 49), 25, 303, 453, 18, "#F2E5D5"
                        ),
                    ]
                )
                ui.append(
                    frame(
                        title,
                        53,
                        281,
                        493,
                        350,
                        items_left,
                        CLEAR,
                        16,
                        board_route(featured),
                        True,
                    )
                )
                for j, b in enumerate(batch[1:]):
                    x = 571 + 329 * (j % 2)
                    if j < 2:
                        ui.append(board_card(b, x, 281, 312, 243, False))
                    else:
                        glyph = "tree" if b["kind"] == "tree" else "guide"
                        ui.append(
                            frame(
                                board_name(b),
                                x,
                                541,
                                311,
                                88,
                                [
                                    rect("Symbol mount", 0, 9, 59, 64, "#33323D", 11),
                                    icon(glyph, 15, 27, 30, SAGE),
                                    text(
                                        short(board_name(b), 22),
                                        73,
                                        14,
                                        231,
                                        21,
                                        WHITE,
                                        600,
                                    ),
                                    text(
                                        SINGULAR.get(b["kind"], "Board"),
                                        73,
                                        54,
                                        231,
                                        16,
                                        MUTED,
                                    ),
                                ],
                                PANEL,
                                11,
                                board_route(b),
                            )
                        )
            else:
                ui += empty_list(
                    "No saved boards here yet",
                    "Visuals saved with this book as their source will appear here.",
                )
            if book and notes_for(book):
                ui.append(
                    chip("Book notebook", 221, 218, 183, "Book notes " + book["id"])
                )
            screen(paged(root, i), name, "Boards", ui + pager(root, i, len(batches)))

    gallery("Boards", "Boards", boards)
    for kind in dict.fromkeys(b["kind"] for b in boards):
        gallery(
            "Boards " + kind,
            TYPES.get(kind, kind),
            [b for b in boards if b["kind"] == kind],
        )
    for bk in books:
        gallery("Book boards " + bk["id"], "Book boards", boards_for(bk), bk)
    for b in boards:
        root = board_route(b)
        nodes = b.get("nodes") or []
        kind = b["kind"]
        image = art_for(b)
        if kind == "image" and image:
            ui = [
                rect("Gallery stage", 51, 105, 770, 545, "#202024", 16),
                picture(image, 60, 115, 752, 525, 8, True),
                label("Illustration", 853, 170, 367, SAGE),
                text(board_name(b), 850, 217, 360, 42, WHITE, 550, True),
                text(board_meta(b), 855, 363, 355, 19, MUTED),
                chip("View full image", 853, 448, 185, root + " full", True),
            ]
            if nodes and nodes[0].get("body"):
                ui.append(chip("View request", 853, 509, 170, root + " request"))
                quote_screens(
                    root + " request",
                    b["title"],
                    "Generation request",
                    nodes[0]["body"],
                    "Boards",
                    root,
                    screen,
                    pager,
                    paged,
                )
            screen(root, b["title"], "Boards", ui)
            screen(
                root + " full",
                b["title"] + " · Full image",
                "Boards",
                [
                    picture(image, 50, 99, 1180, 535, 4, True),
                    chip("Back to board", 53, 653, 166, root, True),
                ],
            )
            continue
        if kind == "tree" and nodes:
            draw_tree(b, root, screen, board_meta)
            continue
        # Each event/step has its own page. The passage action carries that node's citation.
        if not nodes:
            screen(
                root,
                b["title"],
                "Boards",
                title_block(b["title"], board_meta(b))
                + empty_list(
                    "No entries saved", "This board has no saved content yet."
                ),
            )
        for j, node in enumerate(nodes):
            nr = root if not j else f"{root} event {j+1}"
            src = b.get("source") or {}
            sections = paragraphs(node.get("body"), 41, 6)
            for k, body in enumerate(sections):
                ui = [
                    label(
                        SINGULAR.get(kind, "Board") + "   /   " + board_meta(b),
                        54,
                        114,
                        1160,
                        GOLD,
                    ),
                    text(
                        short(b["title"], 62),
                        50,
                        149,
                        1174,
                        48,
                        WHITE,
                        600,
                        tracking=-1.8,
                    ),
                    rect("Sequence rail", 54, 229, 386, 390, PANEL, 14),
                    label("Events" if kind == "recap" else "Steps", 77, 254, 340, SAGE),
                ]
                start = min(max(0, j - 2), max(0, len(nodes) - 5))
                for ix in range(start, min(len(nodes), start + 5)):
                    item = nodes[ix]
                    dest = root if not ix else f"{root} event {ix+1}"
                    ui.append(
                        frame(
                            item["title"],
                            68,
                            294 + (ix - start) * 60,
                            356,
                            52,
                            [
                                text(
                                    f"{ix+1:02d}",
                                    12,
                                    15,
                                    37,
                                    16,
                                    INK if ix == j else SAGE,
                                    670,
                                ),
                                text(
                                    short(item["title"], 27),
                                    55,
                                    12,
                                    291,
                                    19,
                                    INK if ix == j else WHITE,
                                    550,
                                ),
                            ],
                            PAPER if ix == j else CLEAR,
                            8,
                            dest,
                            ix == j,
                        )
                    )
                ui.extend(
                    [
                        label(
                            f"{'Event' if kind=='recap' else 'Step'} {j+1} of {len(nodes)}",
                            485,
                            241,
                            700,
                            SAGE,
                        ),
                        text(node["title"], 481, 286, 721, 36, WHITE, 550, True),
                        text(body, 484, 398, 713, 23, WHITE, 430, lead=1.26),
                    ]
                )
                if node.get("quote"):
                    ui.append(chip("Read source", 486, 630, 164, nr + " source"))
                source_book = links(src)
                if source_book:
                    ui.append(
                        chip(
                            "Book notebook",
                            669,
                            630,
                            181,
                            "Book notes " + source_book["id"],
                        )
                    )
                elif src.get("chapter"):
                    ui.append(text(src["chapter"], 679, 640, 225, 17, MUTED))
                screen(
                    paged(nr, k),
                    node["title"],
                    "Boards",
                    ui + pager(nr, k, len(sections)),
                )
            if node.get("quote"):
                quote_screens(
                    nr + " source",
                    src.get("title") or b["title"],
                    src.get("chapter") or node["title"],
                    node["quote"],
                    "Boards",
                    nr,
                    screen,
                    pager,
                    paged,
                )
    search = [
        [
            b["display"],
            b["author"],
            book_route(b),
            b["art"],
            b["title"],
            " ".join(b.get("authors", [])),
        ]
        for b in books
    ]
    return (
        dict(
            version="2.26",
            children=[
                dict(
                    type="page",
                    id="libraryReview",
                    name="Wordperch · Kavita",
                    children=pages,
                )
            ],
        ),
        search,
    )


def quote_screens(root, title, chapter, body, section, back, screen, pager, paged):
    pieces = paragraphs(body, 55, 7)
    for i, piece in enumerate(pieces):
        ui = [
            label("Source   /   " + chapter, 55, 117, 1170, GOLD),
            text(short(title, 53), 51, 158, 1175, 45, WHITE, 590),
            rect("Reading paper", 53, 238, 1174, 375, PAPER, 16),
            rect("Margin", 93, 278, 3, 289, "#C1AD90"),
            text(piece, 125, 279, 1039, 30, INK, 460, True, lead=1.25),
            chip("Back", 53, 649, 93, back, True),
        ]
        screen(
            paged(root, i),
            title + " · " + chapter,
            section,
            ui + pager(root, i, len(pieces)),
        )


def miniature_tree(w, h):
    cx = w / 2
    ui = [rect("Diagram mount", 0, 0, w, h, gradient("#454250", "#292933", 140), 10)]
    for x1, y1, x2, y2 in [
        (cx, 0.30 * h, cx, 0.49 * h),
        (w * 0.29, h * 0.49, w * 0.71, h * 0.49),
        (w * 0.29, h * 0.49, w * 0.29, h * 0.66),
        (w * 0.71, h * 0.49, w * 0.71, h * 0.66),
    ]:
        ui.append(rect("Relationship", x1, y1, max(2, x2 - x1), max(2, y2 - y1), LILAC))
    for x, y in [(cx, 0.27 * h), (w * 0.29, 0.70 * h), (w * 0.71, 0.70 * h)]:
        ui.append(rect("Person", x - 11, y - 8, 22, 16, PAPER, 7))
    return ui


def draw_tree(board, root, screen, board_meta):
    nodes = board["nodes"]
    lookup = {n["id"]: n for n in nodes}

    def dest(n):
        return root if n is nodes[0] else root + " person " + n["id"]

    for node in nodes:
        parent = lookup.get(node.get("parent"))
        kids = [n for n in nodes if n.get("parent") == node["id"]]
        peers = [
            n for n in nodes if n is not node and n.get("parent") == node.get("parent")
        ]
        family = (
            ([("Parent", parent)] if parent else [])
            + [("Child", n) for n in kids]
            + [("Sibling", n) for n in peers]
        )
        ui = [
            label("Relationship map", 53, 114, 1170, LILAC),
            text(board["title"], 51, 151, 1176, 48, WHITE, 590),
            rect(
                "Map surface",
                54,
                226,
                741,
                405,
                gradient("#34303F", "#212128", 145),
                16,
            ),
            label("Selected person", 830, 250, 353, LILAC),
            text(node["title"], 827, 290, 367, 39, WHITE, 540, True),
            text(node.get("body", ""), 830, 365, 363, 22, MUTED, 450, lead=1.24),
            text(board_meta(board), 830, 580, 365, 18, MUTED),
        ]
        layers = []
        remaining = list(nodes)
        seen = set()
        while remaining:
            next_level = [
                n
                for n in remaining
                if not n.get("parent")
                or n["parent"] in seen
                or n["parent"] not in lookup
            ]
            if not next_level:
                break
            layers.append(next_level)
            seen.update(n["id"] for n in next_level)
            remaining = [n for n in remaining if n not in next_level]
        if (
            len(layers) <= 4
            and max([len(l) for l in layers] or [0]) <= 4
            and not remaining
        ):
            positions = {}
            for level, layer in enumerate(layers):
                for col, n in enumerate(layer):
                    positions[n["id"]] = (
                        54 + 741 * (col + 1) / (len(layer) + 1),
                        270 + min(105, 280 / max(1, len(layers) - 1)) * level,
                    )
            for n in nodes:
                if n.get("parent") in positions:
                    px, py = positions[n["parent"]]
                    cx, cy = positions[n["id"]]
                    middle = (py + 48 + cy) / 2
                    for x, y, w, h in [
                        (px, py + 48, 2, middle - py - 48),
                        (min(px, cx), middle, max(2, abs(px - cx)), 2),
                        (cx, middle, 2, cy - middle),
                    ]:
                        ui.append(rect("Family connection", x, y, w, h, "#A79EB3"))
            for n in nodes:
                x, y = positions[n["id"]]
                active = n is node
                ui.append(
                    frame(
                        n["title"],
                        x - 75,
                        y,
                        150,
                        48,
                        [
                            text(
                                short(n["title"], 12),
                                15,
                                12,
                                125,
                                21,
                                INK if active else WHITE,
                                580,
                            )
                        ],
                        PAPER if active else "#4A4453",
                        12,
                        dest(n),
                        active,
                    )
                )
        else:
            # Page the family list for larger or irregular maps rather than drawing overlapping nodes.
            for i, batch in enumerate(
                [family[j : j + 4] for j in range(0, len(family), 4)] or [[]]
            ):
                target = dest(node)
                listing = [
                    row(
                        n["title"],
                        rel,
                        75,
                        251 + k * 84,
                        691,
                        dest(n),
                        LILAC,
                        k == 0,
                        "tree",
                    )
                    for k, (rel, n) in enumerate(batch)
                ]
                if i:
                    listing.append(
                        chip(
                            "Previous",
                            72,
                            646,
                            125,
                            target if i == 1 else f"{target} / {i}",
                        )
                    )
                if (i + 1) * 4 < len(family):
                    listing.append(chip("Next", 221, 646, 114, f"{target} / {i+2}"))
                screen(
                    target if not i else f"{target} / {i+1}",
                    node["title"],
                    "Boards",
                    ui + listing,
                )
            continue
        screen(dest(node), node["title"] + " · Relationships", "Boards", ui)
