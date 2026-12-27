use serde_json::json;
use wordperch_contract::types::{NoteAuthor, NotePageChange, NotePageChangeOrigin};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Beside, Line, LineKind, Notebook as _, Tweak, Wish, Writing};
use wordperch_store::Result;

use crate::bench::{Bench, Shelf, code, done};
use crate::tidying::session;

fn line(kind: LineKind, text: &str) -> Line {
    Line {
        kind,
        text: text.to_owned(),
        links: Vec::new(),
        picture: None,
    }
}

fn text(text: &str) -> Line {
    line(LineKind::Text, text)
}

fn add(line: Line) -> Tweak {
    Tweak::Add {
        line,
        beside: Beside::End,
    }
}

fn write(bench: &Bench, wish: Wish) -> Result<NotePageChange> {
    let writing = Writing {
        operation: bench.operation(),
        origin: NotePageChangeOrigin::Talk,
        heard: vec!["Write that Mara waits for her brother.".to_owned()],
        books: vec!["tide".to_owned()],
        wish,
    };
    let edits = Notebook::drafted::<Shelf>(&bench.db, "ann", &writing)?;
    Ok(done(bench.apply(&edits)?))
}

fn make(bench: &Bench, title: &str, lines: Vec<Line>) -> Result<NotePageChange> {
    let wish = Wish::Make {
        title: title.to_owned(),
        kind: None,
        book: Some("tide".to_owned()),
        lines,
    };
    write(bench, wish)
}

fn change(bench: &Bench, page: &str, tweaks: Vec<Tweak>) -> Result<NotePageChange> {
    let wish = Wish::Change {
        page: page.to_owned(),
        revision: bench.page(page).page.revision,
        tweaks,
    };
    write(bench, wish)
}

fn page_of(change: &NotePageChange) -> String {
    change.pages[0].page.clone()
}

#[test]
fn a_page_is_written_changed_and_undone_as_one_change_each() {
    let bench = session();
    let made = make(
        &bench,
        "Mara",
        vec![
            line(LineKind::Heading, "Waiting"),
            text("Mara waits for her brother."),
            line(LineKind::Quote, "a promise was a promise"),
        ],
    );
    let page = page_of(&made.unwrap());
    let held = bench.page(&page);
    let kinds: Vec<&str> = held.blocks.iter().map(|block| block.kind.as_str()).collect();
    assert_eq!(kinds, ["heading", "paragraph", "passage"]);
    assert!(held.blocks.iter().all(|block| block.author == NoteAuthor::Agent));
    let source = &held.blocks[2].sources.as_ref().unwrap()[0];
    assert_eq!((source.href.as_deref(), source.chapter), (Some("s1"), Some(1)));
    let (first, second) = (held.blocks[0].id.clone(), held.blocks[1].id.clone());
    let changed = change(
        &bench,
        &page,
        vec![
            Tweak::Move {
                block: second.clone(),
                beside: Beside::Start,
            },
            Tweak::Reword {
                block: second,
                text: "Mara still waits for her brother.".to_owned(),
                kind: Some(LineKind::Callout),
            },
            Tweak::Remove { block: first },
        ],
    );
    let changed = changed.unwrap();
    assert_eq!(
        bench.texts(&page),
        ["Mara still waits for her brother.", "a promise was a promise"]
    );
    let last = Notebook::last_written(&bench.db, "ann", Some(&page), 0).unwrap();
    assert_eq!(last.as_deref(), Some(changed.id.as_str()));
    bench.undo(&changed);
    assert_eq!(
        bench.texts(&page),
        ["Waiting", "Mara waits for her brother.", "a promise was a promise"]
    );
}

#[test]
fn a_named_page_is_linked_where_it_is_named_and_otherwise_below() {
    let bench = session();
    let mara = page_of(&make(&bench, "Mara", vec![text("She waits.")]).unwrap());
    let linking = |words: &str| Line {
        links: vec![mara.clone()],
        ..text(words)
    };
    let lines = vec![linking("The rope matters to Mara."), linking("The lamp stays lit.")];
    let rope = page_of(&make(&bench, "The rope", lines).unwrap());
    let held = bench.page(&rope);
    let kinds: Vec<&str> = held.blocks.iter().map(|block| block.kind.as_str()).collect();
    assert_eq!(kinds, ["paragraph", "paragraph", "link"]);
    assert_eq!(held.links.iter().filter(|link| link.page == mara).count(), 2);
    let itself = Tweak::Link {
        block: None,
        to: rope.clone(),
    };
    assert_eq!(code(change(&bench, &rope, vec![itself])), "notebook_links_to_itself");
}

#[test]
fn what_is_ahead_or_was_never_in_the_book_is_refused_and_nothing_is_written() {
    let bench = session();
    let page = page_of(&make(&bench, "Mara", vec![text("She waits.")]).unwrap());
    for (line, refused) in [
        (text("Ilse Brandt will put out the lamp."), "notebook_past_place"),
        (
            line(LineKind::Quote, "she rowed away at dawn"),
            "notebook_quote_not_found",
        ),
        (
            text("It says \u{201c}nobody ever came back to her\u{201d} somewhere."),
            "notebook_quote_not_found",
        ),
        (text("  "), "notebook_line_empty"),
        (line(LineKind::Picture, "web"), "notebook_no_such_picture"),
    ] {
        let tweaks = vec![add(text("This would have been fine.")), add(line)];
        assert_eq!(code(change(&bench, &page, tweaks)), refused);
    }
    assert_eq!(bench.texts(&page), ["She waits."]);
}

#[test]
fn a_picture_drawn_while_talking_stays_with_its_words() {
    let bench = session();
    let drawn = json!({"surface": "agent-web", "plain": "Mara, tied to her brother."});
    let picture = Line {
        picture: Some(drawn),
        ..line(LineKind::Picture, "")
    };
    let page = page_of(&make(&bench, "Mara", vec![picture]).unwrap());
    let kept = &bench.page(&page).blocks[0];
    assert_eq!(
        (kept.kind.as_str(), kept.text.as_str()),
        ("picture", "Mara, tied to her brother.")
    );
    assert_eq!(kept.fields.as_ref().unwrap()["surface"], "agent-web");
    let source = &kept.sources.as_ref().unwrap()[0];
    assert_eq!((source.book.as_deref(), source.href.as_deref()), (Some("tide"), None));
}

#[test]
fn a_picture_that_rests_on_a_sentence_names_the_passage() {
    let bench = session();
    let quote = "a promise was a promise";
    let picture = |quote: &str| Line {
        picture: Some(json!({"plain": "Mara, at the shore.", "chapter": 9, "quote": quote})),
        ..line(LineKind::Picture, "")
    };
    let lines = vec![picture(quote), picture("words the book never had")];
    let page = page_of(&make(&bench, "Mara", lines).unwrap());
    let kept = bench.page(&page).blocks;
    let sources: Vec<_> = kept.iter().map(|block| &block.sources.as_ref().unwrap()[0]).collect();
    assert!(sources[0].href.is_some() && sources[0].start < sources[0].end);
    assert_ne!(
        sources[0].chapter,
        Some(9),
        "the book says which chapter it is, not the agent"
    );
    assert_eq!((&sources[1].href, sources[1].start), (&None, None));
}
