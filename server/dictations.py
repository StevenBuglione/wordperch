"""Durable, idempotent jobs for recordings delivered by a backgrounded phone."""
import json
import sqlite3
import threading
import time
from notebook import NOTE_ID, assistant, AssistantError
from voice import MIN_CLIP_BYTES, SAMPLE_RATE, transcribe

MAX_PCM = 120 * SAMPLE_RATE * 2
MAX_HEADER = 32000


class Dictations:
    def __init__(self, path, vault, executable, model):
        self.path, self.vault, self.executable, self.model = path, vault, executable, model
        self.wake = threading.Event()
        with self.connect() as db:
            db.execute("""CREATE TABLE IF NOT EXISTS dictations (
                id TEXT PRIMARY KEY, meta TEXT NOT NULL, pcm BLOB, status TEXT NOT NULL,
                attempts INTEGER DEFAULT 0, after INTEGER DEFAULT 0)""")
        threading.Thread(target=self.work, name="wordperch-dictation", daemon=True).start()

    def connect(self):
        return sqlite3.connect(self.path, timeout=15)

    def status(self, key):
        with self.connect() as db:
            row = db.execute("SELECT status FROM dictations WHERE id=?", (key,)).fetchone()
        return {"status": row[0] if row else "missing"}

    def submit(self, key, payload):
        length = int.from_bytes(payload[:4], "big")
        if not 0 < length <= MAX_HEADER or not NOTE_ID.fullmatch(key):
            raise ValueError("Invalid recording metadata")
        meta = json.loads(payload[4:4 + length])
        pcm = payload[4 + length:]
        if meta["id"] != key or not NOTE_ID.fullmatch(meta["operation"]) or len(pcm) % 2 or not MIN_CLIP_BYTES <= len(pcm) <= MAX_PCM:
            raise ValueError("Invalid recording")
        if not self.executable or not self.model:
            return 503, {"error": "Set up local transcription on your Wordperch gateway."}
        with self.connect() as db:
            db.execute("BEGIN IMMEDIATE")
            known = db.execute("SELECT status FROM dictations WHERE id=?", (key,)).fetchone()
            if not known:
                size, = db.execute("SELECT COALESCE(SUM(length(pcm)), 0) FROM dictations").fetchone()
                if size + len(pcm) > 256 * 1024 * 1024:
                    return 503, {"error": "The transcription queue is full. Your recording stays on iPhone."}
                db.execute("INSERT INTO dictations (id,meta,pcm,status) VALUES (?,?,?,'queued')",
                           (key,json.dumps(meta),pcm))
            elif known[0] == "failed":
                db.execute("UPDATE dictations SET status='queued', attempts=0, after=0 WHERE id=?", (key,))
        self.wake.set()
        return 202, self.status(key)

    def process_next(self):
        with self.connect() as db:
            row = db.execute(
                "SELECT id, meta, pcm, attempts FROM dictations WHERE status='queued' AND after<=? ORDER BY rowid LIMIT 1",
                (time.time(),)
            ).fetchone()
        if not row:
            return False
        key, meta, pcm, attempts = row
        try:
            text = transcribe(pcm, self.executable, self.model, dictation=True)
            if not text.strip():
                raise ValueError("Empty transcription")
            note = {**json.loads(meta), "text":text, "original":text}
            try:
                edited = assistant("note-polish", note["quote"], text, note.get("model"))
            except (AssistantError, ValueError, KeyError, OSError):
                edited = None
            if edited:
                note.update(text=edited["body"], suggestedFrom=edited["body"] if edited["suggestion"] else "",
                            suggestion=edited["suggestion"], citation=edited["citation"])
            status, _ = self.vault.save(note)
            if status != 200:
                raise ValueError("Conflicting note")
        except Exception:
            with self.connect() as db:
                db.execute("UPDATE dictations SET status=?, attempts=?, after=? WHERE id=?",
                           ("failed" if attempts >= 2 else "queued", attempts + 1, time.time() + 30, key))
        else:
            with self.connect() as db:
                db.execute("UPDATE dictations SET status='saved', pcm=NULL WHERE id=?", (key,))
        return True

    def work(self):
        while True:
            try:
                if self.process_next():
                    continue
            except sqlite3.Error:
                pass
            self.wake.wait(5)
            self.wake.clear()
