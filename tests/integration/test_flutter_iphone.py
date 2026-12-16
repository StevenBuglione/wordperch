"""Exercise the device guardrails without accessing a signing identity or phone."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  Run with an isolated test home.

from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

check = runpy.run_path(str(Path(__file__).with_name("flutter_iphone.py")))
verify = check["verify"]
preview = check["PREVIEW"]
DeviceError = check["ios"]["DeviceError"]


class PreviewTests(unittest.TestCase):
    def setUp(self):
        self.installed = False
        self.locked = False
        self.running = True
        self.operations = []
        self.version = (201, "0.1.0")

    def device(self, _, operation, name, *args):
        if name == "apps":
            self.assertEqual(args[-1], preview)
            return {"apps": [{"bundleIdentifier": preview}] if self.installed else []}
        if name == "lockState":
            return {"passcodeRequired": self.locked}
        if name == "processes":
            return {"runningProcesses": [{"processIdentifier": 8}] if self.running else []}
        self.operations.append(operation)
        if operation == "install":
            self.assertFalse(self.installed)
            self.installed = True
            return {}
        self.assertEqual(args[-1], preview)
        if operation == "process":
            return {"process": {"processIdentifier": 8}}
        self.assertEqual(operation, "uninstall")
        self.installed = False

    def run_check(self):
        with patch.dict(verify.__globals__, device=self.device), patch.dict(
            check["ios"], current=lambda _: self.version
        ), patch("time.sleep"), patch("builtins.print"):
            verify("fake", Path("Preview.app"))

    def test_locked_device(self):
        self.locked = True
        with self.assertRaisesRegex(DeviceError, "Unlock"):
            self.run_check()
        self.assertEqual(self.operations, [])

    def test_existing_preview(self):
        self.installed = True
        with self.assertRaisesRegex(DeviceError, "preserved"):
            self.run_check()
        self.assertTrue(self.installed)
        self.assertEqual(self.operations, [])

    def test_exited(self):
        self.running = False
        with self.assertRaisesRegex(DeviceError, "exited"):
            self.run_check()
        self.assertFalse(self.installed)
        self.assertEqual(self.operations, ["install", "process", "uninstall"])

    def test_launch(self):
        self.run_check()
        self.assertFalse(self.installed)
        self.assertEqual(self.operations, ["install", "process", "uninstall"])


if __name__ == "__main__":
    unittest.main()
