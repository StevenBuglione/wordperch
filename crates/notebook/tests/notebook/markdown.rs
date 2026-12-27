use serde_json::json;
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_core::language::Language;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Step};

use crate::bench::{Bench, Shelf, page, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;

#[test]
fn a_page_as_markdown_keeps_headings_lists_quotes_and_links() {
    let bench = Bench::new();
    bench.make("b", &[]);
    let blocks = [
        json!({"kind": "heading", "text": "The keeper", "fields": {"level": 2}}),
        json!({"kind": "paragraph", "text": "He knew. See Page b and this site.", "spans": [
            {"end": 3}, {"end": 7, "marks": {"bold": true}}, {"end": 13},
            {"end": 19, "marks": {"href": "wordperch:page/my-page-b"}}, {"end": 24},
            {"end": 33, "marks": {"href": "https://example.org/a b", "italic": true}}, {"end": 34}]}),
        json!({"kind": "list", "text": "Lamp"}),
        json!({"kind": "list", "text": "Wick", "depth": 1}),
        json!({"kind": "ordered", "text": "Climb"}),
        json!({"kind": "ordered", "text": "Light"}),
        json!({"kind": "checklist", "text": "Oil", "fields": {"checked": true}}),
        json!({"kind": "checklist", "text": "Glass"}),
        json!({"kind": "passage", "text": "The lamp turns.\nIt always has.", "fields": {"chapter": "Chapter 3"},
            "sources": [{"kind": "passage", "book": "tide", "chapter": 3}]}),
        json!({"kind": "divider"}),
        json!({"kind": "link", "text": "", "fields": {"id": "my-page-b"}}),
        json!({"kind": "character", "text": "The owl", "fields": {"id": "my-page-gone"}}),
        json!({"kind": "callout", "text": "Watch the clock."}),
        json!({"kind": "table", "fields": {"cells": [["Who", "Where"], ["Ada", "The | stair"]]}}),
        json!({"kind": "prompt", "text": "Who lit it?", "fields": {"answer": "Ada."}}),
    ];
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &blocks))]);
    let markdown = Notebook::markdown::<Shelf>(&bench.db, "ann", "my-page-a", Language::English).unwrap();
    let expected = "\
# Page a

## The keeper

He **knew**. See [[Page b]] and *[this site](https://example.org/a%20b)*.

- Lamp
    - Wick
1. Climb
2. Light
- [x] Oil
- [ ] Glass

> The lamp turns.
> It always has.
>
> — *The tide book*, Chapter 3

---

[[Page b]]

The owl

> [!note]
> Watch the clock.

| Who | Where |
| --- | --- |
| Ada | The \\| stair |

**Who lit it?**

Ada.
";
    assert_eq!(markdown.text, expected);
}

#[test]
fn an_export_gives_every_page_a_file_its_links_can_find() {
    let bench = Bench::new();
    let titled = |id: &str, title: &str, blocks: &[serde_json::Value]| {
        let mut new = page(id, Some("tide"), blocks);
        title.clone_into(&mut new.title);
        bench.done(HAND, vec![Step::Make(new)]);
    };
    titled("a", "Light: a study", &[words("x", "# not a heading")]);
    titled(
        "b",
        "Light a study",
        &[json!({"kind": "link", "fields": {"id": "my-page-a"}})],
    );
    titled("c", "", &[json!({"kind": "link", "fields": {"id": "my-page-b"}})]);
    titled("d", "The tide book", &[]);
    bench.make("e", &[]);
    let pages = Notebook::exported_markdown::<Shelf>(&bench.db, "ann", Some("tide"), Language::English).unwrap();
    let files: Vec<&str> = pages.iter().map(|page| page.file.as_str()).collect();
    assert_eq!(
        files,
        ["Light a study", "Light a study 2", "The tide book 2", "Untitled"]
    );
    let text = |file: &str| pages.iter().find(|page| page.file == file).unwrap().text.clone();
    assert!(text("Light a study").contains("\\# not a heading"));
    assert!(text("Light a study 2").contains("[[Light a study]]"));
    assert!(text("Untitled").contains("[[Light a study 2]]"));
    assert!(text("Untitled").starts_with("---\nwordperch_page: my-page-c\nkind: page\nbook: \"The tide book\"\n"));
    assert_eq!(
        Notebook::exported_markdown::<Shelf>(&bench.db, "ann", None, Language::English)
            .unwrap()
            .len(),
        5
    );
}

#[test]
fn an_export_is_worded_in_the_language_asked_for() {
    let bench = Bench::new();
    let passage = |id: &str, chapter: &str| {
        json!({"id": id, "kind": "passage", "text": "The lamp turns.", "fields": {"chapter": chapter},
            "sources": [{"kind": "passage", "book": "tide", "chapter": 3}]})
    };
    let blocks = [passage("n", "3"), passage("s", "Chapter 4"), passage("t", "The stair")];
    let mut new = page("a", Some("tide"), &blocks);
    new.title = String::new();
    bench.done(HAND, vec![Step::Make(new)]);
    for (language, file, chapters) in [
        (Language::English, "Untitled", ["Chapter 3", "Chapter 4", "The stair"]),
        (
            Language::Spanish,
            "Sin título",
            ["Capítulo 3", "Capítulo 4", "The stair"],
        ),
    ] {
        let pages = Notebook::exported_markdown::<Shelf>(&bench.db, "ann", None, language).unwrap();
        assert_eq!(pages[0].file, file);
        let one = Notebook::markdown::<Shelf>(&bench.db, "ann", "my-page-a", language).unwrap();
        assert_eq!(one.file, file);
        assert!(one.text.starts_with(&format!("# {file}\n")));
        for chapter in chapters {
            let line = format!("*The tide book*, {chapter}");
            assert!(one.text.contains(&line) && pages[0].text.contains(&line), "{line}");
        }
    }
}
