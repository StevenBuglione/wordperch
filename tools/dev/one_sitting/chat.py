"""A finished conversation with the five pictures, a table and a cited sentence, written as the server keeps one. No AI made it."""
import json
from pathlib import Path
import time
from uuid import uuid4

CARDS = Path(__file__).resolve().parents[3] / "tests/fixtures/cards/stage.json"
CATALOG = "https://wordperch.app/a2ui/stage/1"
AROUND = {
    "Passage": ("What did Jory tell her about the stairs?", "He told her to count, and he meant it.", "She remembers it later, when there is one step too few."),
    "Edge": ("Where does the key come up?", "It appears early and then goes quiet.", "Watch for it when Jory asks how she slept."),
    "Ties": ("Who is hiding what from whom?", "Two people are keeping something from each other.", "Only one of them knows that the other knows."),
    "Place": ("Where does the stair go?", "It runs from the lamp house down to the water.", "The last part is only there at low tide."),
    "Count": ("How fast do the gulls grow?", "They double every spring.", "That is why the steps look white from the ferry."),
}
TABLE = """Here they are side by side.

| Who | What they keep | From whom |
| --- | --- | --- |
| Mara | The key | Jory |
| Jory | What her mother said | Mara |
| The sea | One step | Everybody |

The last row is the one to remember."""


def picture(card, where):
    root = {"id": "root", "component": card["card"], **{name: {"@path": f"/{name}"} for name in card["data"]}}
    create = {"surfaceId": card["card"].lower(), "catalogId": CATALOG, "components": [root], "dataModel": {**card["data"], "ask": None}}
    return {"type": "card", "kind": "picture", "data": {
        "surface": card["card"].lower(), "source": "quoted" if where else "reading", "plain": card["plain"],
        "messages": [{"version": "1.0", "createSurface": create}], **(where or {})}}


def prepare(desk, title):
    edition, parts = desk.text(title)
    book, now = desk.books[title], int(time.time()) * 1000
    cards = {card["card"]: card for card in json.loads(CARDS.read_text())["cards"] if card["book"] == "novel"}
    turns = [(asked, [{"type": "text", "text": before}, picture(cards[kind], cited(parts, edition) if kind == "Passage" else None),
                      {"type": "text", "text": after}], before) for kind, (asked, before, after) in AROUND.items()]
    turns.append(("Put that in a table, please.", [{"type": "text", "text": TABLE}], "Here they are side by side."))
    thread = str(uuid4())
    provider = {"id": "made-up", "label": "Written by hand", "monogram": "W", "account": "no AI", "model": "Made up"}
    rows = [("INSERT INTO ai_thread(id, principal_id, title, mode, book_id, book_title, pinned, archived, created_at, updated_at, last_line)"
             " VALUES(?,?,?,'ask',?,?,1,0,?,?,?)", (thread, desk.id, "The stairs, in pictures", book, title, now - 600_000, now - 60_000, turns[-1][2]))]
    for n, (asked, answer, line) in enumerate(turns):
        for k, (role, said, text) in enumerate((("reader", [{"type": "text", "text": asked}], asked), ("assistant", answer, line))):
            rows.append(("INSERT INTO ai_message(id, thread_id, principal_id, role, parts, text, provider, created_at, seq) VALUES(?,?,?,?,?,?,?,?,?)",
                         (str(uuid4()), thread, desk.id, role, json.dumps(said, ensure_ascii=False), text,
                          json.dumps(provider) if k else None, now - 500_000 + (n * 2 + k) * 1000, n * 2 + k + 1)))
    for sql, values in rows:
        desk.server.rows(sql, *values)


def cited(parts, edition):
    """Where the quoted sentence stands in the book, so that the picture leads there."""
    begins, ends = "“Count them going down,”", "“for the sea counts them coming up.”"
    href, text = next((href, text) for href, text in parts if begins in text)

    def at(place):
        return len(text[:place].encode("utf-16-le")) // 2
    start, end = text.index(begins), text.index(ends) + len(ends)
    return {"chapter": 3, "quote": text[start:end], "place": {"href": href, "start": at(start), "end": at(end)}}
