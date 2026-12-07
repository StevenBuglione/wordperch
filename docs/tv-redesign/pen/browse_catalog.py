"""Publish the private, display-ready subset shared by the scrolling TV shelves."""

from cinematic import eligible_art
from library_design import book_title, note_title, SINGULAR


def browse_catalog(library, notes, boards, resume, assets, readers, asset_dir):
    books = []
    for record in library:
        ident = str(record["id"])
        cover = "cover-" + ident
        item = dict(
            id=ident,
            title=book_title(record["title"]),
            author=record["author"],
            genres=record.get("genres", []),
            cover=cover if cover in assets else "",
        )
        reader = readers.get(ident)
        if reader:
            matched = (
                str(resume.get("id")) == ident
                and resume.get("edition") == reader["edition"]
            )
            offset = resume.get("textOffset", 0) if matched else 0
            art = eligible_art(reader.get("art"), offset)
            people = art.get("people", [])
            hero = art.get("hero") or {}
            feature = hero.get("featureAsset")
            if not any(p["id"] == hero.get("featurePerson") for p in people) or not (
                feature and (asset_dir / (feature + ".webp")).is_file()
            ):
                feature = None
            item.update(
                edition=reader["edition"],
                index=reader["index"] if matched else 0,
                wpm=reader["wpm"],
                wordCount=reader["wordCount"],
                bookmark=matched,
                current=resume.get("chapter", "") if matched else "",
                parts=(reader.get("guide") or {}).get("parts", []),
                sections=[{"title": s["title"], "start": s["start"], "frontMatter": s["frontMatter"]} for s in reader["sections"]],
                feature=feature or hero.get("asset") or "",
                backdrop=hero.get("asset") or "",
                people=[
                    {key: p[key] for key in ("id", "name", "image", "role", "bio", "evidence")}
                    for p in people
                ],
                boards=[
                    b["id"]
                    for b in boards
                    if (s := b.get("source") or {}).get("edition") == reader["edition"]
                    and not s.get("libraryOffsets")
                    and 0 < s.get("cutoff", 0) <= offset
                ],
            )
        books.append(item)
    saved = []
    for b in boards:
        source = b.get("source") or {}
        asset = "art-" + b["id"]
        saved.append(
            dict(
                route="Board " + b["id"],
                title=b.get("title") or "Visual board",
                kind=SINGULAR.get(b.get("kind"), "Board"),
                book=source.get("title", ""),
                chapter=source.get("chapter", ""),
                edition=source.get("edition", ""),
                cutoff=source.get("cutoff", 0),
                art=asset if asset in assets else "",
                type=b.get("kind", ""),
                subtitle=b.get("subtitle", ""),
                nodes=b.get("nodes", []),
            )
        )
    for n in sorted(notes, key=lambda n: -n.get("created", 0)):
        saved.append(
            dict(
                route="Note " + n["id"],
                title=note_title(n),
                kind="Note",
                quote=n.get("quote", "").strip(),
                edition=n.get("edition", ""),
                ideas=n.get("ideas", []),
                question=any(b.get("type") == "question" for b in n.get("blocks", [])),
                body=n.get("text", ""),
                book=n.get("title", ""),
                bookId=n.get("bookId", ""),
                chapter=n.get("chapter", ""),
                art="",
            )
        )
    return dict(
        current=str(resume.get("id", "")),
        books=sorted(books, key=lambda b: b["title"].casefold()),
        saved=saved,
    )
