"""The web reader's first page must not wait for letters it doesn't need."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
from tempfile import TemporaryDirectory
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = ROOT / "apps/flutter"
sys.path.insert(0, str(APP / "tool"))
import late_letters  # noqa: E402

FAMILIES = [
    {"family": "Inter", "fonts": [{"asset": "assets/inter.ttf"}, {"style": "italic", "asset": "assets/inter-italic.ttf"}]},
    {"family": "JetBrains Mono", "fonts": [{"asset": "assets/jetbrains-mono.ttf"}]},
]


class ReaderLettersTests(unittest.TestCase):
    def built(self, folder):
        built = pathlib.Path(folder)
        (built / "assets/assets").mkdir(parents=True)
        (built / "assets/FontManifest.json").write_text(json.dumps(FAMILIES))
        for name in late_letters.late(APP):
            (built / "assets" / name).write_bytes(b"x")
        return built

    def test_the_opening_list_keeps_only_the_first_letters(self):
        with TemporaryDirectory() as folder:
            built = self.built(folder)
            for _ in range(2):
                late_letters.main(APP, built)
                self.assertEqual(json.loads((built / "assets/FontManifest.json").read_text()),
                                 [{"family": "Inter", "fonts": [{"asset": "assets/inter.ttf"}]}])

    def test_a_missing_file_stops_the_build(self):
        with TemporaryDirectory() as folder:
            built = self.built(folder)
            (built / "assets/assets/jetbrains-mono.ttf").unlink()
            with self.assertRaises(SystemExit):
                late_letters.main(APP, built)

    def test_a_font_without_a_listed_licence_stops_the_build(self):
        with TemporaryDirectory() as folder:
            built = self.built(folder)
            strange = [*FAMILIES, {"family": "Harbour", "fonts": [{"asset": "assets/harbour.ttf"}]}]
            (built / "assets/FontManifest.json").write_text(json.dumps(strange))
            with self.assertRaisesRegex(SystemExit, "Harbour"):
                late_letters.main(APP, built)


if __name__ == "__main__":
    unittest.main()
