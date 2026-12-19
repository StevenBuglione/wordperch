"""Check project paths, API references and links in contributor guides."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
from pathlib import Path
import re
import subprocess
import unittest
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]


class RepositoryTest(unittest.TestCase):
    def test_gradle_projects_have_build_files(self):
        # The only Gradle build, and the only Kotlin, is the Flutter Android host's.
        listed = subprocess.run(["git", "ls-files", "-z", "--", "*.gradle", "*.gradle.kts", "*.kt", "*.kts", "*gradlew",
                                 "*gradle.properties"], cwd=ROOT, capture_output=True, check=False)
        if listed.returncode == 0:
            files = [name for name in listed.stdout.decode().split("\0") if name]
            self.assertIn("apps/flutter/android/settings.gradle.kts", files)
            self.assertEqual([], [name for name in files if not name.startswith("apps/flutter/android/")])
        settings = (ROOT / "apps/flutter/android/settings.gradle.kts").read_text()
        for name in ("pubspec.lock", "lib/reader_main.dart", "lib/native_main.dart",
                     "lib/studio.dart", "lib/main.dart", "lib/reader/application.dart"):
            self.assertTrue((ROOT / "apps/flutter" / name).is_file(), name)
        for group in re.findall(r"^[ \t]*include\(([^)]*)\)", settings, re.MULTILINE):
            for project in re.findall(r'":([^"]+)"', group):
                with self.subTest(project=project):
                    module = ROOT.joinpath("apps/flutter/android", *project.split(":"))
                    self.assertTrue((module / "build.gradle.kts").is_file())

    def test_local_api_references_resolve(self):
        contract = json.loads((ROOT / "contracts/v2/setup.openapi.json").read_text())
        pending = [contract]
        while pending:
            item = pending.pop()
            if isinstance(item, list):
                pending.extend(item)
            elif isinstance(item, dict):
                pending.extend(item.values())
                ref = item.get("$ref", "")
                if ref.startswith("#/"):
                    with self.subTest(ref=ref):
                        target = contract
                        for key in unquote(ref[2:]).split("/"):
                            target = target[key.replace("~1", "/").replace("~0", "~")]

    def test_documentation_links(self):
        guides = [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]
        for folder in ("apps", "deploy", "tests", "design"):
            guides.extend((ROOT / folder).glob("README.md"))
            guides.extend((ROOT / folder).glob("*/README.md"))
        for guide in guides:
            for target in re.findall(r"\]\(([^)\s]+)\)", guide.read_text(encoding="utf-8")):
                url = urlsplit(target)
                if url.scheme or url.netloc or not url.path:
                    continue
                with self.subTest(guide=guide.relative_to(ROOT), link=target):
                    destination = (guide.parent / unquote(url.path)).resolve()
                    self.assertTrue(destination.is_relative_to(ROOT) and destination.exists())


if __name__ == "__main__":
    unittest.main()
