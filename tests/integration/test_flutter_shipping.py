"""Keep reference builds isolated from the live checkout and signing configuration."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  Run with an isolated test home.

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import flutter_shipping as baseline


class ShippingTests(unittest.TestCase):
    def test_pinned_tree_survives_host_removal(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            checkout = root / "repo"
            checkout.mkdir()

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=checkout, text=True).strip()

            git("init", "-q")
            reader = checkout / baseline.DEBUG
            reader.parent.mkdir(parents=True)
            reader.write_text("original fixture")
            git("add", ".")
            # Use a tree object so the test never creates a commit or needs an identity.
            revision = git("write-tree")
            reader.unlink()
            with patch.object(baseline, "ROOT", checkout), patch.object(baseline, "SHIPPING", revision):
                source = baseline.shipping(root)
            self.assertEqual((source / baseline.DEBUG).read_text(), "original fixture")
            self.assertFalse(reader.exists())

    def test_android_signing_home_and_cache_do_not_leak_into_rehearsal(self):
        with TemporaryDirectory() as tmp, patch.object(subprocess, "run") as build:
            source = Path(tmp) / "shipping"
            source.mkdir()
            with patch.dict(os.environ, ANDROID_USER_HOME="/unrelated"):
                for version in (200, 202):
                    baseline.gradle(source, ":apps:android:assembleHousehold", version=version)
                    args, kwargs = build.call_args
                    self.assertEqual(kwargs["cwd"], source)
                    self.assertTrue(kwargs["check"])
                    self.assertIn("--no-build-cache", args[0])
                    self.assertIn(f"-PwordperchBuild={version}", args[0])
                    home = Path(kwargs["env"]["ANDROID_USER_HOME"])
                    self.assertTrue(home.is_dir())
                    self.assertEqual(home.parent, Path(tmp))
            self.assertEqual(build.call_count, 2)
