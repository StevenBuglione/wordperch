"""The install script and the release steps, with a stand-in page and program (#347)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import http.server
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import threading
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import server_releases  # noqa: E402

TOLD = '#!/bin/sh\nprintf "%s\\n" "$0" "$@" > "$HOME/told"\nexit 7\n'


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


class InstallScript(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        self.page = self.home / "page"
        self.page.mkdir()
        self.tool = server_releases.releaser()
        self.tool.SYSTEMS = ["x86_64", "aarch64"]
        (self.page / "install.sh").write_text(self.tool.script(dict.fromkeys(self.tool.SYSTEMS, TOLD.encode())))
        for system in self.tool.SYSTEMS:
            (self.page / f"wordperch-linux-{system}").write_text(TOLD)
        server = http.server.ThreadingHTTPServer(
            ("127.0.0.1", 0), lambda *args: Quiet(*args, directory=self.page))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.address = f"http://127.0.0.1:{server.server_port}"

    def runs(self, *options, releases=None):
        (self.home / "temporary").mkdir(exist_ok=True)
        done = subprocess.run(["sh", "-s", "--", *options], input=(self.page / "install.sh").read_text(), text=True,
                              capture_output=True, check=False,
                              env={"PATH": os.environ["PATH"], "HOME": str(self.home), "TMPDIR": str(self.home / "temporary"),
                                   "WORDPERCH_RELEASES": self.address if releases is None else releases})
        self.assertEqual(list((self.home / "temporary").iterdir()), [], "it left something behind")
        return done

    @unittest.skipIf(os.getuid() == 0, "the script refuses to run as root")
    def test_it_starts_setup_with_the_program_it_checked(self):
        done = self.runs("--port", "9000", "--config", "my setup.json")
        self.assertEqual(done.returncode, 7, done.stderr)
        program, *words = (self.home / "told").read_text().splitlines()
        self.assertTrue(program.endswith("/wordperch"))
        self.assertEqual(words, ["setup", "--releases", self.address, "--port", "9000", "--config", "my setup.json"])

    @unittest.skipIf(os.getuid() == 0, "the script refuses to run as root")
    def test_a_program_the_script_does_not_name_never_starts(self):
        for system in self.tool.SYSTEMS:
            (self.page / f"wordperch-linux-{system}").write_text(TOLD + "# changed\n")
        done = self.runs()
        self.assertEqual(done.returncode, 1)
        self.assertIn("isn't the program this script names", done.stderr)
        for system in self.tool.SYSTEMS:
            (self.page / f"wordperch-linux-{system}").unlink()
        self.assertIn("couldn't be downloaded", self.runs().stderr)
        self.assertFalse((self.home / "told").exists())

    def test_only_https_is_used(self):
        for address in ("http://books.example.com", "ftp://books.example.com", "file:///tmp", "--output=x"):
            done = self.runs(releases=address)
            self.assertEqual(done.returncode, 1)
            self.assertIn("has to begin with https://", done.stderr)

    def test_half_a_script_does_nothing(self):
        whole = (self.page / "install.sh").read_text()
        (self.page / "install.sh").write_text(whole[:whole.rindex("main")])
        self.assertEqual(self.runs().returncode, 0)
        self.assertFalse((self.home / "told").exists())


class Signing(unittest.TestCase):
    def test_a_release_without_every_system_is_not_signed(self):
        with tempfile.TemporaryDirectory() as folder:
            unsigned = Path(folder) / "unsigned"
            unsigned.mkdir()
            manifest = json.dumps({"version": "0.1.0"}).encode()
            with tarfile.open(unsigned / "wordperch-0.1.0-1-linux-x86_64.tar", "w") as bundle:
                entry = tarfile.TarInfo("manifest.json")
                entry.size = len(manifest)
                bundle.addfile(entry, io.BytesIO(manifest))
            done = subprocess.run([sys.executable, server_releases.ROOT / "tools/release/release", "sign", folder,
                                   "--key", "none", "--first"], capture_output=True, text=True, check=False)
            self.assertEqual(done.returncode, 1)
            self.assertIn("has to hold one version for x86_64 and aarch64", done.stderr)
            self.assertFalse((Path(folder) / "downloads").exists())


if __name__ == "__main__":
    unittest.main()
