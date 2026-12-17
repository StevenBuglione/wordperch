"""Check that the development stack stays off the household reader's port."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import socket
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class DevStackPortTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.stack = runpy.run_path(str(ROOT / "tools/dev/stack.py"))

    def free_port(self):
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            return probe.getsockname()[1]

    def test_default_port_is_not_the_household_port(self):
        source = (ROOT / "tools/dev/stack.py").read_text()
        self.assertIn('os.environ.get("WORDPERCH_DEV_PORT", "18791")', source)
        self.assertEqual(self.stack["HOUSEHOLD_PORT"], 18790)
        # The Playground preview and the personal desktop package use 18792.
        self.assertNotIn('"18792"', source)

    def test_contributor_guide_points_development_at_the_dev_port(self):
        guide = (ROOT / "docs/contributing/README.md").read_text()
        # 18790 may be named as the household's port, never as a development address or tunnel.
        for household in ("127.0.0.1:18790", "localhost:18790", "tcp:18790"):
            self.assertNotIn(household, guide)
        self.assertIn("http://127.0.0.1:18791/reader/", guide)
        self.assertIn("reverse tcp:18791 tcp:18791", guide)

    def test_production_bundle_selection_is_explicit(self):
        reader = self.stack["reader_build"]
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            kotlin = root / "apps/web-kmp/build/dist/wasmJs/productionExecutable"
            kotlin.mkdir(parents=True)
            (kotlin / "wordperch.js").write_text("Kotlin")
            module = root / "apps/web-kmp/build.gradle.kts"
            module.touch()
            self.assertEqual(reader(root, False), kotlin)
            flutter = root / "apps/flutter"
            (flutter / "tool").mkdir(parents=True)
            (flutter / "tool/offline_shell.py").symlink_to(ROOT / "apps/flutter/tool/offline_shell.py")
            web = flutter / "build/reader"
            self.assertEqual(reader(root, True, recover=True), web)
            # A missing or incomplete Flutter build must never fall back to Kotlin.
            with self.assertRaisesRegex(SystemExit, "flutter-reader"):
                reader(root, True)
            web.mkdir(parents=True)
            (web / "main.dart.js").write_text("preview")
            # Removing the module must also switch the implicit default,
            # even with yesterday's Kotlin build and a partial Flutter bundle.
            module.unlink()
            self.assertEqual(reader(root, False, recover=True), web)
            with self.assertRaisesRegex(SystemExit, "flutter-reader"):
                reader(root, False)
            with self.assertRaisesRegex(SystemExit, "flutter-reader"):
                reader(root, True)
            env = self.stack["server_env"](web, root / "state")
            self.assertEqual(env["WORDPERCH_WEB_DIR"], str(web))
            self.assertEqual(env["WORDPERCH_BIND_ADDRESS"], "127.0.0.1")

    def test_desktop_packages_choose_flutter_without_the_old_module(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            dev = root / "tools/dev"
            dev.mkdir(parents=True)
            (root / "apps/web-kmp/build").mkdir(parents=True)
            # Exercise argument parsing and inspect the generated launchers.
            # No compilers, package managers or provider programs run here.
            for name in ("python3", "nix", "java", "secret-tool", "xdg-open", "gradlew",
                         "flutter-reader", "flutter-approval", "flutter-approval-linux"):
                tool = dev / name
                tool.write_text('#!/bin/sh\necho "$0 $*" >> calls\n')
                tool.chmod(0o755)
            (root / "gradlew").symlink_to(dev / "gradlew")
            env = dict(PATH=str(dev) + os.pathsep + os.environ["PATH"], WP_PACKAGE_SHELL="1")
            for name, args in (("personal-desktop", ["--explain"]), ("reader-preview", []), ("voice-preview", [])):
                script = dev / ("package-" + name)
                shutil.copy(ROOT / "tools/dev" / script.name, script)
                subprocess.run(["bash", script, *args], cwd=root, env=env, check=True, capture_output=True)
            calls = (root / "calls").read_text()
            self.assertNotIn(":apps:web-kmp", calls)
            self.assertEqual(calls.count("tools/dev/flutter-reader"), 3)
            self.assertIn("tools/dev/flutter-reader --voice-lab", calls)
            personal = root / "apps/connector/build/personal-flutter-explain/wordperch-personal"
            self.assertIn("wordperch.connector.PassageWindowKt", personal.read_text())
            build = root / "apps/flutter/build"
            voice = build / "voice-desktop/wordperch-voice"
            self.assertIn("--try-sample --flutter", voice.read_text())
            readers = sorted((build / "reader-preview").glob("*.desktop"))
            self.assertEqual(len(readers), 4)
            for desktop in readers:
                script = desktop.with_suffix("")
                self.assertIn("--flutter", script.read_text())
                self.assertNotIn("--chatgpt", script.read_text())

    def test_refuses_household_port_when_household_is_configured(self):
        port_problem = self.stack["port_problem"]
        household = self.stack["HOUSEHOLD_PORT"]
        with tempfile.TemporaryDirectory() as home:
            # No household installation on this computer: the port is judged like any other.
            self.assertNotIn("household", port_problem(household, Path(home)) or "")
            for marker in ("start", "server.env"):
                with self.subTest(marker=marker):
                    path = Path(home) / marker
                    path.write_text("")
                    problem = port_problem(household, Path(home))
                    self.assertIn("household reader", problem)
                    self.assertIn("WORDPERCH_DEV_PORT", problem)
                    path.unlink()

    def test_refuses_a_port_in_use_and_accepts_a_free_one(self):
        port_problem = self.stack["port_problem"]
        with tempfile.TemporaryDirectory() as home:
            self.assertIsNone(port_problem(self.free_port(), Path(home)))
            with socket.socket() as busy:
                busy.bind(("127.0.0.1", 0))
                busy.listen()
                problem = port_problem(busy.getsockname()[1], Path(home))
            self.assertIn("already in use", problem)
            self.assertIn("WORDPERCH_DEV_PORT", problem)


if __name__ == "__main__":
    unittest.main()
