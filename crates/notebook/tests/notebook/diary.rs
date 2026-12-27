use serde_json::json;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{DiaryEntry, DiaryLine, DiaryPlace, DiaryState, DiaryWish, Notebook as _, Recall};
use wordperch_store::Result;

use crate::bench::{Bench, START, Shelf, rewrite, words};

const PAGE: &str = "00000000-0000-4000-8000-0000000000aa";
const FIRST: &str = "00000000-0000-4000-8000-000000000001";
const SECOND: &str = "00000000-0000-4000-8000-000000000002";

fn entry(id: &str, title: &str, lines: &[&str]) -> DiaryEntry {
    let line = |text: &&str| DiaryLine {
        text: (*text).to_owned(),
        place: Some(DiaryPlace {
            edition: "first".to_owned(),
            section: 1,
            href: "s1".to_owned(),
            start: 0,
            end: 10,
            chapter: Some(1),
        }),
    };
    DiaryEntry {
        id: id.to_owned(),
        book: "tide".to_owned(),
        title: title.to_owned(),
        day: "26 December 2026".to_owned(),
        lines: lines.iter().map(line).collect(),
    }
}

impl Bench {
    fn write(&self, entry: &DiaryEntry) -> Result<()> {
        let wish = DiaryWish {
            page: PAGE,
            name: "Reading diary",
            entry,
            summary: "Reading diary added a book",
        };
        Notebook::write_in_diary::<Shelf>(&self.db, "ann", &wish, self.now())
    }

    fn take(&self, entry: &str) -> bool {
        Notebook::take_from_diary(&self.db, "ann", entry, self.now()).unwrap()
    }

    fn state(&self, reader: &str) -> DiaryState {
        Notebook::diary(&self.db, reader, PAGE).unwrap().state
    }
}

#[test]
fn the_newest_book_is_on_top_and_its_line_leads_back_to_its_place() {
    let bench = Bench::new();
    assert_eq!(bench.state("ann"), DiaryState::Gone);
    bench.write(&entry(FIRST, "Emma", &["A line."])).unwrap();
    bench.write(&entry(SECOND, "Persuasion", &[])).unwrap();
    assert_eq!(
        bench.texts(PAGE),
        ["Persuasion", "26 December 2026", "Emma", "26 December 2026", "A line."]
    );
    let line = bench.block(PAGE, &format!("{FIRST}-line-1"));
    let source = &line.sources.unwrap()[0];
    assert_eq!((source.kind.as_str(), source.href.as_deref()), ("passage", Some("s1")));
    assert_eq!((source.book.as_deref(), source.end), (Some("tide"), Some(10)));
    let diary = Notebook::diary(&bench.db, "ann", PAGE).unwrap();
    let held: Vec<_> = diary
        .entries
        .iter()
        .map(|kept| (kept.id.as_str(), kept.lines.len()))
        .collect();
    assert_eq!((diary.state, held), (DiaryState::Open, vec![(SECOND, 0), (FIRST, 1)]));
    assert_eq!(bench.state("bob"), DiaryState::Gone);
}

#[test]
fn what_the_reader_wrote_above_the_entries_stays_above() {
    let bench = Bench::new();
    bench.write(&entry(FIRST, "Emma", &[])).unwrap();
    let intro = json!({"type": "insert", "block": words("mine", "My year."), "before": format!("{FIRST}-title")});
    bench.edit(PAGE, &[intro]);
    bench.write(&entry(SECOND, "Persuasion", &[])).unwrap();
    assert_eq!(bench.texts(PAGE)[..3], ["My year.", "Persuasion", "26 December 2026"]);
    assert!(bench.take(SECOND));
    assert_eq!(bench.texts(PAGE), ["My year.", "Emma", "26 December 2026"]);
}

#[test]
fn taking_back_removes_one_entry_and_nothing_the_reader_touched() {
    let bench = Bench::new();
    bench.write(&entry(FIRST, "Emma", &["A line."])).unwrap();
    bench.write(&entry(SECOND, "Persuasion", &["Another."])).unwrap();
    assert!(bench.take(FIRST));
    assert!(bench.take(FIRST));
    assert_eq!(bench.texts(PAGE), ["Persuasion", "26 December 2026", "Another."]);
    bench.edit(PAGE, &[rewrite(&format!("{SECOND}-line-1"), "Another, and why.")]);
    assert!(!bench.take(SECOND));
    assert_eq!(bench.texts(PAGE).len(), 3);
}

#[test]
fn an_entry_with_the_readers_words_under_it_stays() {
    let bench = Bench::new();
    bench.write(&entry(FIRST, "Emma", &[])).unwrap();
    let thought = json!({"type": "insert", "block": words("mine", "I cried."), "after": format!("{FIRST}-day")});
    bench.edit(PAGE, &[thought]);
    assert!(!bench.take(FIRST));
    assert_eq!(bench.texts(PAGE).len(), 3);
}

#[test]
fn a_page_the_reader_deleted_is_never_written_to_again() {
    let bench = Bench::new();
    bench.write(&entry(FIRST, "Emma", &[])).unwrap();
    bench
        .db
        .execute("UPDATE notebook_page SET deleted_at=1 WHERE id=?", [PAGE])
        .unwrap();
    assert_eq!(bench.state("ann"), DiaryState::Gone);
    assert!(bench.write(&entry(SECOND, "Persuasion", &[])).is_err());
    assert!(bench.take(FIRST));
}

#[test]
fn a_book_kept_from_ai_is_written_down_and_stays_kept_from_ai() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    bench.write(&entry(FIRST, "Emma", &["A line."])).unwrap();
    let seen = || {
        let page = Notebook::readable::<Shelf>(&bench.db, "ann", PAGE).unwrap();
        page.blocks.into_iter().map(|block| block.text).collect::<Vec<_>>()
    };
    assert_eq!(seen(), ["Emma", "26 December 2026", "A line."]);
    bench.tell("private", "tide", &json!({}));
    bench.write(&entry(SECOND, "Emma again", &["Another."])).unwrap();
    assert_eq!(bench.texts(PAGE).len(), 6);
    assert_eq!(seen().join(""), "");
}

#[test]
fn an_answer_from_the_notes_leaves_out_a_line_of_a_book_kept_from_ai() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    bench
        .write(&entry(FIRST, "Emma", &["The lighthouse keeper slept."]))
        .unwrap();
    let found = || {
        let recall = Recall {
            book: None,
            words: vec!["lighthouse".to_owned(), "keeper".to_owned()],
        };
        Notebook::recalled::<Shelf>(&bench.db, "ann", &recall).unwrap().len()
    };
    assert_eq!(found(), 1);
    bench.tell("private", "tide", &json!({}));
    assert_eq!(found(), 0);
}

#[test]
fn a_line_in_the_diary_still_waits_in_its_books_journal() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    let note = json!({"id": "n1", "bookId": "tide", "href": "s1", "start": 0, "end": 10, "quote": "A line.", "body": "",
        "chapter": 1, "createdAt": START / 1_000, "updatedAt": START / 1_000});
    bench.tell("note", "tide", &note);
    bench.write(&entry(FIRST, "Emma", &["A line."])).unwrap();
    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    assert_eq!(journal.scrap_count, 1);
}

#[test]
fn keeping_a_book_from_ai_leaves_its_entry_and_forgetting_the_book_takes_it_out() {
    let bench = Bench::new();
    let mut other = entry(SECOND, "Persuasion", &["Another."]);
    "harbour".clone_into(&mut other.book);
    bench.write(&entry(FIRST, "Emma", &["A line."])).unwrap();
    bench.write(&other).unwrap();
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", "tide", bench.now()).unwrap();
    assert_eq!(bench.texts(PAGE).len(), 6);
    let told = Notebook::forget_diary::<Shelf>(&bench.db, "ann", "tide", bench.now()).unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!(bench.texts(PAGE), ["Persuasion", "26 December 2026", "Another."]);
    let kept: String = bench
        .db
        .query_row(
            "SELECT group_concat(before || did) FROM notebook_change_page JOIN notebook_change ON id=change_id",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!kept.contains("A line."));
    assert!(bench.take(FIRST));
    assert_eq!(bench.state("ann"), DiaryState::Open);
}
