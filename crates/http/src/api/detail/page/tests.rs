use super::*;

#[test]
fn titles_and_sorts_enrichments() {
    assert_eq!(field_title("chapter_recap"), "Chapter recap");
    assert_eq!(field_title(""), "");
    assert_eq!(category("chapter_RECAP"), "Chapter recap");
    assert_eq!(category("main_characters"), "The cast");
    assert_eq!(category("quiz"), "Chapter quiz");
    assert_eq!(category("themes"), "Book guide");
}
