"""The count of English server texts sees what a person would read, and only ever goes down."""
import pathlib
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from unittest import main, TestCase

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import server_texts  # noqa: E402


def found(code):
    return [text for _, text in server_texts.sentences(code)]


class Sentences(TestCase):
    def test_a_sentence_in_english_alone_is_found_with_its_line(self):
        self.assertEqual(server_texts.sentences('fn a() -> &str {\n    "The disk is full."\n}'), [(2, "The disk is full.")])
        self.assertEqual(found('format!("Sent to {name}")'), ["Sent to {name}"])
        self.assertEqual(found('r#"The "best" copy"#'), ['The "best" copy'])

    def test_a_sentence_in_both_languages_is_not(self):
        self.assertEqual(found('language.pick("The disk is full.", "El disco está lleno.")'), [])
        arms = """match language {
            Language::English => format!("Sent to {name}, at {}", at(one, two)),
            Language::Spanish => { let to = 1; format!("Enviado a {name}") }
        }
        "After the match" """
        self.assertEqual(found(arms), ["After the match"])

    def test_other_arms_are_counted(self):
        self.assertEqual(found('match why { Why::Full => "The disk is full.", _ => "" }'), ["The disk is full."])

    def test_logs_sql_names_and_tests_are_not(self):
        self.assertEqual(found('tracing::warn!(%error, "A backup could not be read");'), [])
        self.assertEqual(found('db.prepare("SELECT id FROM book")'), [])
        self.assertEqual(found('#[expect(lint, reason = "The lint is wrong here")]'), [])
        self.assertEqual(found('let a = "book_id"; let b = \'"\'; // "Not a text"'), [])
        self.assertEqual(found('#[cfg(test)]\nmod tests {\n    const A: &str = "Only a test";\n}'), [])


class Table(TestCase):
    def test_a_kept_sentence_counts_until_the_table_says_it_in_spanish(self):
        with TemporaryDirectory() as folder:
            source = Path(folder, "crates/plugins/src/host.rs")
            source.parent.mkdir(parents=True)
            source.write_text('fail(format!("Older than the installed {version}."));')
            self.assertEqual(len(server_texts.read(Path(folder))), 1)
            words = Path(folder, "crates/plugins-api/src/words.rs")
            words.parent.mkdir(parents=True)
            words.write_text('const SAID: &[(&str, &str)] = &[\n    ("Older than the installed {}.", "Más antiguo: {}."),\n];\n')
            self.assertEqual(server_texts.read(Path(folder)), {})


class Numbers(TestCase):
    known = {"apart": {"crates/mcp/": "Read by the AI."}, "english": {"crates/a/src/lib.rs": 2}}

    def wrong(self, **files):
        named = {"a": "crates/a/src/lib.rs", "b": "crates/b/src/lib.rs", "mcp": "crates/mcp/src/lib.rs"}
        lines = {named[name]: [(1, "One text")] * count for name, count in files.items()}
        return server_texts.compare(lines, self.known)

    def test_only_the_known_number_passes(self):
        self.assertEqual(self.wrong(a=2, mcp=9), [])
        self.assertIn("Say the new ones in Spanish too", self.wrong(a=3, mcp=9)[0])
        self.assertIn("--lower", self.wrong(a=1, mcp=9)[0])
        self.assertIn("none left", self.wrong(mcp=9)[0])

    def test_a_new_file_and_a_reason_that_covers_nothing_fail(self):
        self.assertIn("crates/b/src/lib.rs: 1 sentences", self.wrong(a=2, b=1, mcp=9)[0])
        self.assertIn("Take it out of `apart`", self.wrong(a=2)[0])

    def test_lowering_never_raises_a_number(self):
        name = "crates/a/src/lib.rs"
        text = (1, "One text")
        self.assertEqual(server_texts.lowered({name: [text]}, self.known)["english"], {name: 1})
        self.assertEqual(server_texts.lowered({name: [text] * 5}, self.known)["english"], {name: 2})
        self.assertEqual(server_texts.lowered({}, self.known)["english"], {})


if __name__ == "__main__":
    main()
