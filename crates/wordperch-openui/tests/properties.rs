//! The parser never panics and always reads a program the same way.

use proptest::prelude::*;
use wordperch_openui::{answer, parse, tree};

/// Pieces of programs, so that generated text looks like the language often enough to get past the lexer.
const PIECES: &[&str] = &[
    "root",
    " = ",
    "Stack(",
    "[",
    "]",
    "(",
    ")",
    "{",
    "}",
    ", ",
    ":",
    "\n",
    "Summary()",
    "Sources()",
    "Entry(\"x\", ",
    "Tags()",
    "StudyMeaning(\"0\")",
    "a",
    "b",
    " = a",
    "\"",
    "'",
    "\\",
    "\\u00e9",
    "\\ud83d",
    "1",
    "-2.5e3",
    "null",
    "true",
    "$s",
    "@Count",
    "Action(",
    "Query(",
    "?",
    "+",
    "-",
    ".",
    "#",
    "//",
    "```",
    "__proto__",
    "steps",
    "é",
    "📚",
    "\u{2028}",
];

fn program() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        proptest::collection::vec(proptest::sample::select(PIECES), 0..60).prop_map(|pieces| pieces.concat()),
    ]
}

proptest! {
    #[test]
    fn reading_is_total_and_deterministic(source in program()) {
        let first = format!("{:?}", parse(&source));
        prop_assert_eq!(first, format!("{:?}", parse(&source)));
        prop_assert_eq!(format!("{:?}", tree(&source)), format!("{:?}", tree(&source)));
        prop_assert_eq!(answer(Some(&source)), answer(Some(&source)));
    }

    #[test]
    fn deep_nesting_is_bounded(depth in 0usize..3000, open in proptest::sample::select(vec!["[", "(", "{a: ", "Stack(["])) {
        let source = format!("root = Stack([{}Summary()])", open.repeat(depth));
        prop_assert_eq!(format!("{:?}", tree(&source)), format!("{:?}", tree(&source)));
    }
}
