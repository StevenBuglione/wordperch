use serde_json::{Value, json};
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Step};

use crate::bench::{Bench, Shelf, at, edit, page, words};
use crate::tidying::{first_answer, left, next_session, note, packet, pages, session, tidy, titled};

const TIDIED: [&str; 9] = [
    "loyalty",
    "a promise was a promise",
    "Would you keep",
    "Tobias blames",
    "Why did her brother",
    "Mara lights the lamp",
    "The missing rope",
    "The story so far",
    "feels no guilt",
];

fn everything(bench: &Bench) -> String {
    let mut all = String::new();
    for sql in [
        "SELECT title||coalesce(title_places,'') FROM notebook_page",
        "SELECT text||coalesce(fields,'')||coalesce(spans,'')||coalesce(sources,'') FROM notebook_block",
        "SELECT coalesce(summary,'')||coalesce(notice,'')||did||coalesce(kept,'') FROM notebook_change",
        "SELECT before FROM notebook_change_page",
    ] {
        let mut statement = bench.db.prepare(sql).unwrap();
        for row in statement.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            all.push_str(&row.unwrap());
            all.push('\n');
        }
    }
    all
}

fn forget(bench: &Bench, book: &str) -> Vec<(String, i64)> {
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", book, bench.now()).unwrap()
}

fn assert_nothing_tidied(bench: &Bench) {
    let all = everything(bench);
    for words in TIDIED {
        assert!(!all.contains(words), "{words} is still in {all}");
    }
}

#[test]
fn everything_tidying_wrote_goes_with_its_history_and_the_scraps_are_new_again() {
    let bench = session();
    let first = tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    next_session(&bench);
    let packet = packet(&bench).unwrap();
    let mara = packet.pages.iter().position(|page| page.title == "Mara").unwrap() + 1;
    let more = json!({
        "about": "fiction",
        "notes": [note(&format!("p{mara}"), "", "idea", "Her brother feels no guilt.", &["s1"])],
        "story": {"title": "", "text": "Mara lights the lamp for a brother who had left."},
    });
    tidy(&bench, &packet, &more).unwrap();
    assert_eq!(forget(&bench, "harbour"), [], "another book's notes stay");
    assert_eq!(pages(&bench).len(), 4);
    let told = forget(&bench, "tide");
    assert_eq!(told.len(), 4, "open pages are told");
    assert_eq!(pages(&bench).len(), 0);
    assert_nothing_tidied(&bench);
    let changes: i64 = bench
        .db
        .query_row("SELECT count(*) FROM notebook_change", [], |r| r.get(0))
        .unwrap();
    assert_eq!(changes, 0);
    assert!(Notebook::undo(&bench.db, "ann", &first.id, bench.now()).is_err());
    assert_eq!(left(&bench), 4, "nothing says these were filed");
    assert_eq!(forget(&bench, "tide"), []);
}

#[test]
fn the_readers_own_words_stay_and_an_undo_brings_no_tidied_words_back() {
    let bench = session();
    tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    let made = pages(&bench);
    let mara = titled(&made, "Mara").clone();
    let rope = titled(&made, "The missing rope").clone();
    let story = titled(&made, "The story so far").clone();
    let id = |page: &wordperch_contract::types::NotePage, at: usize| page.blocks[at].id.clone();
    bench.edit(
        &mara.page.id,
        &[json!({"type": "insert", "block": words("mine-own", "I would have rowed out.")})],
    );
    let removed = bench.edit(&mara.page.id, &[json!({"type": "remove", "block": id(&mara, 0)})]);
    let chat = |page: &str, operation: Value| {
        let revision = bench.page(page).page.revision;
        let steps = vec![edit(page, revision, &[operation], &[at("tide", 2, 1)])];
        bench.done(NotePageChangeOrigin::Chat, steps)
    };
    chat(
        &rope.page.id,
        json!({"type": "change", "block": id(&rope, 0), "text": "Tobias blames only the storm."}),
    );
    let rewritten = bench.edit(
        &story.page.id,
        &[json!({"type": "change", "block": id(&story, 0), "text": "My own story."})],
    );
    let renamed = bench.edit(&story.page.id, &[json!({"type": "title", "title": "My telling"})]);
    forget(&bench, "tide");
    assert_nothing_tidied(&bench);
    assert_eq!(bench.texts(&mara.page.id), ["I would have rowed out."]);
    assert_eq!(bench.page(&mara.page.id).page.title, "");
    assert_eq!(bench.texts(&story.page.id), ["My own story."]);
    assert_eq!(bench.page(&story.page.id).page.title, "My telling");
    for change in [&renamed, &rewritten, &removed] {
        bench.undo(change);
    }
    assert_nothing_tidied(&bench);
    assert_eq!(bench.texts(&story.page.id), ["My own story."]);
    assert_eq!(bench.texts(&mara.page.id), ["I would have rowed out."]);
}

#[test]
fn a_block_tidying_only_changed_goes_back_to_what_it_was() {
    let bench = session();
    let place = at("tide", 1, 5);
    let mut made = page("told", Some("tide"), &[words("story-told", "Mara waits.")]);
    made.kind = Some("story".to_owned());
    made.places = vec![place.clone()];
    for draft in &mut made.blocks {
        draft.places = vec![place.clone()];
    }
    bench.done(NotePageChangeOrigin::Chat, vec![Step::Make(made)]);
    let mut answer = first_answer();
    answer["story"]["title"] = json!("");
    tidy(&bench, &packet(&bench).unwrap(), &answer).unwrap();
    assert_eq!(
        bench.texts("my-page-told"),
        ["Mara lights the lamp and waits for her brother's boat."]
    );
    forget(&bench, "tide");
    assert_eq!(bench.texts("my-page-told"), ["Mara waits."]);
    assert_nothing_tidied(&bench);
}
