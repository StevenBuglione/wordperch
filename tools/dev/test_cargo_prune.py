"""Pruning the Rust build folders keeps every worktree that still exists."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
import subprocess
import tempfile
from unittest import main, TestCase

CARGO = pathlib.Path(__file__).resolve().parent / "cargo"


class Prune(TestCase):
    def test_only_folders_of_missing_worktrees_go(self):
        with tempfile.TemporaryDirectory() as home:
            home = pathlib.Path(home)
            clone, copy = home / "clone", home / "copy-on-a-builder"
            (clone / ".git").mkdir(parents=True)
            copy.mkdir()
            for name, owner in {"clone": clone, "copy": copy, "gone": home / "removed"}.items():
                folder = home / "rust/build" / name
                folder.mkdir(parents=True)
                (folder / ".worktree").write_text(f"{owner}\n")
            subprocess.run([CARGO, "prune"], check=True, capture_output=True,
                           env=dict(os.environ, WORDPERCH_RUST_SHELL="dev", RUST_BUILD_ROOT=str(home / "rust"),
                                    XDG_CONFIG_HOME=str(home / "config"), RUST_MIN_FREE_GB="0"))
            self.assertEqual({"clone", "copy"}, {p.name for p in (home / "rust/build").iterdir()})


if __name__ == "__main__":
    main()
