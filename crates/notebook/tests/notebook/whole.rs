use serde_json::{Value, json};
use wordperch_contract::types::{
    NoteAuthor, NoteChangeBlock, NoteOperation, NotePage, NotePageChange, NotePageChangeOrigin, NoteRemoveBlock,
};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Edits, Notebook as _, Operation, PageEdit, Step, Tidied, Whole};

use crate::bench::{Bench, Shelf, at, edit, page as fresh, rewrite, words};
use crate::tidying::{first_answer, packet, scrap, session, tidy};

const FINISHED: i64 = 1_800_000_500;

pub(crate) fn whole(bench: &Bench) -> Option<Whole> {
    Notebook::whole::<Shelf>(&bench.db, "ann", "tide", FINISHED).unwrap()
}

fn said(text: &str, from: &[&str]) -> Value {
    json!({"text": text, "from": from})
}

fn moment(text: &str, from: &str) -> Value {
    json!({"text": text, "from": [from], "ends": false})
}

fn story() -> Value {
    json!({
        "about": "fiction",
        "made": [said("She can\u{2019}t stop waiting.", &["s1"])],
        "things": [
            {"name": "Mara", "kind": "person", "moments": [
                moment("Mara keeps the lamp lit.", "s1"), moment("Mara blames the storm.", "s2")]},
            {"name": "The lamp", "kind": "thing", "moments": [moment("It is lit every night.", "s1")]},
        ],
        "ties": [{"one": "mara", "other": "The Lamp", "moments": [moment("keeps it lit", "s1")]}],
        "wondered": [{"question": said("Why did her brother leave?", &["s3"]), "answer": said("", &[])}],
        "changed": [{"about": "The waiting", "before": said("Waiting is loyal.", &["s1"]),
            "after": said("Waiting is a habit.", &["s2"])}],
        "meets": [],
    })
}

fn put(bench: &Bench, whole: &Whole, answer: &Value) -> Result<NotePageChange, &'static str> {
    let written = Notebook::judged_whole(whole, answer)?.ok_or("nothing")?;
    match Notebook::save_whole::<Shelf>(&bench.db, "ann", whole, &written, bench.now()).unwrap() {
        Tidied::Applied(applied) => Ok(applied.change),
        Tidied::Shown => Err("only shown"),
        Tidied::Refused(code) => Err(code),
    }
}

pub(crate) fn finished() -> Bench {
    let bench = session();
    bench.reach("tide", 4, 900);
    bench
}

fn page(bench: &Bench) -> NotePage {
    let id = whole(bench).unwrap().page.unwrap().id;
    bench.page(&id)
}

fn parts(page: &NotePage) -> Vec<(String, String)> {
    let part = |fields: &Option<std::collections::BTreeMap<String, Value>>| {
        let part = fields.as_ref().and_then(|fields| fields.get("part"));
        part.and_then(Value::as_str).unwrap_or("").to_owned()
    };
    let blocks = page.blocks.iter();
    blocks.map(|block| (part(&block.fields), block.text.clone())).collect()
}

fn by_hand(bench: &Bench, operation: NoteOperation) {
    let page = page(bench);
    let operations = vec![Operation {
        operation,
        places: Vec::new(),
    }];
    let edit = PageEdit {
        page: page.page.id,
        revision: page.page.revision,
        operations,
    };
    bench
        .apply(&Edits::by_hand(bench.operation(), Step::Edit(edit)))
        .unwrap();
}

#[test]
fn a_finished_book_goes_on_one_page_where_every_statement_names_its_source() {
    let bench = finished();
    let change = put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    assert_eq!(
        change.summary.as_deref(),
        Some("WordPerch put The tide book on one page.")
    );
    let page = page(&bench);
    assert_eq!(
        (page.page.kind.as_str(), page.page.title.as_str()),
        ("book", "The tide book")
    );
    assert!(!page.page.kind_can_change);
    let parts = parts(&page);
    let names: Vec<&str> = parts.iter().map(|(part, _)| part.as_str()).collect();
    let expected = [
        "made", "thing", "thing", "thing", "tie", "wondered", "changed", "changed",
    ];
    assert_eq!(names, expected);
    for block in &page.blocks {
        assert_eq!(block.author, NoteAuthor::Agent);
        assert!(!block.sources.as_ref().unwrap().is_empty(), "{}", block.text);
    }
    let fields = |at: usize| page.blocks[at].fields.clone().unwrap();
    assert_eq!(fields(0)["own"], true, "the reader said it themselves");
    assert!(!fields(1).contains_key("own"));
    assert_eq!((&fields(1)["chapter"], &fields(2)["chapter"]), (&json!(1), &json!(2)));
    assert_eq!(
        (&fields(4)["one"], &fields(4)["other"]),
        (&json!("Mara"), &json!("The lamp"))
    );
    assert_eq!(fields(6)["pair"], fields(7)["pair"]);
}

#[test]
fn the_page_takes_nothing_out_of_the_journal_or_away_from_tidying() {
    let bench = finished();
    put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    assert_eq!((journal.scrap_count, journal.questions.len()), (3, 0));
    let packet = packet(&bench).unwrap();
    assert_eq!(
        (packet.scraps.len(), packet.pages.len(), packet.questions.len()),
        (3, 0, 0)
    );
}

#[test]
fn a_statement_without_a_real_source_refuses_the_whole_answer() {
    let bench = finished();
    let whole = whole(&bench).unwrap();
    let with = |path: &str, value: Value| {
        let mut answer = story();
        *answer.pointer_mut(path).unwrap() = value;
        put(&bench, &whole, &answer).unwrap_err()
    };
    assert_eq!(with("/made/0/from", json!([])), "whole_no_such_source");
    assert_eq!(with("/made/0/from", json!(["s9"])), "whole_no_such_source");
    assert_eq!(with("/things/0/moments/0/from", json!(["1"])), "whole_no_such_source");
    assert_eq!(with("/ties/0/other", json!("Tobias")), "whole_no_such_thing");
    assert_eq!(with("/changed/0/after/from", json!(["s1"])), "whole_same_source_twice");
    assert_eq!(with("/made/0/text", json!("- one\n- two")), "whole_not_one_idea");
    let many = vec![said("One more thing.", &["s1"]); 6];
    assert_eq!(with("/made", json!(many)), "whole_too_much");
    assert_eq!(with("/about", json!("poetry")), "whole_unreadable");
    assert!(self::whole(&bench).unwrap().page.is_none());
}

#[test]
fn a_book_marked_finished_early_says_nothing_from_the_pages_they_skipped() {
    let bench = session();
    let whole = whole(&bench).unwrap();
    let mut answer = story();
    answer["made"][0]["text"] = json!("It was Ilse Brandt who put out the lamp for good.");
    assert_eq!(put(&bench, &whole, &answer), Err("whole_past_the_reader"));
    assert!(put(&bench, &whole, &story()).is_ok());
}

#[test]
fn bringing_the_page_up_to_date_keeps_what_the_reader_wrote_and_leaves_out_what_they_removed() {
    let bench = finished();
    put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    let before = page(&bench);
    by_hand(
        &bench,
        NoteOperation::Change(NoteChangeBlock {
            r#type: "change".into(),
            block: before.blocks[0].id.clone(),
            kind: None,
            text: Some("I waited with her.".into()),
            depth: None,
            fields: None,
            spans: None,
            sources: None,
        }),
    );
    by_hand(
        &bench,
        NoteOperation::Remove(NoteRemoveBlock {
            r#type: "remove".into(),
            block: before.blocks[3].id.clone(),
        }),
    );
    scrap(&bench, "n4", 4, "put out the lamp", "So that is how it ends.");
    let again = whole(&bench).unwrap();
    assert_eq!(again.scraps.len(), 4, "scraps on the page still count");
    let asked = Notebook::asking_whole(&again).prompt;
    assert!(asked.contains("I waited with her.") && asked.contains("- It is lit every night."));
    let mut answer = story();
    answer["made"]
        .as_array_mut()
        .unwrap()
        .push(said("So that is how it ends.", &["s4"]));
    let change = put(&bench, &again, &answer).unwrap();
    let after = page(&bench);
    let texts: Vec<String> = parts(&after).into_iter().map(|(_, text)| text).collect();
    assert_eq!(texts.iter().filter(|text| *text == "I waited with her.").count(), 1);
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("stop waiting") || text == "It is lit every night.")
    );
    assert!(texts.contains(&"So that is how it ends.".to_owned()));
    assert_eq!(
        texts.iter().filter(|text| *text == "Mara keeps the lamp lit.").count(),
        1
    );

    Notebook::undo(&bench.db, "ann", &change.id, bench.now()).unwrap();
    let texts: Vec<String> = parts(&page(&bench)).into_iter().map(|(_, text)| text).collect();
    assert!(texts.contains(&"I waited with her.".to_owned()));
    assert!(!texts.contains(&"So that is how it ends.".to_owned()));
}

#[test]
fn a_line_changed_by_asking_for_it_stays_too() {
    let bench = finished();
    put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    let before = page(&bench);
    let reworded = rewrite(&before.blocks[1].id, "Mara tends the lamp for others.");
    let step = edit(
        &before.page.id,
        before.page.revision,
        &[reworded],
        &[at("tide", 4, 900)],
    );
    bench.done(NotePageChangeOrigin::Talk, vec![step]);
    scrap(&bench, "n4", 4, "put out the lamp", "So that is how it ends.");
    put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    let texts: Vec<String> = parts(&page(&bench)).into_iter().map(|(_, text)| text).collect();
    assert!(
        texts.contains(&"Mara tends the lamp for others.".to_owned()),
        "{texts:?}"
    );
    assert!(!texts.contains(&"Mara keeps the lamp lit.".to_owned()), "{texts:?}");
}

#[test]
fn reading_the_book_again_hides_the_page_from_a_model_and_leaves_it_alone() {
    let bench = finished();
    put(&bench, &whole(&bench).unwrap(), &story()).unwrap();
    let id = page(&bench).page.id;
    bench.reach("tide", 1, 0);
    let shown = Notebook::readable::<Shelf>(&bench.db, "ann", &id).map(|page| page.blocks.len());
    assert!(shown.is_err() || shown.is_ok_and(|blocks| blocks == 0));
    assert!(whole(&bench).is_none(), "nothing is rewritten half way through");
    assert_eq!(bench.page(&id).blocks.len(), 8, "the reader still has it");
}

#[test]
fn a_private_book_gives_nothing_and_takes_its_page_along() {
    let bench = finished();
    let ready = whole(&bench).unwrap();
    put(&bench, &ready, &story()).unwrap();
    bench.tell("private", "tide", &json!(true));
    assert!(Notebook::whole::<Shelf>(&bench.db, "ann", "tide", FINISHED).is_err());
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", "tide", bench.now()).unwrap();
    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    assert_eq!((journal.page_count, journal.scrap_count), (0, 3));
}

#[test]
fn notes_made_by_tidying_are_sources_and_lead_back_to_their_page() {
    let bench = session();
    tidy(&bench, &packet(&bench).unwrap(), &first_answer()).unwrap();
    bench.reach("tide", 4, 900);
    let whole = whole(&bench).unwrap();
    let at = whole.notes.iter().position(|note| note.title == "Mara").unwrap();
    let name = format!("n{}", at + 1);
    let answer = json!({"about": "fiction", "made": [said("Loyalty costs Mara years.", &[&name])],
        "things": [], "ties": [], "wondered": [], "changed": [], "meets": []});
    put(&bench, &whole, &answer).unwrap();
    let page = page(&bench);
    let fields = page.blocks[0].fields.clone().unwrap();
    assert_eq!(fields["pages"], json!([whole.notes[at].page]));
}

#[test]
fn three_hundred_notes_stay_within_the_request_and_none_sends_nothing() {
    let bare = Bench::new();
    bare.reach("tide", 4, 900);
    assert!(whole(&bare).is_none());
    let bench = finished();
    for at in 0..300 {
        let words = format!("Thought {at}. {}", "It keeps coming back to the tide. ".repeat(8));
        scrap(&bench, &format!("m{at}"), 1 + at % 4, "lit the lamp", &words);
    }
    let whole = whole(&bench).unwrap();
    assert_eq!(whole.kept, 303, "the page says how many there were");
    assert!((20..=120).contains(&whole.scraps.len()), "{}", whole.scraps.len());
    let asking = Notebook::asking_whole(&whole);
    assert!(asking.prompt.len() < 60_000, "{}", asking.prompt.len());
}

#[test]
fn a_book_of_ideas_uses_the_same_page() {
    let bench = finished();
    let answer = json!({"about": "nonfiction", "made": [said("Loyalty can be a habit.", &["s1"])],
        "things": [{"name": "Loyalty", "kind": "idea", "moments": [moment("It is shown as a choice.", "s1")]}],
        "ties": [], "wondered": [], "changed": [], "meets": []});
    put(&bench, &whole(&bench).unwrap(), &answer).unwrap();
    assert_eq!(page(&bench).blocks[1].fields.as_ref().unwrap()["thing"], "idea");
    assert_eq!(whole(&bench).unwrap().about.as_deref(), Some("nonfiction"));
}

fn with_another_book() -> Bench {
    let bench = finished();
    bench.reach("gate", 2, 0);
    let mut line = words("g1", "Osric Pell calls loyalty a debt.");
    line["sources"] = json!([{"kind": "note", "id": "far", "book": "gate", "href": "one", "start": 1, "end": 5}]);
    let page = fresh("debts", Some("gate"), &[line]);
    bench.done(NotePageChangeOrigin::Reader, vec![Step::Make(page)]);
    bench
}

fn meeting() -> Value {
    let mut answer = story();
    answer["meets"] = json!([{"text": "Osric Pell would say Mara is paying a debt.", "from": ["s1"], "other": ["o1"]}]);
    answer
}

fn met(bench: &Bench) -> usize {
    parts(&page(bench)).iter().filter(|(part, _)| part == "meets").count()
}

#[test]
fn where_it_meets_another_book_names_a_source_in_each() {
    let bench = with_another_book();
    let whole = whole(&bench).unwrap();
    assert!(
        Notebook::asking_whole(&whole)
            .prompt
            .contains("o1 (from \"The gate book\"")
    );
    put(&bench, &whole, &meeting()).unwrap();
    let page = page(&bench);
    let line = page.blocks.last().unwrap();
    let books: Vec<_> = line
        .sources
        .iter()
        .flatten()
        .filter_map(|source| source.book.as_deref())
        .collect();
    assert_eq!(books, ["tide", "gate"]);
    assert_eq!(line.fields.as_ref().unwrap()["title"], "The gate book");
    let mut one_sided = meeting();
    one_sided["meets"][0]["other"] = json!([]);
    assert_eq!(
        put(&bench, &self::whole(&bench).unwrap(), &one_sided),
        Err("whole_no_one_other_book")
    );
}

#[test]
fn another_book_is_named_nowhere_else_on_the_page() {
    let bench = with_another_book();
    let mut answer = meeting();
    answer["made"][0]["text"] = json!("It is what Osric Pell said about debts.");
    assert_eq!(
        put(&bench, &whole(&bench).unwrap(), &answer),
        Err("whole_other_book_out_of_place")
    );
}

#[test]
fn a_private_book_is_kept_out_of_the_pages_of_others() {
    let bench = with_another_book();
    bench.tell("private", "gate", &json!(true));
    assert_eq!(whole(&bench).unwrap().elsewhere, []);

    let bench = with_another_book();
    let made = put(&bench, &whole(&bench).unwrap(), &meeting()).unwrap();
    put(&bench, &whole(&bench).unwrap(), &meeting()).unwrap();
    assert_eq!((met(&bench), parts(&page(&bench)).len()), (1, 9));
    bench.tell("private", "gate", &json!(true));
    let id = made.pages[0].page.clone();
    let read = || Notebook::readable::<Shelf>(&bench.db, "ann", &id).unwrap().blocks.len();
    assert_eq!(read(), 8, "a model is kept from it at once");
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", "gate", bench.now()).unwrap();
    assert_eq!(
        (met(&bench), parts(&page(&bench)).len()),
        (0, 8),
        "the rest of the page stays"
    );
    let kept: i64 = bench
        .db
        .query_row(
            "SELECT count(*) FROM notebook_change_page WHERE instr(before, 'Osric')>0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 0, "nor can an undo bring it back");
}
