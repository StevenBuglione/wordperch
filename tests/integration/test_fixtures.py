import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from xml.etree import ElementTree
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests/fixtures"
ORIGINAL = "library/Shared/Harbor/Harbor.epub"


class FixtureLab(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wordperch-v2-fixtures-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.data = self.root / "one"
        self.generate(self.data)

    def generate(self, output):
        subprocess.run([sys.executable, str(FIXTURES / "generate.py"), str(output)], check=True)

    def test_archive_identity_and_epub_structure(self):
        expected = json.loads((FIXTURES / "sha256.json").read_text(encoding="utf-8"))
        self.assertEqual(expected, json.loads((self.data / "sha256.json").read_text(encoding="utf-8")))
        self.generate(self.root / "two")
        for file, digest in expected.items():
            data = (self.data / file).read_bytes()
            self.assertEqual(hashlib.sha256(data).hexdigest(), digest)
            self.assertEqual(data, (self.root / "two" / file).read_bytes())
        self.assertEqual(Counter(expected.values())[expected[ORIGINAL]], 2)
        self.assertNotEqual(expected[ORIGINAL], expected["revisions/Harbor.epub"])
        with ZipFile(self.data / ORIGINAL) as book:
            self.assertEqual(book.namelist()[0], "mimetype")
            self.assertEqual(book.read("mimetype"), b"application/epub+zip")
            self.assertIsNone(book.testzip())
            opf = ElementTree.fromstring(book.read("EPUB/book.opf"))
            self.assertEqual([x.attrib["idref"] for x in opf.findall("{*}spine/{*}itemref")], ["ch1", "ch2", "ch3"])
            self.assertEqual(
                ElementTree.fromstring(book.read("EPUB/blank.xhtml")).find("{*}body").text, None
            )

    def test_independent_utf16_ranges_and_spoiler_boundary(self):
        vectors = json.loads((FIXTURES / "reading.json").read_text(encoding="utf-8"))
        text = {item["file"]: item["canonicalText"].encode("utf-16-le") for item in vectors["resources"]}
        for anchor in vectors["anchors"]:
            selected = text[anchor["file"]][2 * anchor["startUtf16"]:2 * anchor["endUtf16"]]
            self.assertEqual(selected.decode("utf-16-le"), anchor["quote"])
        for offset in vectors["invalidOffsets"]:
            with self.assertRaises(UnicodeDecodeError):
                text[offset["file"]][:2 * offset["at"]].decode("utf-16-le")
        early, _, late = text.values()
        coverage = vectors["coverage"]
        self.assertEqual(len(early) // 2, coverage["chapterOneEndUtf16"])
        self.assertNotIn(coverage["concealedMarker"], early.decode("utf-16-le"))
        self.assertIn(coverage["concealedMarker"], late.decode("utf-16-le"))


if __name__ == "__main__":
    unittest.main()
