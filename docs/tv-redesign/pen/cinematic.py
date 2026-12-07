"""Editorial layouts for editions with a prepared TV reader and optional sourced artwork."""

from library_design import (
    BG,
    CLEAR,
    GOLD,
    MUTED,
    PAPER,
    WHITE,
    chip,
    cover,
    frame,
    gradient,
    icon,
    label,
    picture,
    qty,
    rect,
    short,
    text,
)


def eligible_art(art, offset):
    if not art:
        return {}

    def visible(item):
        return (
            item
            and isinstance(item.get("revealAt"), int)
            and item["revealAt"] <= offset
        )

    return {
        **art,
        "hero": art["hero"] if visible(art.get("hero")) else None,
        "people": [p for p in art.get("people", []) if visible(p)],
    }


def tile(title, detail, x, width, dest, asset=None, color="#303B40", symbol=None):
    layers = [
        rect("Card ground", 0, 0, width, 108, gradient(color, "#16191C", 130), 13)
    ]
    if asset:
        layers += [
            picture(asset, 0, 0, width, 108, 13),
            rect(
                "Card contrast",
                0,
                0,
                width,
                108,
                gradient("#11161A15", "#090A10F5"),
                13,
            ),
        ]
    if symbol:
        layers.append(icon(symbol, 15, 12, 19, PAPER))
    layers += [
        text(title, 15, 51, width - 24, 22, WHITE, 650),
        text(detail, 15, 81, width - 28, 15, "#E3E0DB"),
    ]
    return frame(title, x, 580, width, 108, layers, CLEAR, 13, dest)


def action(name, x, w, dest, primary=False):
    btn = chip(name, x, 439, w, dest, primary)
    btn["metadata"]["initial"] = primary
    return btn


def book_feature(book, reader, bookmark, art, boards, notes, section, fiction):
    identifier = book["id"]
    history = any("histor" in g.casefold() for g in book.get("genres", []))
    chapter = bookmark.get("chapter") or next(
        (s["title"] for s in reader["sections"] if not s["frontMatter"]), ""
    )
    progress = round(100 * min(1, max(0, bookmark.get("fraction", 0))))
    hero = (art.get("hero") or {}).get("asset") or (
        "history-bindery" if history else None
    )
    key_art = art.get("hero") or {}
    if (
        section == "Home"
        and key_art.get("featureAsset")
        and any(p["id"] == key_art.get("featurePerson") for p in art.get("people", []))
    ):
        hero = key_art["featureAsset"]
    if hero:
        bg = [
            picture(hero, 0, 0, 1280, 573),
            rect(
                "Title contrast",
                0,
                0,
                1280,
                573,
                gradient("#0A1016D9", "#0A101600", 270),
            ),
            rect("Shelf transition", 0, 360, 1280, 215, gradient("#10111500", BG)),
        ]
    else:
        bg = [
            rect(
                "Library backdrop", 0, 0, 1280, 570, gradient("#18262B", "#343334", 110)
            )
        ]
        bg += cover(book, 830, 104, 276, 419)
    title = book["display"]
    size = 101 if len(title) < 15 else 57 if len(title) < 42 else 44
    fg = [
        label(
            (
                "Continue reading"
                if bookmark
                else ("History" if history else "From your library")
            ),
            54,
            139,
            500,
            GOLD,
        ),
        text(
            short(title, 75),
            48,
            181,
            690,
            size,
            WHITE,
            540,
            True,
            tracking=-2.3,
            lead=1.01,
        ),
        text(book["author"] or "", 54, 331, 690, 26, PAPER),
        text(
            short(chapter, 42) + (f"   ·   {progress}% read" if bookmark else ""),
            55,
            385,
            685,
            19,
            "#E2DFD8",
        ),
        action("Read on TV", 53, 149, "TV read " + identifier, True),
        action("View chapters", 214, 170, "TV contents " + identifier),
        text("Explore this book", 51, 524, 680, 32, WHITE, 620, tracking=-1),
    ]
    if reader.get("guide"):
        from chapter_guide import feature_rail

        # The title, reading action and first chapter row share the same viewport.
        chapters = [c for p in reader["guide"]["parts"] for c in p["chapters"]]
        chapter = next(
            (c for c in chapters if c["start"] <= reader["index"] < c["end"]),
            chapters[0],
        )
        fg = [
            label(book["author"], 54, 130, 650, PAPER),
            text(
                title.upper() if len(title) < 8 else title,
                48,
                157,
                730,
                size,
                WHITE,
                530,
                True,
                tracking=7 if len(title) < 8 else -2,
            ),
            text(
                f"{len(chapters)} chapters"
                + (f"   ·   {progress}% read" if bookmark else ""),
                54,
                275,
                670,
                19,
                PAPER,
            ),
            text(chapter["teaser"], 54, 310, 615, 20, WHITE, 480),
        ]
        for name, dest, x, width, primary in [
            (
                "Resume " + chapter["section"] if bookmark else "Read on TV",
                "TV read " + identifier,
                53,
                219,
                True,
            ),
            (
                "Book details" if section == "Home" else "Contents",
                ("Edition " if section == "Home" else "All sections ") + identifier,
                289,
                167,
                False,
            ),
        ]:
            control = action(name, x, width, dest, primary)
            control["y"] = 387
            fg.append(control)
        if section == "Home" and fiction:
            fg.append(
                text(
                    "Fiction in your library", 51, 460, 830, 32, WHITE, 680, tracking=-1
                )
            )
            for i, novel in enumerate(fiction[:7]):
                fg.append(
                    frame(
                        novel["display"],
                        53 + 172 * i,
                        515,
                        155,
                        205,
                        cover(novel, 0, 0, 155, 205),
                        CLEAR,
                        8,
                        "Edition " + novel["id"],
                    )
                )
            return fg, bg
        return fg + feature_rail(book, reader, bookmark), bg
    entries = []
    if art.get("people"):
        entries.append(
            (
                "Explore the cast",
                art["chapter"],
                "Cast " + identifier,
                art["people"][0]["image"],
                "#353441",
                "tree",
            )
        )
    if boards:
        b = boards[0]
        entries.append(
            (
                "Chapter recap",
                b["source"].get("chapter", ""),
                "Board " + b["id"],
                hero,
                "#3C3835",
                "guide",
            )
        )
    entries.append(
        (
            "Book notebook",
            qty(len(notes), "saved note"),
            "Book notes " + identifier,
            None,
            "#373942",
            "note",
        )
    )
    if not boards:
        entries.append(
            (
                "Saved boards",
                "Open collection",
                "Book boards " + identifier,
                None,
                "#293D44",
                "boards",
            )
        )
    entries.append(
        (
            "Book details" if section == "Home" else "Library",
            book["author"] or "Kavita",
            "Edition " + identifier if section == "Home" else "Library",
            None,
            "#3C3832",
            "brand",
        )
    )
    width = (1174 - 15 * (len(entries) - 1)) // len(entries)
    for i, (name, desc, dest, img, tone, symbol) in enumerate(entries):
        fg.append(
            tile(
                name,
                short(desc, 25),
                53 + i * (width + 15),
                width,
                dest,
                img,
                tone,
                symbol,
            )
        )
    return fg, bg


def cast_screens(book, art, screen):
    people = art.get("people", [])
    if not people:
        return
    root = "Cast " + book["id"]
    base = [rect("Gallery backdrop", 0, 0, 1280, 720, gradient("#2E2828", BG, 145))]
    for start in range(0, len(people), 3):
        route = root if not start else f"{root} / {1+start//3}"
        ui = [
            label(book["display"] + "   /   " + art["chapter"], 54, 103, 1100, GOLD),
            text("The cast", 49, 131, 1165, 64, WHITE, 550, True, tracking=-2),
        ]
        for j, person in enumerate(people[start : start + 3]):
            x = 53 + 398 * j
            dest = root + " / " + person["id"]
            layers = [
                picture(person["image"], 0, 0, 378, 399, 15),
                rect(
                    "Portrait gradient",
                    0,
                    242,
                    378,
                    158,
                    gradient("#10111500", "#0B0C10F5"),
                ),
                text(person["name"], 18, 313, 347, 30, WHITE, 540, True),
                text(person["role"], 20, 359, 340, 18, PAPER),
            ]
            ui.append(
                frame(person["name"], x, 222, 378, 399, layers, CLEAR, 15, dest, j == 0)
            )
            info = [
                label(book["display"] + "   /   " + art["chapter"], 54, 132, 620, GOLD),
                text(
                    person["name"],
                    50,
                    188,
                    638,
                    64,
                    WHITE,
                    530,
                    True,
                    tracking=-2,
                    lead=1,
                ),
                text(person["role"], 54, 343, 593, 24, PAPER),
                text(person["bio"], 55, 404, 561, 25, "#DFDFDE", 450, lead=1.30),
                chip("Source passage", 54, 605, 186, dest + " source", True),
                chip("All characters", 253, 605, 163, route),
                picture(person["image"], 724, 100, 461, 585, 17),
                text("AI illustration", 1041, 660, 139, 15, PAPER),
            ]
            screen(dest, person["name"], "Library", info, base.copy())
            quote = "  ·  ".join("“" + s + "”" for s in person["evidence"])
            source = [
                label("Portrait sources", 54, 125, 1000, GOLD),
                text(person["name"], 49, 173, 1150, 57, WHITE, 520, True),
                rect("Evidence paper", 52, 268, 1175, 292, PAPER, 16),
                text(quote, 87, 317, 1100, 28, "#25221E", 480, True, lead=1.28),
                text(
                    book["display"] + "   ·   " + art["chapter"],
                    87,
                    507,
                    1070,
                    18,
                    "#645C53",
                ),
                chip("Back to portrait", 53, 611, 196, "Back", True),
            ]
            screen(dest + " source", person["name"] + " · Source", "Library", source)
        ui.append(text("AI illustrations based on the text", 54, 652, 710, 17, MUTED))
        if start:
            ui.append(
                chip(
                    "Previous",
                    891,
                    639,
                    128,
                    root if start == 3 else f"{root} / {start//3}",
                )
            )
        if start + 3 < len(people):
            ui.append(chip("Next", 1051, 639, 121, f"{root} / {2+start//3}"))
        screen(route, book["display"] + " · Cast", "Library", ui, base.copy())


def reader_screens(book, meta, screen):
    root = "TV contents " + book["id"]
    if meta.get("guide"):
        from chapter_guide import guide_screens

        guide_screens(book, meta, screen)
        root = "All sections " + book["id"]
    read = "TV read " + book["id"]
    sections = meta["sections"]
    ui = [
        label(book["display"], 53, 112, 1110, GOLD),
        text("Chapters", 49, 143, 1165, 52, WHITE, 540, True),
    ]
    # The remote preview fills this reusable page with any five adjacent chapters.
    for j in range(min(5, len(sections))):
        layers = [
            rect("Chapter row", 0, 0, 1170, 61, "#202329", 9),
            text(str(j + 1).zfill(2), 17, 19, 44, 16, GOLD),
            text(short(sections[j]["title"], 78), 74, 14, 1020, 23, WHITE, 550),
            icon("next", 1123, 19, 18, MUTED),
        ]
        ui.append(
            frame(
                "Chapter slot " + str(j + 1),
                53,
                232 + j * 73,
                1170,
                61,
                layers,
                CLEAR,
                9,
                "TV chapter slot " + str(j),
                j == 0,
            )
        )
    if len(sections) > 5:
        ui.append(chip("Previous page", 52, 634, 171, "TV previous"))
        ui.append(chip("Next page", 1036, 634, 171, "TV next"))
    screen(root, book["display"] + " · Chapters", "Library", ui)
    # The browser renders the changing word as live type. Pen keeps an editable paused composition.
    screen(
        read,
        book["display"] + " · TV reader",
        "Library",
        [
            text(book["display"], 53, 50, 1140, 24, MUTED),
            text("Paused", 54, 94, 1170, 18, GOLD),
            dict(
                text(meta.get("word", "Read"), 53, 305, 1174, 84, WHITE, 530, True),
                textAlign="center",
            ),
            chip("Play", 53, 609, 105, "TV toggle", True),
            text("Speed    ↑  ↓         Step    ←  →", 180, 619, 690, 18, MUTED),
        ],
        chrome=False,
    )
