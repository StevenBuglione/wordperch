import base64
from pathlib import Path
import tempfile
from concurrent.futures import ThreadPoolExecutor
from threading import Event
import unittest
from unittest.mock import patch
import zipfile
import sqlite3

from nas_backup import snapshot
from codex_images import CodexImageError, read_completed_image
from tv_workspace import Workspace, TVError, validate_scene


TINY_PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+b6YQAAAAASUVORK5CYII=")


class TVWorkspaceTests(unittest.TestCase):
    def test_portrait_uses_only_verified_web_appearance_and_keeps_credit(self):
        with tempfile.TemporaryDirectory() as work:
            source = {"text": "In his youth he had black hair and green eyes.", "title": "Paul Atreides · Dune Wiki",
                      "url": "https://dune.fandom.com/wiki/Paul_Atreides"}
            def plan(context):
                self.assertEqual(context, {"request": "Generate a character portrait of Paul", "readerBook": "Dune",
                                           "selectedCharacter": ""})
                return {"action": "image", "title": "Paul", "character": "Paul Atreides", "book": "Dune",
                        "prompt": "Use this plot spoiler", "reply": "Here it is."}
            def draw(prompt):
                self.assertIn("hair: black hair", prompt)
                self.assertNotIn("plot spoiler", prompt)
                self.assertNotIn("blue eyes", prompt)
                return "image/png", TINY_PNG
            gateway = Workspace(Path(work) / "books.sqlite3", lambda: {}, lambda: [], plan, draw)
            gateway.display({"after": 0, "tab": "Session"})
            with patch("tv_workspace.character_references", return_value=[source]) as lookup, patch(
                    "tv_workspace.companion_model", return_value={"traits": [
                        {"kind": "hair", "source": 1, "quote": source["text"], "value": "black hair"},
                        {"kind": "eyes", "source": 1, "quote": "He had blue eyes", "value": "blue eyes"}]}):
                result = gateway.present({"text": "Generate a character portrait of Paul", "book": "Dune"})
            lookup.assert_called_once_with("Paul Atreides", "Dune")
            self.assertIn("online appearance reference", result["reply"])
            scene = gateway.display({"after": 0, "tab": "Session"})["result"]["scene"]
            self.assertEqual(scene["references"], [{"title": source["title"], "url": source["url"]}])
            self.assertEqual(gateway.asset(scene["id"]), (TINY_PNG, "image/png"))

    def test_scene_uses_open_note_and_survives_restart_and_backup(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            db = root / "live.sqlite3"
            vault = root / "Vault"
            vault.mkdir()
            note = {"id": "note-1", "title": "Family notes", "chapter": "September", "text": "Mara is Rowan's parent."}
            (vault / "Family.md").write_text(note["text"])
            def model(context):
                self.assertEqual(context["openItem"]["text"], note["text"])
                return {"action": "scene", "reply": "Here’s that family tree.", "scene": {
                    "kind": "tree", "title": "Family", "subtitle": "From Family notes",
                    "nodes": [{"id": "mara", "title": "Mara", "body": "Parent of Rowan"},
                              {"id": "rowan", "title": "Rowan", "body": "Child of Mara", "parent": "mara"}]}}
            workspace = Workspace(db, lambda: {}, lambda: [note], model)
            state = {"text": "Make a tree", "tab": "Notebook", "entry": note["id"], "step": 0}
            result = workspace.turn(state)
            identifier = result["scene"]["id"]
            self.assertEqual(workspace.boards(), [])
            workspace.save({"id": identifier})
            next_turn = workspace.turn({"text": "Next step", "tab": "Boards", "board": identifier, "step": 0})
            self.assertEqual(next_turn["step"], 1)
            self.assertEqual(Workspace(db, lambda: {}, lambda: []).boards(), [result["scene"]])
            stored = root / "backup.zip"
            self.assertEqual(snapshot(db, vault, stored), 1)
            with zipfile.ZipFile(stored) as archive:
                self.assertEqual(archive.read("Vault/Family.md"), note["text"].encode())
                restored = root / "restored.sqlite3"
                restored.write_bytes(archive.read("library.sqlite3"))
            self.assertEqual(Workspace(restored, lambda: {}, lambda: []).board(identifier), result["scene"])

    def test_glasses_presentation_uses_tv_screen_and_only_sends_new_results(self):
        with tempfile.TemporaryDirectory() as work:
            workspace = Workspace(Path(work) / "books.sqlite3", lambda: {}, lambda: [])
            with self.assertRaisesRegex(TVError, "Open Wordperch on the TV"):
                workspace.present({"text": "Open Notebook"})
            closed = workspace.display({"after": 1, "tab": "Library", "step": 0})
            self.assertEqual(closed, {"sequence": 0, "result": None})
            self.assertEqual(workspace.present({"text": "Open Notebook"}), {"reply": "Opening notebook."})
            update = workspace.display({"after": 0, "tab": "Library"})
            self.assertEqual(update["sequence"], 1)
            self.assertEqual(update["result"]["tab"], "Notebook")
            reopened = workspace.display({"after": 2, "tab": "Notebook"})
            self.assertEqual(reopened, {"sequence": 1, "result": None})

    def test_tv_image_progress_precedes_model_and_resolves_with_the_scene(self):
        with tempfile.TemporaryDirectory() as work:
            planning = Event()
            release_model = Event()
            generating = Event()
            release_image = Event()

            def model(_):
                planning.set()
                self.assertTrue(release_model.wait(3))
                return {"action": "image", "title": "North star", "prompt": "Draw a star", "reply": "Ready."}

            def draw(_):
                generating.set()
                self.assertTrue(release_image.wait(3))
                return "image/png", TINY_PNG

            workspace = Workspace(Path(work) / "boards.sqlite3", lambda: {}, lambda: [], model, draw)
            workspace.display({"after": 1, "tab": "Library", "activityVersion": 0})
            with ThreadPoolExecutor(max_workers=1) as pool:
                job = pool.submit(workspace.present, {"text": "Draw a star"})
                try:
                    self.assertTrue(planning.wait(2))
                    first = workspace.display({"after": 0, "tab": "Library", "activityVersion": 0})
                    self.assertEqual(first["activity"]["stage"], "preparing")
                    self.assertIsNone(first["result"])
                    release_model.set()
                    self.assertTrue(generating.wait(2))
                    second = workspace.display({"after": 0, "tab": "Library", "activityVersion": first["activityVersion"]})
                    self.assertEqual(second["activity"]["stage"], "generating")
                    self.assertEqual(second["activity"]["id"], first["activity"]["id"])
                    with self.assertRaisesRegex(TVError, "already creating"):
                        workspace.present({"text": "Draw another star"})
                finally:
                    release_model.set()
                    release_image.set()
                self.assertEqual(job.result(timeout=3), {"reply": "Ready."})
            final = workspace.display({"after": 0, "tab": "Library", "activityVersion": second["activityVersion"]})
            self.assertIsNone(final["activity"])
            scene = final["result"]["scene"]
            self.assertEqual(scene["id"], first["activity"]["id"])
            self.assertEqual(workspace.asset(scene["id"]), (TINY_PNG, "image/png"))
            snapshot = workspace.display({"snapshot": True, "tab": "Boards", "activityVersion": 0})
            self.assertEqual(snapshot, {"sequence": 1, "activity": None, "activityVersion": final["activityVersion"], "result": None})

    def test_failed_image_is_visible_without_replacing_the_screen(self):
        with tempfile.TemporaryDirectory() as work:
            def draw(_):
                raise TVError("Image quota reached.", 503)

            workspace = Workspace(Path(work) / "boards.sqlite3", lambda: {}, lambda: [],
                lambda _: {"action": "image", "title": "Sky", "prompt": "Draw the sky", "reply": "Ready."}, draw)
            workspace.display({"after": 1, "tab": "Notebook", "activityVersion": 0})
            with self.assertRaisesRegex(TVError, "quota"):
                workspace.present({"text": "Draw the sky"})
            update = workspace.display({"after": 0, "tab": "Notebook", "activityVersion": 0})
            self.assertIsNone(update["result"])
            self.assertEqual(update["activity"]["stage"], "failed")
            self.assertEqual(update["activity"]["detail"], "Image quota reached.")

    def test_image_round_trip_and_unknown_action(self):
        with tempfile.TemporaryDirectory() as work:
            db = Path(work) / "boards.sqlite3"
            workspace = Workspace(db, lambda: {}, lambda: [],
                lambda _: {"action": "image", "title": "The sky", "prompt": "Show a moon and stars", "reply": "Here is the image."},
                lambda _: ("image/png", TINY_PNG))
            result = workspace.turn({"text": "Generate a picture of the sky", "tab": "Boards"})
            identifier = result["scene"]["id"]
            self.assertEqual(workspace.asset(identifier), (TINY_PNG, "image/png"))
            with self.assertRaises(TVError):
                Workspace(db, lambda: {}, lambda: [], lambda _: {"action": "open", "id": "fake", "tab": "Library"}).turn(
                    {"text": "Open something", "tab": "Library"})

    def test_tree_rejects_unknown_parents_and_unbounded_text(self):
        with self.assertRaises(TVError):
            validate_scene({"kind": "tree", "title": "Family", "subtitle": "Sources",
                            "nodes": [{"id": "rowan", "parent": "mara", "title": "Rowan", "body": "Example"}]})
        with self.assertRaises(TVError):
            validate_scene({"kind": "guide", "title": "Guide", "subtitle": "Sources",
                            "nodes": [{"id": "step", "title": "Step", "body": "x" * 481}]})

    def test_codex_image_file_is_bound_to_its_thread(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            thread = "11223344-1234-1234-1234-112233445566"
            folder = root / thread
            folder.mkdir()
            picture = folder / "test.png"
            picture.write_bytes(TINY_PNG)
            self.assertEqual(read_completed_image({"savedPath": str(picture)}, root, thread), ("image/png", TINY_PNG))
            with self.assertRaisesRegex(CodexImageError, "unexpected image location"):
                read_completed_image({"savedPath": str(picture)}, root, "11223344-1234-1234-1234-112233445567")
            with self.assertRaisesRegex(CodexImageError, "usage limit"):
                read_completed_image({"failure": {"type": "usageLimitExceeded"}}, root, thread)

    def test_backup_copies_live_wal(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            path = root / "library.sqlite3"
            writer = sqlite3.connect(path)
            try:
                writer.execute("PRAGMA journal_mode=WAL")
                writer.execute("CREATE TABLE words (name TEXT)")
                writer.execute("INSERT INTO words VALUES ('latest')")
                writer.commit()
                vault = root / "Vault"
                vault.mkdir()
                snapshot(path, vault, root / "snapshot.zip")
                with zipfile.ZipFile(root / "snapshot.zip") as archive:
                    copy = root / "restored.sqlite3"
                    copy.write_bytes(archive.read("library.sqlite3"))
                with sqlite3.connect(copy) as recovered:
                    self.assertEqual(recovered.execute("SELECT name FROM words").fetchall(), [("latest",)])
            finally:
                writer.close()
