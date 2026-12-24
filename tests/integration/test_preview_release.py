"""tools/release/preview's server handling on a synthetic Preview folder: no service, build, device or network."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]


class PreviewServer(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        with patch.dict(os.environ, WORDPERCH_PREVIEW_ROOT=str(self.root)):
            self.preview = runpy.run_path(str(ROOT / "tools/release/preview"))
        self.store = self.root / "store"
        self.store.mkdir()
        self.shelf = self.store / "share/wordperch/shelf"
        self.shelf.mkdir(parents=True)
        (self.shelf / "shelf.json").write_text('{"format": 1, "items": [{"id": "lab", "file": "lab.wasm"}]}')
        (self.shelf / "lab.wasm").write_bytes(b"\0asm synthetic plugin")

    def release(self, number, server=True):
        folder = self.root / "releases" / str(number)
        (folder / "server/bin").mkdir(parents=True)
        if server:
            (folder / "rust").symlink_to(self.store)
        return folder

    def select(self, number):
        (self.root / "current").symlink_to(f"releases/{number}")

    def test_keep_reuses_the_previous_server_and_refuses_a_build_without_one(self):
        package = self.preview["package_server"]
        kept = Mock(side_effect=lambda link, target: link.symlink_to(target))
        with patch.dict(package.__globals__, keep_store_path=kept):
            dest = self.root / "releases/3"
            dest.mkdir(parents=True)
            self.assertIn("reused from build 2", package(dest, "keep", self.release(2)))
            kept.assert_called_once_with(dest / "rust", str(self.store))
            self.assertIn('exec "$release/rust/bin/wordperch"', (dest / "server/bin/wordperch").read_text())
            with self.assertRaisesRegex(SystemExit, "pass --server rust"):
                package(self.root / "releases/5", "keep", self.release(4, server=False))
            self.assertEqual(1, kept.call_count)

    def test_a_server_without_its_whole_plugin_shelf_is_never_packaged(self):
        package = self.preview["package_server"]
        with patch.dict(package.__globals__, keep_store_path=lambda link, target: link.symlink_to(target)):
            for number, gone in ((3, self.shelf / "lab.wasm"), (4, self.shelf / "shelf.json")):
                gone.unlink()
                dest = self.root / f"releases/{number}"
                dest.mkdir(parents=True)
                with self.assertRaisesRegex(SystemExit, "doesn't have all its plugins"):
                    package(dest, "keep", self.release(number + 10))
                self.assertFalse((dest / "server").exists())

    def test_ai_programs_get_the_previews_own_podman_or_none(self):
        package = self.preview["package_server"]
        (self.store / "bin").mkdir()
        server = self.store / "bin/wordperch"
        server.write_text('#!/bin/sh\necho "$WORDPERCH_PODMAN|$XDG_RUNTIME_DIR|$WORDPERCH_SHELF_ENABLED"\n')
        server.chmod(0o700)
        with patch.dict(package.__globals__, keep_store_path=lambda link, target: link.symlink_to(target)):
            dest = self.root / "releases/3"
            dest.mkdir(parents=True)
            package(dest, "keep", self.release(2))
        started = lambda: subprocess.run([str(dest / "server/bin/wordperch")], env={"PATH": os.environ["PATH"],
                                         "XDG_RUNTIME_DIR": "/run/user/1"}, capture_output=True, text=True, check=True)
        podman = dest / "server/bin/podman"
        session = Path(f"/run/user/{os.getuid()}")
        own = f"{podman.resolve()}|{session}" if session.is_dir() else "|"
        self.assertEqual(f"{own}|wordperch-antigravity", started().stdout.strip())
        self.assertIn('--root "$preview/podman"', podman.read_text())
        podman.unlink()
        self.assertEqual("||wordperch-antigravity", started().stdout.strip(), "never the shared store")

    def test_rollback_selects_only_an_earlier_build_with_a_server(self):
        rollback = self.preview["rollback"]
        services = Mock()
        with patch.dict(rollback.__globals__, systemctl=services, wait_ready=Mock(return_value={"build": 7})):
            self.release(6, server=False)
            self.release(7)
            self.release(8)
            self.select(8)
            rollback(None)
            self.assertEqual("7", (self.root / "current").resolve().name)
            services.reset_mock()
            with self.assertRaisesRegex(SystemExit, "build 6 has no server"):
                rollback(None)
            services.assert_not_called()
            self.assertEqual("7", (self.root / "current").resolve().name)


if __name__ == "__main__":
    unittest.main()
