"""No credentials, keyring, compositor, network or provider calls."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import runpy
import subprocess
from unittest.mock import patch
import unittest

lab = runpy.run_path(str(Path(__file__).with_name("personal_installed_lab.py")))


class Profile(unittest.TestCase):
    def setUp(self):
        self.state = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(patch.dict(os.environ, {"XDG_STATE_HOME": str(self.state)}))
        self.path = self.state / "wordperch/lab/personal-desktop"

    def test_a_new_profile_is_private_and_never_reused_by_setup(self):
        self.assertEqual(self.path, lab["profile"](create=True))
        self.assertEqual(0o700, self.path.stat().st_mode & 0o777)
        self.assertEqual(self.path, lab["profile"]())
        with self.assertRaisesRegex(RuntimeError, "exists"):
            lab["profile"](create=True)

    def test_refuses_a_shared_or_linked_profile(self):
        lab["profile"](create=True)
        self.path.chmod(0o755)
        with self.assertRaisesRegex(RuntimeError, "0700"):
            lab["profile"]()
        self.path.chmod(0o700)
        self.path.rename(self.state / "elsewhere")
        self.path.symlink_to(self.state / "elsewhere")
        with self.assertRaisesRegex(RuntimeError, "symlink"):
            lab["profile"]()

    def test_refuses_a_profile_inside_the_repository(self):
        with TemporaryDirectory(dir=lab["ROOT"] / "build" if (lab["ROOT"] / "build").is_dir() else lab["ROOT"]) as inside:
            with patch.dict(os.environ, {"XDG_STATE_HOME": inside}):
                with self.assertRaisesRegex(RuntimeError, "outside the repository"):
                    lab["profile"](create=True)


class Router(unittest.TestCase):
    def setUp(self):
        self.home = Path(self.enterContext(TemporaryDirectory()))
        (self.home / "run").mkdir()
        self.router = lab["write_router"](self.home, 18846)

    def route(self, url):
        return subprocess.run([str(self.router), url]).returncode

    def test_keeps_the_reader_offer_and_sign_in_page_in_private_files(self):
        offer = "http://127.0.0.1:18846/reader/#/settings/intelligence?personal=1.x.reader"
        self.assertEqual(0, self.route(offer))
        self.assertEqual(offer, (self.home / "run/launch").read_text().strip())
        self.assertEqual(0o600, (self.home / "run/launch").stat().st_mode & 0o777)
        self.assertEqual(0, self.route("https://auth.openai.com/api/accounts/authorize?state=x"))
        self.assertTrue((self.home / "run/auth").is_file())

    def test_opens_nothing_else(self):
        for url in ("http://127.0.0.1:18847/reader/", "https://example.com/", "file:///etc/passwd",
                    "https://auth.openai.com.example/", "http://localhost:18846/reader/"):
            with self.subTest(url=url):
                self.assertEqual(1, self.route(url))
        self.assertEqual(["run"], sorted(p.name for p in self.home.iterdir() if p.name != "router"))
        self.assertEqual([], list((self.home / "run").iterdir()))


if __name__ == "__main__":
    unittest.main()
