use std::collections::BTreeMap;

use wordperch_sources_api::books::{Book, Books, Choice, Heard, Known, Lookup, Said};
use wordperch_sources_api::records::{BookIdentifier, BookRecord, Contributor, Level};

use super::*;

const BOOK: Book<'static> = Book {
    connection: "native-folders",
    id: "one",
};

struct Shelf {
    db: Connection,
    sources: Vec<Introduction>,
    records: BTreeMap<&'static str, Vec<BookRecord>>,
    said: Said,
    asked: Vec<String>,
    now: i64,
    down: bool,
}

fn about_books(id: &str, reads: &[&str], finds: bool) -> Introduction {
    let mut source = source(id, reads, finds);
    source.books = source.people.take();
    source
}

fn numbered(kind: &str, value: &str, level: Level) -> BookIdentifier {
    BookIdentifier {
        kind: kind.to_owned(),
        value: value.to_owned(),
        level,
    }
}

fn record(id: &str, title: &str, author: &str, numbers: &[(&str, &str)]) -> BookRecord {
    let numbers = numbers
        .iter()
        .map(|(kind, value)| numbered(kind, value, Level::Edition));
    BookRecord {
        id: id.to_owned(),
        title: Some(title.to_owned()),
        authors: vec![Contributor {
            name: author.to_owned(),
            ..Contributor::default()
        }],
        identifiers: numbers.collect(),
        ..BookRecord::default()
    }
}

fn lantern(id: &str, numbers: &[(&str, &str)]) -> BookRecord {
    record(id, "The Lantern Road", "Mara Ellison", numbers)
}

fn said(isbn: Option<&str>) -> Said {
    Said {
        title: "The Lantern Road".to_owned(),
        authors: vec!["Ellison, Mara".to_owned()],
        identifiers: isbn.map(|isbn| identifier("isbn", isbn)).into_iter().collect(),
        ..Said::default()
    }
}

impl Shelf {
    fn new(sources: Vec<Introduction>, records: &[(&'static str, Vec<BookRecord>)], said: Said) -> Self {
        let db = library();
        let mut shelf = Self {
            db,
            sources,
            records: records.iter().cloned().collect(),
            said,
            asked: Vec::new(),
            now: NOW,
            down: false,
        };
        shelf.installed();
        shelf
    }

    fn installed(&mut self) {
        let installed: Vec<Installed> = self
            .sources
            .iter()
            .map(|source| Installed {
                id: source.id.clone(),
                name: source.name.clone(),
                on: true,
                asks: Vec::new(),
            })
            .collect();
        for one in &installed {
            Sources::agree(&self.db, &one.id, &[]).unwrap();
        }
        Sources::installed(&self.db, &installed).unwrap();
    }

    fn answer(&self, source: &str, question: &Question) -> Answer<Vec<BookRecord>> {
        if self.down {
            return Answer::Failed("It is down.".to_owned());
        }
        let known = self.records.get(source).cloned().unwrap_or_default();
        let has = |record: &BookRecord, asked: &Identifier| {
            let mut numbers = record.identifiers.iter();
            numbers.any(|one| one.kind == asked.kind && one.value == asked.value)
        };
        let found: Vec<BookRecord> = match question {
            Question::ReadBook(asked) => known.into_iter().filter(|record| has(record, asked)).collect(),
            Question::FindBooks(_) | Question::ReadPerson(_) | Question::FindPeople(_) => known,
        };
        if found.is_empty() {
            Answer::Nothing
        } else {
            Answer::Found(found)
        }
    }

    fn looks(&mut self) -> Lookup {
        let sources: Vec<&Introduction> = self.sources.iter().collect();
        for _ in 0..20 {
            let Some(ask) = Sources::ask_next(&self.db, BOOK, &self.said, &sources, self.now).unwrap() else {
                break;
            };
            self.asked.push(match &ask.question {
                Question::ReadBook(number) => format!("{} reads {} {}", ask.source, number.kind, number.value),
                Question::FindBooks(query) => format!("{} finds {}", ask.source, query.title),
                other @ (Question::ReadPerson(_) | Question::FindPeople(_)) => panic!("{other:?}"),
            });
            let source = self.sources.iter().find(|source| source.id == ask.source).unwrap();
            let answer = self.answer(&ask.source, &ask.question);
            let heard = Heard {
                ask: &ask,
                source,
                answer,
            };
            Sources::heard(&self.db, BOOK, &self.said, heard, self.now).unwrap();
        }
        Sources::settle(&self.db, BOOK, &sources, true, self.now).unwrap();
        self.lookup()
    }

    fn lookup(&self) -> Lookup {
        Sources::lookup(&self.db, BOOK).unwrap().unwrap()
    }

    fn found(&self) -> Vec<(String, String)> {
        let found = Sources::found(&self.db, BOOK).unwrap().into_iter();
        found.map(|one| (one.source, one.record.id)).collect()
    }

    fn asked(&mut self) -> Vec<String> {
        std::mem::take(&mut self.asked)
    }

    fn choose(&self, offer: &str, chosen: Option<&str>) -> Choice {
        Sources::choose(&self.db, BOOK, offer, chosen, self.now).unwrap()
    }
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
}

#[test]
fn a_number_settles_which_book_it_is_and_every_other_source_is_asked_by_what_that_gave() {
    let sources = vec![
        about_books("a", &["isbn"], true),
        about_books("b", &["isbn"], true),
        about_books("c", &["shelf"], false),
    ];
    let records = [
        ("a", vec![lantern("a1", &[("isbn", ISBN), ("shelf", "77-b")])]),
        ("b", Vec::new()),
        ("c", vec![lantern("c1", &[("shelf", "77-b")])]),
    ];
    let mut shelf = Shelf::new(sources, &records, said(Some(ISBN)));
    let lookup = shelf.looks();
    assert_eq!(
        (lookup.known, lookup.filling, lookup.asked),
        (Known::Certain, false, false)
    );
    assert_eq!(shelf.found(), pairs(&[("a", "a1"), ("c", "c1")]));
    assert_eq!(
        shelf.asked(),
        [
            format!("a reads isbn {ISBN}"),
            format!("b reads isbn {ISBN}"),
            "c reads shelf 77-b".to_owned(),
            "b finds The Lantern Road".to_owned(),
        ]
    );
    shelf.looks();
    assert_eq!(shelf.asked(), Vec::<String>::new());
}

#[test]
fn a_title_is_searched_for_only_when_no_number_helps_and_the_record_is_then_read() {
    let sources = vec![about_books("a", &["shelf", "isbn"], true)];
    let records = [("a", vec![lantern("a1", &[("shelf", "7")])])];
    let mut shelf = Shelf::new(sources, &records, said(Some(ISBN)));
    assert_eq!(shelf.looks().known, Known::Certain);
    assert_eq!(
        shelf.asked(),
        [
            format!("a reads isbn {ISBN}"),
            "a finds The Lantern Road".to_owned(),
            "a reads shelf 7".to_owned(),
        ]
    );
    assert_eq!(shelf.found(), pairs(&[("a", "a1")]));
}

#[test]
fn a_wrong_number_in_the_file_is_never_believed_without_asking() {
    let sources = vec![about_books("a", &["isbn"], true)];
    let other = record("a9", "Cooking for Two", "Otto Brandt", &[("isbn", ISBN)]);
    let mut shelf = Shelf::new(sources.clone(), &[("a", vec![other.clone()])], said(Some(ISBN)));
    let lookup = shelf.looks();
    assert_eq!(lookup.known, Known::Asking);
    assert_eq!(shelf.found(), pairs(&[]));
    let offered = lookup.question.unwrap().books;
    assert_eq!(offered.len(), 1);
    assert_eq!(
        (offered[0].record.id.as_str(), offered[0].name.as_str()),
        ("a9", "The a")
    );

    let right = lantern("a1", &[]);
    let mut shelf = Shelf::new(sources, &[("a", vec![other, right])], said(Some(ISBN)));
    assert_eq!(shelf.looks().known, Known::Certain);
    assert_eq!(shelf.found(), pairs(&[("a", "a1")]));
}

fn unsure() -> Shelf {
    let sources = vec![about_books("a", &["shelf"], true), about_books("b", &["shelf"], true)];
    let records = [
        (
            "a",
            vec![lantern("a1", &[("shelf", "1")]), lantern("a2", &[("shelf", "2")])],
        ),
        (
            "b",
            vec![lantern("b1", &[("shelf", "2")]), lantern("b3", &[("shelf", "3")])],
        ),
    ];
    Shelf::new(sources, &records, said(None))
}

#[test]
fn one_question_offers_what_the_sources_found_and_an_answer_is_final() {
    let mut shelf = unsure();
    let question = shelf.looks().question.unwrap();
    let ids: Vec<&str> = question.books.iter().map(|one| one.record.id.as_str()).collect();
    assert_eq!(ids, ["a1", "a2", "b3"]);
    assert_eq!(shelf.looks().question.unwrap().id, question.id);

    assert_eq!(shelf.choose("another", None), Choice::NoSuchOffer);
    assert_eq!(shelf.choose(&question.id, Some("r9")), Choice::NotOffered);
    assert_eq!(shelf.choose(&question.id, Some(&question.books[1].id)), Choice::Done);
    assert_eq!(shelf.found(), pairs(&[("a", "a2")]));
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.question), (Known::Certain, None));
    assert_eq!(shelf.found(), pairs(&[("a", "a2"), ("b", "b1")]));
}

#[test]
fn none_of_them_is_not_asked_again_but_a_search_by_hand_can_still_settle_it() {
    let mut shelf = unsure();
    let question = shelf.looks().question.unwrap();
    assert_eq!(shelf.choose(&question.id, None), Choice::Done);
    assert_eq!(shelf.lookup().known, Known::Unknown);
    Sources::again(&shelf.db, BOOK, true).unwrap();
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.question), (Known::Unknown, None));

    let hand = vec![(
        "b".to_owned(),
        vec![record("b7", "A Lamp at Sea", "Mara Ellison", &[("shelf", "7")])],
    )];
    let offer = Sources::offer(&shelf.db, BOOK, hand).unwrap();
    assert_eq!(shelf.lookup().question, None);
    assert_eq!(shelf.choose(&offer.id, Some(&offer.books[0].id)), Choice::Done);
    assert_eq!(shelf.looks().known, Known::Certain);
    assert_eq!(shelf.found(), pairs(&[("b", "b7")]));
    assert_eq!(shelf.choose(&offer.id, None), Choice::NoSuchOffer);
}

#[test]
fn a_source_that_is_down_holds_nothing_up_and_is_asked_again_later() {
    let sources = vec![about_books("a", &["isbn"], true)];
    let mut shelf = Shelf::new(
        sources,
        &[("a", vec![lantern("a1", &[("isbn", ISBN)])])],
        said(Some(ISBN)),
    );
    shelf.down = true;
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.nobody_answered), (Known::Unknown, true));
    assert_eq!(lookup.silent.len(), 1);
    let book = [BOOK.id.to_owned()];
    let waits = |shelf: &Shelf, now: i64| {
        let sources: Vec<&Introduction> = shelf.sources.iter().collect();
        Sources::waiting(&shelf.db, BOOK.connection, &book, &sources, now).unwrap() == book
    };
    assert!(!waits(&shelf, NOW));
    shelf.down = false;
    shelf.now = NOW + DAY;
    assert!(waits(&shelf, shelf.now));
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.nobody_answered), (Known::Certain, false));
    assert_eq!(lookup.silent.len(), 0);
    shelf.down = true;
    shelf.now += 200 * DAY;
    assert_eq!(shelf.looks().known, Known::Certain);
    assert_eq!(shelf.found(), pairs(&[("a", "a1")]));
}

#[test]
fn a_new_source_is_asked_a_removed_one_is_forgotten_and_what_a_person_left_stays_left() {
    let sources = vec![about_books("a", &["isbn"], false)];
    let records = [
        ("a", vec![lantern("a1", &[("isbn", ISBN)])]),
        ("b", vec![lantern("b1", &[("isbn", ISBN)])]),
    ];
    let mut shelf = Shelf::new(sources, &records, said(Some(ISBN)));
    shelf.looks();
    shelf.sources.push(about_books("b", &["isbn"], false));
    shelf.installed();
    shelf.looks();
    assert_eq!(shelf.found(), pairs(&[("a", "a1"), ("b", "b1")]));
    Sources::set_order(&shelf.db, Subject::Books, &["b".to_owned(), "a".to_owned()]).unwrap();
    assert_eq!(shelf.found(), pairs(&[("b", "b1"), ("a", "a1")]));
    shelf.sources.remove(0);
    shelf.installed();
    assert_eq!(shelf.found(), pairs(&[("b", "b1")]));

    Sources::leave(&shelf.db, BOOK).unwrap();
    assert_eq!((shelf.looks().known, shelf.found()), (Known::Left, pairs(&[])));
    let sources: Vec<&Introduction> = shelf.sources.iter().collect();
    let book = [BOOK.id.to_owned()];
    let waiting = Sources::waiting(&shelf.db, BOOK.connection, &book, &sources, NOW).unwrap();
    assert_eq!(waiting, Vec::<String>::new());
    Sources::again(&shelf.db, BOOK, true).unwrap();
    assert_eq!(shelf.looks().known, Known::Certain);
    Sources::keep_only(&shelf.db, BOOK.connection, &[]).unwrap();
    assert_eq!(Sources::lookup(&shelf.db, BOOK).unwrap(), None);
    assert_eq!(shelf.found(), pairs(&[]));
}

#[test]
fn a_resting_source_never_asked_about_a_book_counts_as_silent_until_it_wakes() {
    let sources = vec![about_books("a", &["isbn"], true), about_books("b", &["isbn"], true)];
    let mut shelf = Shelf::new(
        sources,
        &[("a", vec![lantern("a1", &[("isbn", ISBN)])]), ("b", Vec::new())],
        said(Some(ISBN)),
    );
    for source in ["a", "b"] {
        crate::order::rest(&shelf.db, source, NOW + 60).unwrap();
    }
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.nobody_answered), (Known::Unknown, true));
    assert_eq!((lookup.silent.len(), shelf.asked().len()), (2, 0));
    shelf.now = NOW + 60;
    let book = [BOOK.id.to_owned()];
    let sources: Vec<&Introduction> = shelf.sources.iter().collect();
    let waits = Sources::waiting(&shelf.db, BOOK.connection, &book, &sources, shelf.now).unwrap();
    assert_eq!(waits, book);
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.silent.len()), (Known::Certain, 0));

    let mut shelf = Shelf::new(
        vec![about_books("a", &["isbn"], true), about_books("b", &["isbn"], true)],
        &[],
        said(Some(ISBN)),
    );
    crate::order::rest(&shelf.db, "a", NOW + 60).unwrap();
    let lookup = shelf.looks();
    assert_eq!((lookup.known, lookup.nobody_answered), (Known::Unknown, false));
    assert_eq!(lookup.silent.len(), 1, "one source did answer");
}
