use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_contract::types::NotePage;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Asking, Notebook as _, Packet, Search, Tidied};

use crate::bench::{Bench, Shelf, placed, words};

const BOOKS: [(&str, &str); 4] = [
    (
        "the-last-bell",
        include_str!("../../../../tests/fixtures/notebook-tidy/the-last-bell.json"),
    ),
    (
        "on-small-repairs",
        include_str!("../../../../tests/fixtures/notebook-tidy/on-small-repairs.json"),
    ),
    (
        "the-salt-road",
        include_str!("../../../../tests/fixtures/notebook-tidy/the-salt-road.json"),
    ),
    (
        "the-patient-map",
        include_str!("../../../../tests/fixtures/notebook-tidy/the-patient-map.json"),
    ),
];
const BYTES_IN_A_TOKEN: usize = 4;
const PADDING: usize = 60;
const DAY: i64 = 24 * 60 * 60 * 1_000;

#[derive(Deserialize)]
pub(crate) struct Book {
    about: String,
    chapters: Vec<Vec<String>>,
    pub(crate) sessions: Vec<Session>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Session {
    pub(crate) length: String,
    up_to: usize,
    scraps: Vec<Left>,
    answer: Value,
    expects: Expects,
}

#[derive(Deserialize)]
struct Left {
    chapter: usize,
    quote: Option<String>,
    note: Option<String>,
    asked: Option<String>,
}

#[derive(Deserialize)]
struct Expects {
    covers: Vec<String>,
    never: Vec<String>,
    links: Vec<(String, String)>,
}

struct Measured {
    name: String,
    about: String,
    scraps: usize,
    pages: usize,
    asked: usize,
    schema: usize,
    answered: usize,
    notes: usize,
    faults: Vec<String>,
}

const fn tokens(bytes: usize) -> usize {
    bytes.div_ceil(BYTES_IN_A_TOKEN)
}

fn size(asking: &Asking) -> usize {
    asking.instructions.len() + asking.prompt.len()
}

fn padding(chapter: &[String], number: usize) -> String {
    let words: Vec<&str> = chapter.iter().flat_map(|text| text.split_whitespace()).collect();
    let picked = (0..100).map(|at| words[(at * 37 + number * 101) % words.len()].to_lowercase());
    format!("{}.", picked.collect::<Vec<_>>().join(" "))
}

pub(crate) fn shelve(bench: &Bench, id: &str, book: &Book, whole_length: bool) {
    for (at, chapter) in book.chapters.iter().enumerate() {
        let more = if whole_length { PADDING } else { 0 };
        let padded = (0..more).map(|number| padding(chapter, number));
        for text in chapter.iter().cloned().chain(padded) {
            bench.tell("text", id, &json!({"section": at + 1, "text": text}));
        }
    }
}

pub(crate) fn leave(bench: &Bench, id: &str, session: &Session) {
    for (at, left) in session.scraps.iter().enumerate() {
        let (key, when) = (format!("{}-{at}", session.length), bench.now());
        if let Some(asked) = &left.asked {
            let asked = json!({"id": key, "text": asked, "section": left.chapter, "at": when});
            bench.tell("asked", id, &asked);
            continue;
        }
        let note = json!({"id": key, "bookId": id, "href": format!("s{}", left.chapter), "start": 0, "end": 10,
            "quote": left.quote, "body": left.note.as_deref().unwrap_or(""), "chapter": left.chapter,
            "createdAt": when / 1_000, "updatedAt": when / 1_000});
        bench.tell("note", id, &note);
    }
    bench.reach(id, i32::try_from(session.up_to).unwrap(), 1_000_000);
}

fn numbered(packet: &Packet, text: &mut Value) {
    let Some(name) = text.as_str().and_then(|text| text.strip_prefix('@')) else {
        return;
    };
    let page = packet.pages.iter().position(|page| page.title == name);
    let question = packet.questions.iter().position(|open| open.block.text == name);
    let found = question
        .map(|at| format!("q{}", at + 1))
        .or_else(|| page.map(|at| format!("p{}", at + 1)));
    *text = found
        .unwrap_or_else(|| panic!("no page or question called {name}"))
        .into();
}

fn stand_in(packet: &Packet, asking: &Asking, written: &Value) -> Value {
    let mut answer = written.clone();
    let wanted = asking.schema["properties"].as_object().unwrap();
    answer
        .as_object_mut()
        .unwrap()
        .retain(|field, _| wanted.contains_key(field));
    for note in answer["notes"].as_array_mut().unwrap() {
        numbered(packet, &mut note["page"]);
        note["links"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .for_each(|link| numbered(packet, link));
    }
    for given in answer
        .get_mut("answers")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        numbered(packet, &mut given["question"]);
    }
    if let Some(ask) = answer.get_mut("ask") {
        numbered(packet, &mut ask["page"]);
    }
    answer
}

pub(crate) fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn written_out(name: &str, asking: &Asking) {
    if let Some(folder) = folder("WORDPERCH_TIDY_REQUESTS") {
        let request = json!({"instructions": asking.instructions, "prompt": asking.prompt,
            "schema": asking.schema, "budget": asking.budget});
        let text = serde_json::to_string_pretty(&request).unwrap();
        std::fs::write(folder.join(format!("{name}.json")), text).unwrap();
    }
}

fn given(name: &str) -> Option<Value> {
    let path = folder("WORDPERCH_TIDY_ANSWERS")?.join(format!("{name}.json"));
    let text = std::fs::read_to_string(path).ok()?;
    Some(serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn pages(bench: &Bench) -> Vec<NotePage> {
    let listed = Notebook::pages::<Shelf>(&bench.db, "ann", &Search::default()).unwrap();
    listed.pages.iter().map(|card| bench.page(&card.id)).collect()
}

fn faults(answer: &Value, expects: &Expects, pages: &[NotePage]) -> Vec<String> {
    let said = answer.to_string().to_lowercase();
    let holds = |words: &String| said.contains(&words.to_lowercase());
    let linked = |from: &str, to: &str| {
        let page = pages.iter().find(|page| page.page.title == from);
        page.is_some_and(|page| page.links.iter().any(|link| link.title == to))
    };
    let missing = expects.covers.iter().filter(|words| !holds(words));
    let invented = expects.never.iter().filter(|words| holds(words));
    let unlinked = expects
        .links
        .iter()
        .filter(|(from, to)| !linked(from, to) && !linked(to, from));
    missing
        .map(|words| format!("nothing about {words}"))
        .chain(invented.map(|words| format!("says {words}")))
        .chain(unlinked.map(|(from, to)| format!("no link between {from} and {to}")))
        .collect()
}

fn filed(bench: &Bench, packet: &Packet, answer: &Value) -> Result<Vec<&'static str>, &'static str> {
    let Some(tidying) = Notebook::judged(packet, answer)? else {
        return Ok(Vec::new());
    };
    match Notebook::tidy::<Shelf>(&bench.db, "ann", packet, &tidying, bench.now()).unwrap() {
        Tidied::Applied(_) => Ok(tidying.dropped),
        Tidied::Shown => Err("only shown"),
        Tidied::Refused(code) => Err(code),
    }
}

fn measured(id: &str, book: &Book, whole_length: bool) -> Vec<Measured> {
    let bench = Bench::new();
    shelve(&bench, id, book, whole_length);
    let tidied = |session: &Session| {
        bench.wait(DAY);
        leave(&bench, id, session);
        let packet = Notebook::packet::<Shelf>(&bench.db, "ann", id, bench.now())
            .unwrap()
            .unwrap();
        let asking = Notebook::asking(&packet);
        let name = format!("{id}-{}", session.length);
        if !whole_length {
            written_out(&name, &asking);
        }
        let live = given(&name).filter(|_| !whole_length);
        let answer = live.unwrap_or_else(|| stand_in(&packet, &asking, &session.answer));
        let judged = match filed(&bench, &packet, &answer) {
            Ok(dropped) => dropped.into_iter().map(|code| format!("left out: {code}")).collect(),
            Err(code) => vec![format!("refused: {code}")],
        };
        Measured {
            name,
            about: book.about.clone(),
            scraps: packet.scraps.len(),
            pages: packet.pages.len(),
            asked: size(&asking),
            schema: asking.schema.to_string().len(),
            answered: answer.to_string().len(),
            notes: answer["notes"].as_array().map_or(0, Vec::len),
            faults: judged
                .into_iter()
                .chain(faults(&answer, &session.expects, &pages(&bench)))
                .collect(),
        }
    };
    book.sessions.iter().map(tidied).collect()
}

fn table(rows: &[Measured]) -> String {
    let mut text = String::from(
        "| Session | Kind | Scraps | Pages before | Request bytes | Request tokens | Form tokens | Answer tokens | Notes | Judged |\n\
         | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |\n",
    );
    for row in rows {
        let judged = if row.faults.is_empty() {
            "good".to_owned()
        } else {
            row.faults.join("; ")
        };
        let _ = writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {judged} |",
            row.name,
            row.about,
            row.scraps,
            row.pages,
            row.asked,
            tokens(row.asked),
            tokens(row.schema),
            tokens(row.answered),
            row.notes,
        );
    }
    text
}

#[test]
fn measuring_every_made_up_book() {
    for whole_length in [false, true] {
        let rows: Vec<Measured> = BOOKS
            .iter()
            .flat_map(|(id, text)| measured(id, &serde_json::from_str(text).unwrap(), whole_length))
            .collect();
        println!(
            "{}",
            if whole_length {
                "With the chapters filled out to the length of a whole book"
            } else {
                "As written"
            }
        );
        println!("{}", table(&rows));
        assert_eq!(rows.len(), 8);
        if folder("WORDPERCH_TIDY_ANSWERS").is_none() {
            assert!(rows.iter().all(|row| row.faults.is_empty()), "{}", table(&rows));
            assert!(rows.iter().all(|row| tokens(row.asked) < 8_000), "{}", table(&rows));
        }
    }
}

#[test]
fn measuring_marks_down_what_is_missing_invented_or_unlinked() {
    let (id, text) = BOOKS[0];
    let book: Book = serde_json::from_str(text).unwrap();
    let bench = Bench::new();
    shelve(&bench, id, &book, false);
    leave(&bench, id, &book.sessions[0]);
    let packet = Notebook::packet::<Shelf>(&bench.db, "ann", id, bench.now())
        .unwrap()
        .unwrap();
    let mut answer = book.sessions[0].answer.clone();
    answer["notes"] = json!([{"page": "", "title": "The caretaker", "kind": "person", "text": "He has a cough.",
        "replaces": "", "scraps": ["s1"], "quote": "", "links": []}]);
    answer["story"]["text"] = "".into();
    answer["ask"] = json!({"text": "", "page": ""});
    filed(&bench, &packet, &answer).unwrap();
    assert_eq!(
        faults(&answer, &book.sessions[0].expects, &pages(&bench)),
        [
            "nothing about Finch",
            "nothing about bell",
            "says cough",
            "no link between The six o'clock bell and Mr Finch"
        ]
    );
}

#[test]
fn measuring_the_largest_request_there_can_be() {
    let bench = Bench::new();
    let text = "The keeper of the long wall wrote it down again and nobody came to read it. ".repeat(12);
    for section in 1..=30 {
        bench.tell("text", "tide", &json!({"section": section, "text": text}));
    }
    for at in 0..70 {
        let blocks: Vec<Value> = (0..8).map(|block| words(&format!("b{at}-{block}"), &text)).collect();
        let mut page = placed(&format!("{at}"), Some("tide"), &blocks, &[]);
        page.title = format!("{at} {}", "keeper of the wall ".repeat(6).trim());
        bench.done(
            wordperch_contract::types::NotePageChangeOrigin::Reader,
            vec![wordperch_notebook_api::Step::Make(page)],
        );
    }
    for at in 0..50 {
        let when = bench.now() / 1_000;
        let note = json!({"id": format!("n{at}"), "bookId": "tide", "href": "s3", "start": 0, "end": 10,
            "quote": text, "body": text, "chapter": 3, "createdAt": when, "updatedAt": when});
        bench.tell("note", "tide", &note);
    }
    bench.reach("tide", 30, 1_000_000);
    let packet = Notebook::packet::<Shelf>(&bench.db, "ann", "tide", bench.now())
        .unwrap()
        .unwrap();
    assert_eq!((packet.scraps.len(), packet.pages.len()), (40, 60));
    let largest = size(&Notebook::asking(&packet));
    println!("The largest request: {largest} bytes, about {} tokens", tokens(largest));
    assert!(tokens(largest) < 25_000, "{largest}");
}
