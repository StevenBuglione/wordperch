"""Checks the parts of tools/dev/sitting-machine that need no machine. tests/integration/sitting_machine.py runs a whole one."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import unittest

from sitting_machine import machine as place
from sitting_machine.server import Server, password

TOOL = Path(__file__).resolve().parent / "sitting-machine"


class SittingMachine(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.folder = Path(held.name).resolve() / "sitting"

    def tool(self, *words):
        return subprocess.run([TOOL, "--folder", self.folder, *words], capture_output=True, text=True, check=False)

    def test_it_stays_away_from_the_persons_own_wordperch(self):
        home = Path.home()
        for folder in (home, home.parent, home / ".local", home / ".local/share/wordperch", home / ".local/share/wordperch/data/new",
                       home / "wordperch-stable", home / ".config/wordperch-preview", place.ROOT / "sitting"):
            with self.subTest(folder=folder), self.assertRaises(place.Refused):
                place.kept_apart(folder)
        self.assertEqual(place.kept_apart(self.folder), self.folder)
        self.assertEqual(place.kept_apart(place.default_folder()), place.default_folder().resolve())

    def test_it_takes_no_port_of_another_server(self):
        for port in (*place.TAKEN, 443):
            with self.subTest(port=port), self.assertRaises(place.Refused):
                place.free_port(port)
        with socket.create_server(("127.0.0.1", 0)) as busy, self.assertRaises(place.Refused):
            place.free_port(busy.getsockname()[1])

    def test_it_leaves_a_folder_with_other_files_alone(self):
        self.folder.mkdir()
        (self.folder / "letter.txt").write_text("mine")
        for words in (("up", "--bundle", __file__), ("down",)):
            done = self.tool(*words)
            self.assertEqual(done.returncode, 1, done)
            self.assertIn("sitting-machine: ", done.stderr)
        self.assertEqual([path.name for path in self.folder.iterdir()], ["letter.txt"])

    def test_passwords_are_private_and_what_others_add_is_kept(self):
        self.assertRegex(password(), r"^[a-z]{5}(-[a-z]{5}){3}$")
        self.assertNotEqual(password(), password())
        server = Server(place.Sitting(self.folder, {"ssh": 1, "port": 18840, "network": None}))
        self.folder.mkdir()
        server.keep(phone=None, accounts={"owner": {"username": "Alex"}})
        self.assertEqual(os.stat(server.kept).st_mode & 0o777, 0o600)
        self.assertEqual(os.stat(server.kept.parent).st_mode & 0o777, 0o700)
        held = server.accounts()
        held["accounts"]["Blair"] = {"username": "Blair"}
        server.kept.write_text(json.dumps(held))
        server.keep(phone="https://shelf-abcdef.example.ts.net")
        self.assertEqual(set(server.accounts()["accounts"]), {"owner", "Blair"})
        self.assertTrue(server.accounts()["phone"].startswith("https://"))

    def test_the_wall_closes_every_private_network(self):
        closed = re.search(r"daddr \{ ([^}]*) \} meta l4proto != udp reject", place.WALL)[1].split(", ")
        self.assertEqual(closed, ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "100.64.0.0/10"])
        # This computer itself is closed for UDP too.
        self.assertLess(place.WALL.index("ip daddr 10.0.2.0/24 reject"), place.WALL.index("ip daddr {"))


if __name__ == "__main__":
    unittest.main()
