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
revisions = runpy.run_path(str(ROOT / "tools/dev/studio-evidence"))["revisions"]


class HostTest(unittest.TestCase):
    def test_repeated_scene_replaces_the_whole_motion_sequence(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = root / "Repeat" / "Review"
            target.mkdir(parents=True)
            (target / "phone-build.txt").write_text("webkit " + "f" * 64)
            (target / "phone-book.png").touch()
            (target / "phone-book-frame0.png").touch()
            (target / "phone-book.json").write_text('[{"elapsedMs":82}]')
            images = {"Review/phone-book-frame1.png": "old", "Review/phone-home.png": "base"}
            times = {"phone-book": [{"elapsedMs": 10}, {"elapsedMs": 30}]}
            stamps = revisions(root, ["phone"], images, times, ["Repeat"])
            self.assertEqual(stamps, {"phone-book": "webkit " + "f" * 12})
            self.assertNotIn("Review/phone-book-frame1.png", images)
            self.assertEqual(images["Review/phone-book-frame0.png"], "Repeat/Review/phone-book-frame0.png")
            self.assertEqual(images["Review/phone-home.png"], "base")
            self.assertEqual(times, {"phone-book": [{"elapsedMs": 82}]})
            with self.assertRaises(ValueError):
                revisions(root, ["phone"], images, times, ["../other"])
            (target / "phone-build.txt").write_text("malformed")
            with self.assertRaises(ValueError):
                revisions(root, ["phone"], images, times, ["Repeat"])

    def test_accounts_need_all_four_marks_before_switching_previews(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            displays = [f"d{i}" for i in range(12)]
            (root / "manifest.json").write_text(json.dumps(dict(
                displays=displays, scenes=["home", "reader", "components"], journeys=["Test"], states=["standard"])))
            for name in ["index.html", "review.js", "kit.js", "pairing.js", "frames.html", "frames.js", "review.css",
                         "flutter/index.html", "flutter/flutter_bootstrap.js",
                         "flutter/assets/assets/river-gate.jpg", "flutter/assets/assets/library-review.jpg",
                         "flutter/assets/assets/more-jackets.jpg", "flutter/canvaskit/canvaskit.wasm"]:
                file = root / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes(b"fixture")
            self.assertFalse(complete(root))
            assets = root / "flutter/assets/assets"
            client = root / "flutter/main.dart.js"
            client.write_bytes(b"wpStudio")
            for name in ["openai", "claude", "antigravity", "openrouter"]:
                self.assertFalse(complete(root))
                mark = assets / f"mark-{name}.svg"
                mark.write_bytes(b"<svg/>")
            self.assertFalse(complete(root))
            shader = root / "flutter/assets/shaders/tab_ink.frag"
            shader.parent.mkdir()
            shader.write_bytes(b"fixture")
            self.assertTrue(complete(root))
            for name in ["pairing.js", "frames.html", "frames.js", "flutter/assets/shaders/tab_ink.frag"]:
                (root / name).write_bytes(b"")
                self.assertFalse(complete(root))
                (root / name).write_bytes(b"fixture")
            self.assertEqual(HOST["TYPES"][mark.suffix], "image/svg+xml")
            client.write_bytes(b"connected reader")
            self.assertFalse(complete(root))
            client.write_bytes(b"wpStudio")
            mark.write_bytes(b"")
            self.assertFalse(complete(root))


if __name__ == "__main__":
    unittest.main()
