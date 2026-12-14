"""Check the release metadata and local commit hook without GitHub credentials."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]


class ReleaseTests(unittest.TestCase):
    def test_release_files_agree(self):
        config = json.loads((ROOT / ".github/release-please-config.json").read_text())["packages"]["."]
        manifest = json.loads((ROOT / ".github/.release-please-manifest.json").read_text())
        version = (ROOT / config["version-file"]).read_text().strip()
        self.assertRegex(version, r"^\d+\.\d+\.\d+$")
        expected = config["initial-version"] if manifest["."] == "0.0.0" else manifest["."]
        self.assertEqual(expected, version)
        if version.startswith("0."):
            self.assertTrue(config["prerelease"])
            self.assertTrue(config["bump-minor-pre-major"])
        self.assertIn({"type": "generic", "path": "apps/ios/project.yml"}, config["extra-files"])
        project = (ROOT / "apps/ios/project.yml").read_text()
        self.assertIn(f'MARKETING_VERSION: "{version}" # x-release-please-version', project)

    def test_only_release_please_runs(self):
        workflows = ROOT / ".github/workflows"
        files = list(workflows.glob("*.yml")) + list(workflows.glob("*.yaml"))
        self.assertEqual([workflows / "release-please.yml"], files)
        source = files[0].read_text()
        steps = re.findall(r"^\s*(?:-\s+)?(?:uses|run):\s*(.*)$", source, re.MULTILINE)
        self.assertEqual(1, len(steps))
        self.assertRegex(steps[0], r"^googleapis/release-please-action@[a-f0-9]{40}(?:\s+#.*)?$")
        self.assertIn("branches: [main]", source)

    def test_commit_subjects(self):
        hook = ROOT / "tools/git-hooks/commits.py"
        with TemporaryDirectory() as folder:
            message = Path(folder) / "message"
            for subject, valid in (
                ("fix: retain progress", True),
                ("feat(reader)!: change format\n\nBREAKING CHANGE: new format", True),
                ("chore(main): release 0.1.0", True),
                ("docs: explain library pairing", True),
                ("perf(web/reader): reduce initial layout", True),
                ("Merge branch 'bypass'", False),
                ("FIX: uppercase type", False),
                ("other: typo", False),
                ("fix(bad scope): text", False),
                ("updated the reader", False),
                ("fix(reader):  ", False),
                ("feat(): empty scope", False),
                ("chore:no space", False),
            ):
                with self.subTest(subject=subject):
                    message.write_text(subject + "\n")
                    result = subprocess.run([sys.executable, hook, "message", message], capture_output=True)
                    self.assertEqual(valid, result.returncode == 0, result.stderr)
