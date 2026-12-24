use std::collections::BTreeMap;

use rusqlite::types::ValueRef;
use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_contract::types::{NoteBlock, NotePage};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Packet, Tidied, Tidying};

use crate::bench::{Bench, Shelf};
use crate::measuring::{Book, folder, leave, shelve};
use crate::tidying::{pages, titled};

const BOOK: &str = "the-salt-road";
const SALT_ROAD: &str = include_str!("../../../../tests/fixtures/notebook-tidy/the-salt-road.json");
const RECORDED: [(&str, &str); 4] = [
    (
        "chatgpt-short",
        include_str!("../../../../tests/fixtures/notebook-tidy/recorded/chatgpt-short.json"),
    ),
    (
        "chatgpt-medium",
        include_str!("../../../../tests/fixtures/notebook-tidy/recorded/chatgpt-medium.json"),
    ),
    (
        "chatgpt-long",
        include_str!("../../../../tests/fixtures/notebook-tidy/recorded/chatgpt-long.json"),
    ),
    (
        "claude-long",
        include_str!("../../../../tests/fixtures/notebook-tidy/recorded/claude-long.json"),
    ),
];
const TABLES: [&str; 6] = [
    "notebook_page",
    "notebook_block",
    "notebook_link",
    "notebook_source",
    "notebook_change",
    "notebook_change_page",
];

#[derive(Deserialize)]
struct Recorded {
    left: Vec<String>,
    pages: BTreeMap<String, Earlier>,
    questions: BTreeMap<String, String>,
    answer: Value,
}

#[derive(Deserialize)]
struct Earlier {
    title: String,
    kind: String,
}

struct Replayed {
    packet: Packet,
    tidying: Tidying,
    pages: Vec<NotePage>,
}

fn on_new_pages(recorded: &Recorded, packet: &Packet) -> Value {
    let mut answer = recorded.answer.clone();
    let notes = answer["notes"].as_array_mut().unwrap();
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    for (at, note) in notes.iter_mut().enumerate() {
        let name = note["page"].as_str().unwrap().to_owned();
        if let Some(page) = recorded.pages.get(&name) {
            first.entry(name).or_insert_with(|| format!("n{}", at + 1));
            (note["page"], note["title"], note["kind"]) = (json!(""), json!(page.title), json!(page.kind));
        }
    }
    for link in notes.iter_mut().flat_map(|note| note["links"].as_array_mut().unwrap()) {
        if let Some(now) = first.get(link.as_str().unwrap()) {
            *link = json!(now);
        }
    }
    let replies = answer.get_mut("answers").and_then(Value::as_array_mut);
    for reply in replies.into_iter().flatten() {
        if let Some(question) = recorded.questions.get(reply["question"].as_str().unwrap()) {
            let at = packet.scraps.iter().position(|scrap| scrap.text == *question).unwrap();
            reply["question"] = json!(format!("s{}", at + 1));
        }
    }
    answer
}

fn rows(bench: &Bench) -> Value {
    let table = |name: &&str| {
        let mut every = bench.db.prepare(&format!("SELECT * FROM {name}")).unwrap();
        let columns: Vec<String> = every.column_names().into_iter().map(str::to_owned).collect();
        let row = |row: &rusqlite::Row<'_>| {
            let held = columns.iter().enumerate().map(|(at, column)| {
                let value = match row.get_ref(at)? {
                    ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                    ValueRef::Integer(number) => json!(number),
                    ValueRef::Real(number) => json!(number),
                    ValueRef::Text(text) => json!(String::from_utf8_lossy(text)),
                };
                Ok((column.clone(), value))
            });
            held.collect::<rusqlite::Result<serde_json::Map<String, Value>>>()
        };
        let rows = every.query_map([], row).unwrap().map(Result::unwrap);
        ((*name).to_owned(), Value::Array(rows.map(Value::Object).collect()))
    };
    Value::Object(TABLES.iter().map(table).collect())
}

fn replayed(name: &str) -> Replayed {
    let (_, text) = RECORDED.iter().find(|(held, _)| *held == name).unwrap();
    let recorded: Recorded = serde_json::from_str(text).unwrap();
    let book: Book = serde_json::from_str(SALT_ROAD).unwrap();
    let bench = Bench::new();
    shelve(&bench, BOOK, &book, false);
    for question in recorded.questions.values() {
        let asked = json!({"id": "earlier", "text": question, "section": 1, "at": bench.now()});
        bench.tell("asked", BOOK, &asked);
    }
    for session in book
        .sessions
        .iter()
        .filter(|session| recorded.left.contains(&session.length))
    {
        leave(&bench, BOOK, session);
    }
    let packet = Notebook::packet::<Shelf>(&bench.db, "ann", BOOK, bench.now());
    let mut packet = packet.unwrap().unwrap();
    packet
        .scraps
        .sort_by_key(|scrap| recorded.questions.values().any(|question| *question == scrap.text));
    let answer = on_new_pages(&recorded, &packet);
    let tidying = Notebook::judged(&packet, &answer).unwrap().unwrap();
    let filed = Notebook::tidy::<Shelf>(&bench.db, "ann", &packet, &tidying, bench.now()).unwrap();
    assert!(matches!(filed, Tidied::Applied(_)), "{filed:?}");
    let pages = pages(&bench);
    if let Some(folder) = folder("WORDPERCH_TIDY_REPLAYS") {
        let left: Vec<&str> = tidying.dropped.clone();
        let told = json!({"pages": pages, "rows": rows(&bench), "leftOut": left});
        std::fs::write(folder.join(format!("{name}.json")), told.to_string()).unwrap();
    }
    Replayed { packet, tidying, pages }
}

fn blocks<'a>(pages: &'a [NotePage], kind: &str) -> Vec<&'a NoteBlock> {
    let every = pages.iter().flat_map(|page| &page.blocks);
    every.filter(|block| block.kind == kind).collect()
}

fn field<'a>(block: &'a NoteBlock, name: &str) -> Option<&'a str> {
    block.fields.as_ref()?.get(name)?.as_str()
}

#[test]
fn a_recorded_answer_never_changes_the_words_of_the_readers_question() {
    let questions = |name: &str| {
        let Replayed { packet, pages, .. } = replayed(name);
        let prompts = blocks(&pages, "prompt");
        let theirs = prompts.iter().filter(|block| field(block, "from").is_none());
        let mut asked: Vec<String> = theirs.map(|block| block.text.clone()).collect();
        for question in &asked {
            assert!(packet.scraps.iter().any(|scrap| scrap.text == *question), "{question}");
        }
        for paragraph in blocks(&pages, "paragraph") {
            assert!(!paragraph.text.contains("ou asked whether"), "{}", paragraph.text);
            assert!(!paragraph.text.contains("ou also asked"), "{}", paragraph.text);
        }
        asked.sort();
        asked
    };
    assert_eq!(
        questions("chatgpt-short"),
        ["Why did Tove turn their father's chair to face the wall?"]
    );
    assert_eq!(
        questions("chatgpt-medium"),
        [
            "Did Pell know that the wall was in danger?",
            "Is that kindness or cowardice?"
        ]
    );
    assert_eq!(
        questions("claude-long"),
        [
            "Is Ines going to go back to the city?",
            "Why does Hanne give Pell her shovel?"
        ]
    );
}

#[test]
fn a_recorded_answer_that_names_a_scrap_is_put_with_the_question_in_it() {
    let Replayed { tidying, pages, .. } = replayed("chatgpt-medium");
    assert_eq!(tidying.dropped, Vec::<&str>::new());
    let pell = titled(&pages, "Pell");
    let question = pell.blocks.iter().find(|block| block.kind == "prompt").unwrap();
    assert_eq!(question.text, "Did Pell know that the wall was in danger?");
    assert!(
        field(question, "answer")
            .unwrap()
            .starts_with("Yes. Pell had seen the wet stones")
    );
    let notice = tidying.edits.notice.unwrap();
    assert!(
        notice.contains("Did Pell know that the wall was in danger?"),
        "{notice}"
    );
}

#[test]
fn a_recorded_quotation_shows_no_stray_mark() {
    for (name, _) in RECORDED {
        for passage in blocks(&replayed(name).pages, "passage") {
            let text = format!(" {} ", passage.text);
            let opened = text.matches(" '").count();
            let closed = [" ", ",", "."].map(|after| text.matches(&format!("'{after}")).count());
            assert_eq!(opened, closed.iter().sum::<usize>(), "{name}: {}", passage.text);
        }
    }
    let Replayed { pages, .. } = replayed("chatgpt-long");
    let shown: Vec<&str> = blocks(&pages, "passage")
        .iter()
        .map(|block| block.text.as_str())
        .collect();
    assert!(shown.contains(&"'If I'd written it down,' he said, 'it would have been so.'"));
    assert!(shown.contains(&"'You start with the last thing,' she told him, 'and then everybody shouts at you.'"));
}
