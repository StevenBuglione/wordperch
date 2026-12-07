"""Paired TV conversation state and durable draft operations."""
import json
import re
import sqlite3
import time
import unicodedata
import uuid

from notebook import NOTE_ID


class LiveError(ValueError):
    def __init__(self, message, status=400):
        super().__init__(message)
        self.status = status


def identifier(value):
    if not isinstance(value, str) or not NOTE_ID.fullmatch(value):
        raise LiveError("Invalid conversation identifier.")
    return value


def reading_anchor(data):
    anchor = data.get("anchor")
    if not isinstance(anchor, dict):
        raise LiveError("Open a book before starting a reading conversation.")
    values = {key: bounded(anchor.get(key), limit) for key, limit in
              (("title", 300), ("edition", 160), ("chapter", 200), ("quote", 4000))}
    position = anchor.get("position")
    if not all(values[key] for key in ("title", "edition", "chapter")) or type(position) is not int or position < 0:
        raise LiveError("Open a book and chapter before starting a reading conversation.")
    return {**values, "position": position}


def bounded(value, limit):
    if not isinstance(value, str) or len(value) > limit:
        raise LiveError("Invalid conversation text.")
    return value.strip()


def catalog_title(value):
    value = unicodedata.normalize("NFKC", value).lstrip(" ◑◔◕⭘◯●○").strip()
    left, separator, right = value.rpartition(" - ")
    if separator and re.match(re.escape(right.casefold()) + r"(?:$|[:(,])", left.casefold()):
        value = left
    return value.casefold()


class LiveConversation:
    OPERATION_LEASE_SECONDS = 15

    def __init__(self, connection, catalog, vault, *, clock=time.time):
        self.connection, self.catalog, self.vault, self.clock = connection, catalog, vault, clock

    def table(self, db):
        db.execute("""CREATE TABLE IF NOT EXISTS tv_live(
            id TEXT PRIMARY KEY, display TEXT NOT NULL, touched REAL NOT NULL,
            content TEXT NOT NULL)""")

    def snapshot(self, display):
        with self.connection() as db:
            self.table(db)
            row = db.execute("SELECT id,content FROM tv_live WHERE display=? ORDER BY touched DESC LIMIT 1", (display,)).fetchone()
        if not row:
            return None
        value = json.loads(row[1])
        if value["expires"] <= self.clock() or not value["open"]:
            return None
        if self.needs_recovery(value):
            value = self.recover(row[0], display)
            if not value or not value["open"]:
                return None
        return self.public(value)

    @staticmethod
    def public(value):
        return {key: item for key, item in value.items() if key not in {"anchor", "owner", "expires", "original", "pendingAt"}}

    def needs_recovery(self, value):
        return (self.vault is not None and value.get("draft", {}).get("state") in {"saving", "undoing"}
                and self.clock() - value.get("pendingAt", 0) >= self.OPERATION_LEASE_SECONDS)

    def recover(self, key, display):
        with self.connection() as db:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT content FROM tv_live WHERE id=? AND display=?", (key, display)).fetchone()
            if not row:
                return None
            value = json.loads(row[0])
            if not self.needs_recovery(value):
                return value
            value["pendingAt"] = self.clock()
            db.execute("UPDATE tv_live SET content=? WHERE id=?", (json.dumps(value, ensure_ascii=False), key))
        draft = value["draft"]
        action = "save" if draft["state"] == "saving" else "undo"
        return self.finish(key, action, draft, value["anchor"], value.get("original", ""), display=display)

    def update(self, data, displays, *, remote=False):
        action = data.get("action")
        if action == "status":
            key, owner = identifier(data.get("id")), identifier(data.get("owner"))
            if remote:
                raise LiveError("This action starts on the glasses.", 403)
            with self.connection() as db:
                self.table(db)
                row = db.execute("SELECT content,display FROM tv_live WHERE id=?", (key,)).fetchone()
            if not row:
                raise LiveError("That TV conversation is unavailable.", 404)
            value = json.loads(row[0])
            if value["owner"] != owner:
                raise LiveError("This conversation belongs to another device.", 403)
            if row[1] and self.needs_recovery(value):
                value = self.recover(key, row[1])
            if not row[1] or value is None:
                raise LiveError("A newer conversation is open on the TV.", 409)
            return self.public(value)
        signal = None
        if action == "open":
            if remote:
                raise LiveError("Start the conversation from the glasses.", 403)
            owner = identifier(data.get("owner"))
            key = identifier(data.get("id"))
            if len(displays) != 1:
                raise LiveError("Open Wordperch on one TV to start a conversation.", 409)
            display = next(iter(displays))
            anchor = reading_anchor(data)
            title, chapter, quote = (anchor[k] for k in ("title", "chapter", "quote"))
            book_key = bounded(data.get("bookId", ""), 64)
            catalog = self.catalog()
            if catalog_title(catalog.get(book_key, {}).get("title", "")) != catalog_title(title):
                matches = [key for key, entry in catalog.items() if catalog_title(entry.get("title", "")) == catalog_title(title)]
                book_key = matches[0] if len(matches) == 1 else ""
            value = {"id": key, "owner": owner, "display": display, "anchor": {**anchor, "bookId": book_key},
                     "name": bounded(data.get("name", "Jeff"), 40) or "Jeff", "version": 0, "turn": 0,
                     "stage": "connecting", "caption": "", "book": title, "bookId": book_key,
                     "chapter": chapter, "source": quote, "history": [],
                     "expires": self.clock() + 1800, "open": True}
        else:
            key = identifier(data.get("id"))
            owner = identifier(data.get("display") if remote else data.get("owner"))
            display = None

        with self.connection() as db:
            self.table(db)
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT content,display,touched FROM tv_live WHERE id=?", (key,)).fetchone()
            if row:
                saved = json.loads(row[0])
                if saved["display" if remote else "owner"] != owner:
                    raise LiveError("This conversation belongs to another device.", 403)
                if not row[1]:
                    raise LiveError("A newer conversation is open on the TV.", 409)
                if action == "open":
                    return self.public(saved)
                value = saved
                display = value["display"]
                if display not in displays and not remote and action != "dismiss":
                    raise LiveError("The TV is disconnected. Your draft is still available.", 409)
                if value["expires"] <= self.clock():
                    raise LiveError("This TV conversation has ended.", 409)
                if action in {"save", "undo", "draft", "discard"} and data.get("version") != value.get("draftVersion", 0):
                    raise LiveError("The draft changed. Review the current version first.", 409)
                if remote and action not in {"save", "undo", "discard", "dismiss"}:
                    raise LiveError("This action starts on the glasses.", 403)
                if not value["open"] and action != "dismiss":
                    return self.public(value)
                signal = self.apply(value, action, data)
            elif action != "open":
                raise LiveError("That TV conversation is unavailable.", 404)
            else:
                # A new, explicit session replaces any previous session on this display.
                db.execute("DELETE FROM tv_live WHERE touched < ?", (self.clock() - 86400,))
                db.execute("UPDATE tv_live SET display='' WHERE display=?", (display,))
                value["draftVersion"] = 0
            value["expires"] = self.clock() + 1800
            value["version"] += 1
            db.execute("INSERT INTO tv_live VALUES (?,?,?,?) ON CONFLICT(id) DO UPDATE SET "
                       "content=excluded.content,touched=excluded.touched",
                       (key, display, self.clock(), json.dumps(value, ensure_ascii=False)))

        if signal is not None:
            # Vault writes are idempotent and happen before publishing the receipt.
            return self.finish(key, *signal)
        return self.public(value)

    def apply(self, value, action, data):
        if action == "stage":
            turn = data.get("turn")
            stage = data.get("stage")
            if type(turn) is not int or turn < value["turn"]:
                return
            if stage not in {"connecting", "listening", "thinking", "answer", "speaking", "audio-unavailable"}:
                raise LiveError("Invalid conversation phase.")
            if turn != value["turn"]:
                value.pop("visual", None)
            value.update(turn=turn, stage=stage)
            if "caption" in data:
                value["caption"] = bounded(data["caption"], 6500)
            if "question" in data:
                question = bounded(data["question"], 1000)
                if not value["history"] or value["history"][-1].get("turn") != turn:
                    value["history"] = [*value["history"][-9:], {"turn": turn, "question": question, "reply": value["caption"]}]
            if "source" in data:
                value["evidence"] = bounded(data["source"], 4000)
            return
        if action == "visual":
            if data.get("turn") != value["turn"]:
                return
            sections = data.get("sections")
            if data.get("layout") not in {"sequence", "comparison"} or not isinstance(sections, list) or not 1 <= len(sections) <= 3:
                raise LiveError("Invalid conversation layout.")
            if any(not isinstance(part, dict) for part in sections):
                raise LiveError("Invalid conversation section.")
            value["visual"] = {"layout": data["layout"], "heading": bounded(data.get("heading", ""), 84),
                               "sections": [{key: bounded(part.get(key), length) for key, length in
                                             (("label", 84), ("body", 1500), ("evidence", 900))} for part in sections]}
            return
        if action == "dismiss":
            value["open"] = False
            return
        draft = value.get("draft")
        if action == "draft":
            if draft and draft.get("state") in {"saving", "undoing"}:
                raise LiveError("Wait for the current note operation.", 409)
            original = bounded(data.get("original"), 5000)
            body = bounded(data.get("body"), 6000)
            if not body or not original:
                raise LiveError("Dictate a thought first.")
            edit = draft and draft["state"] == "draft"
            if not edit and data.get("anchor"):
                anchor = reading_anchor(data)
                if anchor["edition"] != value["anchor"]["edition"] or anchor["title"] != value["anchor"]["title"]:
                    raise LiveError("Open a conversation for that book before filing this note.", 409)
                value["anchor"] = {**anchor, "bookId": value["anchor"]["bookId"]}
                value.update(chapter=anchor["chapter"], source=anchor["quote"])
            draft_id = identifier(data["draftId"]) if data.get("draftId") else str(uuid.uuid4())
            value["draft"] = {"id": draft["id"] if edit else draft_id, "body": body,
                              "headline": bounded(data.get("headline", ""), 84) or " ".join(body.split()[:9])[:84],
                              "state": "draft"}
            value["original"] = draft and value.get("original", original) if edit else original
            value["draftVersion"] += 1
            return
        if action == "discard" and draft and draft["state"] == "draft":
            value.pop("draft")
            value.pop("original", None)
            value["draftVersion"] += 1
            return
        if action == "save" and draft and draft["state"] == "draft":
            if self.vault is None:
                raise LiveError("The notebook is unavailable.", 503)
            draft["operation"] = draft.get("operation") or draft["id"]
            draft["state"] = "saving"
            value["pendingAt"] = self.clock()
            return "save", dict(draft), dict(value["anchor"]), value.get("original", "")
        if action == "undo" and draft and draft["state"] == "saved":
            draft["state"] = "undoing"
            value["pendingAt"] = self.clock()
            return "undo", dict(draft), dict(value["anchor"]), value.get("original", "")
        raise LiveError("That note action is no longer available.", 409)

    def finish(self, key, action, draft, anchor, original, *, display=None):
        error = None
        try:
            if action == "save":
                code, _ = self.vault.save({**anchor, "id": draft["id"], "operation": draft["operation"],
                                               "text": draft["body"], "headline": draft["headline"],
                                               "original": original, "structured": True, "created": int(self.clock() * 1000)})
                if code != 200:
                    error = "The notebook has a newer revision."
            else:
                if not self.vault.undo_initial_structured(draft["id"], draft["operation"]):
                    error = "This note was edited after it was saved."
        except (OSError, sqlite3.Error, ValueError):
            error = "Couldn’t reach the notebook. Try again."

        with self.connection() as db:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT content,display FROM tv_live WHERE id=?", (key,)).fetchone()
            if row is None or (display is not None and row[1] != display):
                return None
            value = json.loads(row[0])
            state = value["draft"]
            if (state["id"], state["state"], state.get("operation")) != (draft["id"], draft["state"], draft["operation"]):
                return value if display is not None else self.public(value)
            value.pop("pendingAt", None)
            if action == "save":
                state["state"] = "draft" if error else "saved"
            elif error:
                state["state"] = "saved"
            else:
                state.update(id=str(uuid.uuid4()), state="draft")
                state.pop("operation", None)
            state["receipt"] = error or (f'Saved to {anchor["title"]}, {anchor["chapter"]}.' if action == "save" else "Save undone. Your draft is still here.")
            value["draftVersion"] += 1
            if not error:
                value["notesChanged"] = value.get("notesChanged", 0) + 1
            value["version"] += 1
            db.execute("UPDATE tv_live SET content=?,touched=? WHERE id=?",
                       (json.dumps(value, ensure_ascii=False), self.clock(), key))
        return value if display is not None else self.public(value)
