"""The web reader's build must keep every picture the app names."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = ROOT / "apps/flutter"
sys.path.insert(0, str(APP / "tool"))
import pictures  # noqa: E402


class ReaderPicturesTests(unittest.TestCase):
    def packed(self, folder, leave_out):
        """The app's pictures as the build copies them, with one exclusion."""
        built = pathlib.Path(folder) / "web"
        target = built / "assets/assets"
        target.mkdir(parents=True)
        subprocess.run(
            ["rsync", "-a", f"--exclude={leave_out}", f"{APP}/assets/", f"{target}/"],
            check=True)
        return built

    def test_the_sign_in_covers_are_among_the_names(self):
        self.assertIn("assets/welcome/*.jpg", pictures.named(APP))
        self.assertIn("assets/mark-*.svg", pictures.named(APP))

    def test_what_the_build_leaves_out_is_never_named_by_the_reader(self):
        script = (ROOT / "tools/dev/flutter-reader").read_text()
        rule = re.search(r"--exclude='([^']+)' assets/", script).group(1)
        with TemporaryDirectory() as folder:
            self.assertEqual(pictures.missing(APP, self.packed(folder, rule)), [])

    def test_leaving_out_every_jpg_is_caught(self):
        with TemporaryDirectory() as folder:
            lost = pictures.missing(APP, self.packed(folder, "*.jpg"))
        self.assertEqual(len(lost), len(list((APP / "assets/welcome").glob("*.jpg"))))

    def test_a_name_without_a_picture_is_caught(self):
        with TemporaryDirectory() as folder:
            app = pathlib.Path(folder) / "app"
            (app / "lib").mkdir(parents=True)
            (app / "lib/page.dart").write_text("Image.asset('assets/gone.png');\n")
            self.assertEqual(len(pictures.missing(app, app)), 1)

    def test_the_build_runs_the_check(self):
        script = (ROOT / "tools/dev/flutter-reader").read_text()
        self.assertIn("tool/pictures.py", script)


if __name__ == "__main__":
    unittest.main()
