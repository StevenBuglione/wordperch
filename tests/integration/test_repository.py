"""Check the local links in contributor guides and the project paths they describe."""
from pathlib import Path
import re
import unittest
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]


class RepositoryTest(unittest.TestCase):
    def test_gradle_projects_have_build_files(self):
        settings = (ROOT / "settings.gradle.kts").read_text()
        for group in re.findall(r"^include\(([^)]*)\)", settings, re.MULTILINE):
            for project in re.findall(r'":([^"]+)"', group):
                with self.subTest(project=project):
                    module = ROOT.joinpath(*project.split(":"))
                    self.assertTrue((module / "build.gradle.kts").is_file())

    def test_documentation_links(self):
        guides = [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]
        for folder in ("apps", "ui", "shared", "services", "deploy", "tests", "design"):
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
