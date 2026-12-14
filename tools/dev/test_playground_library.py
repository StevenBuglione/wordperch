"""Run with python3 -I tools/dev/test_playground_library.py. Uses only a temporary database."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import importlib.util
import os
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory
from unittest import TestCase, main, mock
from contextlib import closing

spec = importlib.util.spec_from_file_location("preview", Path(__file__).with_name("playground-library.py"))
preview = importlib.util.module_from_spec(spec)
spec.loader.exec_module(preview)


class PreviewTest(TestCase):
    def test_only_pinned_loopback_provider_can_be_inherited(self):
        names = ["OPENAI_API_KEY", "KAVITA_API_KEY", "CODEX_HOME", "WORDPERCH_CODEX_CLI_BIN",
                 "JAVA_TOOL_OPTIONS", "WORDPERCH_RELAY_URL", "WORDPERCH_PUSH_KEY", "WORDPERCH_PUBLIC_ORIGIN",
                 "WORDPERCH_LOCAL_OLLAMA_PINS", "WORDPERCH_LOCAL_OLLAMA_ORIGIN", "WORDPERCH_LOCAL_OLLAMA_MODEL",
                 "WORDPERCH_PLUGINS_DIR", "WORDPERCH_INTELLIGENCE", "WORDPERCH_CONNECTOR_DEMO", "WORDPERCH_PLAN_TRIAL", "HOME", "OLLAMA_HOST"]
        with mock.patch.dict(os.environ, {name: "forbidden" for name in names}):
            os.environ["WORDPERCH_PREVIEW_ASK"] = "local"
            env = preview.preview_environment("empty-folder")
            self.assertNotIn("forbidden", env.values())
            self.assertEqual("127.0.0.1", env["WORDPERCH_BIND_ADDRESS"])
            self.assertEqual("http://127.0.0.1:11434", env["WORDPERCH_LOCAL_OLLAMA_ORIGIN"])
            self.assertEqual("empty-folder", env["WORDPERCH_PLUGINS_DIR"])
            os.environ["WORDPERCH_PREVIEW_ASK"] = "off"
            self.assertFalse(any("OLLAMA" in key for key in preview.preview_environment("empty-folder")))

    def test_preview_provider_grant_isolated(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            state = root / ".dev-stack-playground"
            path = state / "state" / "wordperch.sqlite3"
            path.parent.mkdir(parents=True)
            env = {"WORDPERCH_LOCAL_OLLAMA_MODEL": "preview", "WORDPERCH_LOCAL_OLLAMA_DIGEST": "pin"}
            with mock.patch.multiple(preview, ROOT=root, STATE=state), closing(sqlite3.connect(path)) as db:
                db.executescript("""
                    CREATE TABLE library_reader(id,active,connection_id);
                    INSERT INTO library_reader VALUES ('reader',1,1),('other',1,1),('old',0,1),('different',1,2);
                    CREATE TABLE library_active_source(connection_id);
                    INSERT INTO library_active_source VALUES (1);
                    CREATE TABLE local_provider_grant(principal_id,profile,granted_at,can_schedule,PRIMARY KEY(principal_id,profile));
                """)
                for name in ["reader", "reader", "old", "different"]:
                    preview.preview_grant({"id": name}, env)
                preview.preview_grant({"id": "other"}, {})
                self.assertEqual([("reader", "preview@pin", 0)], db.execute(
                    "SELECT principal_id,profile,can_schedule FROM local_provider_grant").fetchall())
                with mock.patch.object(preview, "ROOT", root / "outside"), self.assertRaises(RuntimeError):
                    preview.preview_grant({"id": "other"}, env)


if __name__ == "__main__":
    main()
