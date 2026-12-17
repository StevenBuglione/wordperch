"""Exercise the private review host's bundle checks with synthetic empty panes."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  Run with an isolated test home.

import json
from pathlib import Path
import runpy
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
HOST = runpy.run_path(str(ROOT / "tools/dev/flutter-review-host"))
complete = HOST["complete_bundle"]


class HostTest(unittest.TestCase):
    def test_accounts_need_all_four_marks_before_switching_previews(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            displays = [f"d{i}" for i in range(12)]
            (root / "manifest.json").write_text(json.dumps(dict(
                displays=displays, scenes={"accounts": ["Accounts", "marks", ""]})))
            for name in ["index.html", "review.js", "review.css", "flutter/index.html", "flutter/main.dart.js",
                         *(f"reference/{display}-marks.png" for display in displays)]:
                file = root / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes(b"fixture")
            self.assertFalse(complete(root))
            assets = root / "flutter/assets/assets"
            assets.mkdir(parents=True)
            for name in ["openai", "claude", "antigravity", "openrouter"]:
                self.assertFalse(complete(root))
                mark = assets / f"mark-{name}.svg"
                mark.write_bytes(b"<svg/>")
            self.assertTrue(complete(root))
            self.assertEqual(HOST["TYPES"][mark.suffix], "image/svg+xml")
            mark.write_bytes(b"")
            self.assertFalse(complete(root))


if __name__ == "__main__":
    unittest.main()
