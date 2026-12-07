from pathlib import Path
from tempfile import TemporaryDirectory
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch
import unittest
import uuid

from notebook import Vault
from tv_live import LiveError
from tv_workspace import Workspace


def identifier():
    return str(uuid.uuid4())


class LiveTests(unittest.TestCase):
    def setUp(self):
        self.temp = TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.db = self.root / "notes.sqlite"
        self.vault = Vault(self.root, self.db)
        self.catalog = lambda: {"75": {"title": "◔ Dune - Dune"}}
        self.workspace = Workspace(self.db, self.catalog, self.vault.list, vault=self.vault)
        self.display, self.id, self.owner = (identifier() for _ in range(3))
        self.anchor = {"title": "Dune", "chapter": "Chapter 3", "edition": "original",
                       "quote": "An exact passage from that chapter.", "position": 220}
        self.poll()
        self.send("open", anchor=self.anchor)

    def poll(self, display=None, workspace=None):
        return (workspace or self.workspace).display(
            {"tab": "Library", "snapshot": True, "displayId": display or self.display})["live"]

    def send(self, action, **args):
        return self.workspace.conversation({"action": action, "id": self.id, "owner": self.owner, **args})

    def remote(self, action, **args):
        return self.workspace.conversation({"action": action, "id": self.id, "display": self.display, **args}, remote=True)

    def test_typed_draft_save_undo_and_restart(self):
        draft = self.send("draft", version=0, original="I thought this was about family", body="My theory is that family shaped the decision.")
        self.send("stage", turn=2, stage="speaking", caption="Here is what I heard.")
        self.send("stage", turn=1, stage="audio-unavailable", caption="Old failure")
        self.assertEqual(self.poll()["stage"], "speaking")
        self.assertNotIn("owner", self.poll())
        self.assertEqual(self.vault.list(), [])
        result = self.remote("save", version=draft["draftVersion"])
        note, = self.vault.list()
        self.assertEqual(note["bookId"], "75")
        self.assertEqual(note["quote"], self.anchor["quote"])
        self.assertEqual(note["original"], "I thought this was about family")
        self.assertEqual(result["draft"]["receipt"], "Saved to Dune, Chapter 3.")
        with self.assertRaisesRegex(LiveError, "draft changed"):
            self.remote("save", version=draft["draftVersion"])
        restart = Workspace(self.db, self.catalog, self.vault.list, vault=self.vault)
        self.assertEqual(self.poll(workspace=restart)["draft"]["state"], "saved")
        restored = self.remote("undo", version=result["draftVersion"])
        self.assertEqual(restored["draft"]["state"], "draft")
        self.assertEqual(self.vault.list(), [])
        self.assertNotEqual(restored["draft"]["id"], note["id"])

    def test_competing_save_and_display_privacy(self):
        draft = self.send("draft", version=0, original="Thought", body="Thought")
        other = identifier()
        self.assertIsNone(self.poll(other))
        with self.assertRaisesRegex(LiveError, "another device"):
            self.workspace.conversation({"action": "save", "id": self.id, "display": other, "version": 1}, remote=True)
        with self.assertRaisesRegex(LiveError, "on one TV"):
            self.send("open", id=identifier(), anchor=self.anchor)
        with ThreadPoolExecutor(2) as executor:
            jobs = [executor.submit(self.remote, "save", version=draft["draftVersion"]) for _ in range(2)]
        for job in jobs:
            if job.exception():
                self.assertIsInstance(job.exception(), LiveError)
        self.assertEqual(len(self.vault.list()), 1)
        self.remote("dismiss")
        self.assertIsNone(self.poll())

    def test_undo_preserves_subsequent_edits(self):
        self.send("draft", version=0, original="Thought", body="Thought")
        state = self.remote("save", version=1)
        note, = self.vault.list()
        self.vault.save({**note, "operation": identifier(), "text": "Edited on iPhone"})
        result = self.remote("undo", version=state["draftVersion"])
        self.assertEqual(result["draft"]["state"], "saved")
        self.assertIn("edited", result["draft"]["receipt"])
        self.assertEqual(self.vault.list()[0]["text"], "Edited on iPhone")

    def test_retry_after_vault_commit_and_before_publishing_receipt(self):
        class Interrupted(Exception):
            pass

        self.send("draft", version=0, original="Thought", body="Thought")
        real_save = self.vault.save

        def save_and_interrupt(data):
            real_save(data)
            raise Interrupted

        with patch.object(self.vault, "save", side_effect=save_and_interrupt):
            with self.assertRaises(Interrupted):
                self.remote("save", version=1)
        self.assertEqual(self.poll()["draft"]["state"], "saving")
        note, = self.vault.list()
        restart = Workspace(self.db, self.catalog, self.vault.list, vault=self.vault)
        clock = restart.live.clock
        restart.live.clock = lambda: clock() + 16
        recovered = self.poll(workspace=restart)
        self.assertEqual(recovered["draft"]["state"], "saved")
        self.assertNotIn("pendingAt", recovered)
        self.assertEqual(self.vault.list(), [note])


if __name__ == "__main__":
    unittest.main()
