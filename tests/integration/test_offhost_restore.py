"""Offline checks for the off-host restore rehearsal's own safeguards."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import socket
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import offhost_restore


class OffhostRestoreTest(unittest.TestCase):
    def test_loopback_and_wildcard_binds_are_told_apart(self):
        for family, address, kind in ((socket.AF_INET, "127.0.0.1", "loopback"), (socket.AF_INET, "0.0.0.0", "any"),
                                      (socket.AF_INET6, "::1", "loopback"), (socket.AF_INET6, "::", "any")):
            with self.subTest(address=address), socket.socket(family) as server:
                server.bind((address, 0))
                server.listen()
                self.assertEqual(offhost_restore.listening(server.getsockname()[1]), [kind])

    def test_a_partial_or_changed_recovery_set_is_refused(self):
        with TemporaryDirectory() as temp:
            bundle = Path(temp)
            (bundle / "kavita").mkdir()
            for name in ("kavita/media.tar", "key/key.tink"):
                (bundle / name).parent.mkdir(exist_ok=True)
                (bundle / name).write_bytes(name.encode())
            files = {name: {"sha256": offhost_restore.digest(bundle / name), "bytes": len(name)}
                     for name in ("kavita/media.tar", "key/key.tink")}
            (bundle / "recovery.json").write_text(json.dumps({"files": files}))
            self.assertEqual(offhost_restore.check_recovery_set(bundle), (2, sum(len(n) for n in files)))
            (bundle / "key/key.tink").write_bytes(b"another key")
            with self.assertRaisesRegex(RuntimeError, "changed \\['key/key.tink'\\]"):
                offhost_restore.check_recovery_set(bundle)
            (bundle / "kavita/media.tar").unlink()
            with self.assertRaisesRegex(RuntimeError, "missing \\['kavita/media.tar'\\]"):
                offhost_restore.check_recovery_set(bundle)


if __name__ == "__main__":
    unittest.main()
