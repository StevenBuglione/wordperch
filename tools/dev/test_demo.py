import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401
import unittest

from demo_library import allowed, chapters


class Demo(unittest.TestCase):
    def test_only_the_story_appears_in_the_book(self):
        text = "Header\nPart 1\nFish &\nchips\n\nOther <text>\n*** END OF THE PROJECT GUTENBERG EBOOK"
        self.assertEqual(list(chapters(text, r"^(Part 1)$", 1)), [("Part 1", "<p>Fish &amp; chips</p><p>Other &lt;text&gt;</p>")])
        with self.assertRaises(ValueError):
            list(chapters(text, r"^(Part 1)$", 2))

    def test_guest_can_read_but_cannot_configure_or_run_providers(self):
        self.assertTrue(allowed("GET", "/reader/main.dart.js"))
        self.assertTrue(allowed("POST", "/api/v2/books/one/prepare"))
        self.assertTrue(allowed("PUT", "/api/v2/editions/one/progress"))
        for path in ("admin", "admin/libraries", "me/ai/tasks", "me/voice/agents", "me/admin", "me/keys",
                     "me/../admin", "books/%2e%2e/admin", "setup/claim", "auth/enroll", "editions/one/ai/start"):
            for method in ("GET", "POST", "PUT", "DELETE"):
                self.assertFalse(allowed(method, "/api/v2/" + path), path)
        self.assertFalse(allowed("DELETE", "/api/v2/me"))
        for path in ("editions/one/shared-reading", "editions/one/checkpoint-recovery/restore", "books/one/loans"):
            self.assertFalse(allowed("POST", "/api/v2/" + path))
        self.assertTrue(allowed("POST", "/api/v2/editions/one/read-ranges/writer"))


if __name__ == "__main__":
    unittest.main()
