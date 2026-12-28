"""Build the demo shelf from pinned plain text editions, offline once fetched."""
import hashlib
from pathlib import Path
import re

from one_sitting import books

SHELF = (
    (11, "Alice’s Adventures in Wonderland", "Lewis Carroll", ("0x19394a", "0x24847c"),
     r"^CHAPTER [IVX]+\.\n(.+)$", 12, "01b38ea4c710a84bc18d0bd41271a5a1a92b94e97b2812f4dece97d4a694725e"),
    (84, "Frankenstein", "Mary Shelley", ("0x241a3d", "0x71578a"),
     r"^((?:Letter|Chapter) [0-9]+)$", 28, "2b97b7f8aad508649481d8dd4f6b54f9b965ddb3ba634e9151c815f537b49e42"),
    (1661, "The Adventures of Sherlock Holmes", "Arthur Conan Doyle", ("0x521d25", "0xaf6432"),
     r"^[IVX]+\. (.+)$", 12, "922e2a12ccb43a4c9544c260b2166c6ad2097aeb5957faeee113f173bb857cd0"),
)


def chapters(text, pattern, count):
    story, end, _ = text.partition("*** END OF THE PROJECT GUTENBERG EBOOK")
    parts = re.split(pattern, story, flags=re.MULTILINE)
    if not end or len(parts) != 1 + count * 2:
        raise ValueError("Unexpected edition or chapter count")
    for title, body in zip(parts[1::2], parts[2::2], strict=True):
        paragraphs = [" ".join(p.split()) for p in re.split(r"\n\s*\n", body.strip())]
        yield title.strip(), books.paragraphs(paragraphs)


def make(cache: Path, folder: Path):
    cache.mkdir(parents=True, exist_ok=True)
    folder.mkdir()
    for number, title, author, colours, pattern, count, digest in SHELF:
        source = cache / f"{number}.txt"
        if not source.is_file():
            raise FileNotFoundError(f"Prepare {source} first. See docs/contributing/demo.md")
        raw = source.read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError(f"Review the changed edition of {title} before updating its digest")
        text = raw.decode("utf-8-sig").replace("\r\n", "\n")
        cover = books.drawn(folder.parent / f"{number}.jpg", title, author, colours)
        books.epub(folder / f"{number}.epub", title, author, chapters(text, pattern, count), cover,
                   description=f"{title} by {author}. WordPerch demo edition.")


def allowed(method, path):
    if any(text in path for text in ("%", "..", "//", "\\")):
        return False
    if path.startswith("/reader/"):
        return method in ("GET", "HEAD")
    if not path.startswith("/api/v2/"):
        return False
    route = path[8:]
    if any(part in route.split("/") for part in ("admin", "plugins", "ai", "voice", "providers", "keys", "account", "intelligence")):
        return False
    if method in ("GET", "HEAD"):
        return route in ("devices", "devices/now", "setup") or route.split("/")[0] in {"me", "books", "editions", "home", "library", "search", "version"}
    if method == "PUT":
        return route == "me/preferences" or bool(re.fullmatch(r"editions/[^/]+/progress", route))
    if method == "POST":
        return bool(re.fullmatch(r"books/[^/]+/(prepare|bookmarks|notes)|editions/[^/]+/(read-ranges(/writer)?|chapters/complete)", route))
    return method == "DELETE" and bool(re.fullmatch(r"editions/[^/]+/read-ranges/writer/[0-9]+", route))
