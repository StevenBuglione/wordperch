use rusqlite::Connection;
use wordperch_sources_api::records::{
    Credit, CreditedText, Fact, FactValue, Identifier, KnownWork, PersonLookup, PersonRecord, PictureLink, Question,
};
use wordperch_sources_api::source::{About, Answer, Introduction};
use wordperch_sources_api::{Ask, Fetched, Installed, Sources as _, Subject, Writer};
use wordperch_store::migrations;

use crate::Sources;

mod books;
mod languages;

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;
const ISBN: &str = "9780306406157";

fn library() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch("INSERT INTO library_connection(id, generation, base_url) VALUES('a',1,'https://a.test')")
        .unwrap();
    db
}

fn source(id: &str, reads: &[&str], finds: bool) -> Introduction {
    Introduction {
        id: id.to_owned(),
        name: format!("The {id}"),
        version: "1.0.0".to_owned(),
        people: Some(About {
            reads: reads.iter().map(|kind| (*kind).to_owned()).collect(),
            finds,
            supplies: Vec::new(),
            languages: Vec::new(),
        }),
        ..Introduction::default()
    }
}

struct House {
    db: Connection,
    sources: Vec<Introduction>,
    writer: Writer,
    works: Vec<KnownWork>,
}

fn identifier(kind: &str, value: &str) -> Identifier {
    Identifier {
        kind: kind.to_owned(),
        value: value.to_owned(),
    }
}

fn read(kind: &str, value: &str, languages: &[&str], otherwise: Option<&str>) -> Question {
    Question::ReadPerson(PersonLookup {
        identifier: identifier(kind, value),
        languages: languages.iter().map(|one| (*one).to_owned()).collect(),
        otherwise: otherwise.map(str::to_owned),
    })
}

fn work() -> KnownWork {
    KnownWork {
        title: "The Quiet Harbour".to_owned(),
        identifiers: vec![identifier("isbn", ISBN)],
    }
}

fn credit(licence: &str) -> Credit {
    Credit {
        licence: Some(licence.to_owned()),
        creator: Some("Somebody".to_owned()),
        ..Credit::default()
    }
}

fn person(id: &str, name: &str, identifiers: &[(&str, &str)]) -> PersonRecord {
    PersonRecord {
        id: id.to_owned(),
        names: vec![name.to_owned()],
        identifiers: identifiers
            .iter()
            .map(|(kind, value)| identifier(kind, value))
            .collect(),
        works: vec![work()],
        ..PersonRecord::default()
    }
}

fn told(id: &str, licence: &str) -> PersonRecord {
    PersonRecord {
        biographies: vec![CreditedText {
            text: format!("Ann Reed, says {id}."),
            language: None,
            credit: credit(licence),
        }],
        portrait: Some(PictureLink {
            address: format!("https://{id}.test/ann.jpg"),
            width: None,
            height: None,
            credit: credit(licence),
        }),
        ..person(id, "Ann Reed", &[("q", "Q1")])
    }
}

impl House {
    fn new() -> Self {
        let house = Self {
            db: library(),
            sources: vec![source("encyclopedia", &["q"], false), source("catalogue", &["c"], true)],
            writer: Writer {
                connection: "a".to_owned(),
                id: "7".to_owned(),
                name: "Ann Reed".to_owned(),
                pictured: false,
            },
            works: vec![work()],
        };
        house.install(&[("encyclopedia", true), ("catalogue", true)]);
        let order = ["encyclopedia".to_owned(), "catalogue".to_owned()];
        Sources::set_order(&house.db, Subject::People, &order).unwrap();
        house
    }

    fn install(&self, ids: &[(&str, bool)]) -> bool {
        for (id, _) in ids {
            Sources::agree(&self.db, id, &[]).unwrap();
        }
        let installed: Vec<Installed> = ids
            .iter()
            .map(|(id, on)| Installed {
                id: (*id).to_owned(),
                name: format!("The {id}"),
                on: *on,
                asks: Vec::new(),
            })
            .collect();
        Sources::installed(&self.db, &installed).unwrap()
    }

    fn sources(&self) -> Vec<&Introduction> {
        self.sources.iter().collect()
    }

    fn next(&self, now: i64) -> Option<Ask> {
        Sources::next(&self.db, &self.writer, &self.works, &self.sources(), now).unwrap()
    }

    fn due(&self, now: i64) -> bool {
        let writers = std::slice::from_ref(&self.writer);
        !Sources::due(&self.db, writers, &self.sources(), now)
            .unwrap()
            .is_empty()
    }

    fn answer(&self, ask: &Ask, answer: Answer<Vec<PersonRecord>>, now: i64) {
        Sources::answered(&self.db, &self.writer, &self.works, ask, answer, now).unwrap();
    }

    fn asked(&self, now: i64, answer: Answer<Vec<PersonRecord>>) -> (String, Question) {
        let ask = self.next(now).expect("a question");
        self.answer(&ask, answer, now);
        (ask.source, ask.question)
    }

    fn biographies(&self) -> Vec<String> {
        let findings = Sources::findings(&self.db, self.writer.who()).unwrap();
        findings
            .into_iter()
            .flat_map(|one| one.record.biographies)
            .map(|one| one.text)
            .collect()
    }

    fn catalogued(&self) {
        let found = person("C1", "Reed, Ann", &[("c", "C1")]);
        let (source, question) = self.asked(NOW, Answer::Found(vec![found]));
        assert_eq!(source, "catalogue");
        assert!(matches!(question, Question::FindPeople(_)));
        let record = person("C1", "Ann Reed", &[("c", "C1"), ("q", "Q1")]);
        let (source, question) = self.asked(NOW, Answer::Found(vec![record]));
        assert_eq!((source.as_str(), question), ("catalogue", read("c", "C1", &[], None)));
    }

    fn known_to_both(&self) {
        self.catalogued();
        let (source, question) = self.asked(NOW, Answer::Found(vec![told("encyclopedia", "CC BY-SA 4.0")]));
        assert_eq!(
            (source.as_str(), question),
            ("encyclopedia", read("q", "Q1", &[], None))
        );
    }
}

#[test]
fn one_sources_identifiers_lead_to_the_next_and_then_nobody_is_asked_again() {
    let house = House::new();
    assert!(house.due(NOW));
    house.known_to_both();
    assert_eq!(house.next(NOW), None);
    house.db.execute("UPDATE person_record SET portrait=NULL", []).unwrap();
    assert!(!house.due(NOW));
    assert_eq!(house.biographies(), ["Ann Reed, says encyclopedia."]);
    assert!(house.due(NOW + 180 * DAY));
    let again = house.next(NOW + 180 * DAY).unwrap();
    assert!(
        matches!(again.question, Question::ReadPerson(_)),
        "a known record is read, not searched for"
    );
}

#[test]
fn a_question_that_cant_be_asked_yet_waits_until_there_is_a_way() {
    let house = House::new();
    house.asked(NOW, Answer::Nothing);
    assert_eq!(house.next(NOW), None);
    assert!(!house.due(NOW + 89 * DAY));
    assert!(house.due(NOW + 90 * DAY));
}

#[test]
fn a_record_of_somebody_else_is_never_taken() {
    let house = House::new();
    house.catalogued();
    let mut stranger = told("encyclopedia", "CC0");
    stranger.names = vec!["Someone Else".to_owned()];
    house.asked(NOW, Answer::Found(vec![stranger]));
    assert_eq!(house.biographies(), Vec::<String>::new());

    for wrong in [
        person("e", "Ann Reed", &[("q", "Q2")]),
        person("e", "Ann Reed", &[("q", "Q1"), ("c", "C9")]),
    ] {
        let house = House::new();
        house.catalogued();
        house.asked(NOW, Answer::Found(vec![wrong]));
        assert_eq!(Sources::findings(&house.db, house.writer.who()).unwrap().len(), 1);
    }
}

#[test]
fn two_people_who_could_be_meant_leave_nothing_to_show() {
    let house = House::new();
    let both = vec![
        person("C1", "Ann Reed", &[("c", "C1")]),
        person("C2", "Ann Reed", &[("c", "C2")]),
    ];
    house.asked(NOW, Answer::Found(both));
    assert_eq!(house.next(NOW), None);
    assert_eq!(
        Sources::findings(&house.db, house.writer.who()).unwrap(),
        Vec::<wordperch_sources_api::Finding>::new()
    );
}

#[test]
fn a_pen_name_is_followed_only_when_the_record_lists_it() {
    for (names, found) in [(["Real Name", "Ann Reed"], 1), (["Real Name", "Another Name"], 0)] {
        let house = House::new();
        let credited = person("C1", "Real Name", &[("c", "C1")]);
        house.asked(NOW, Answer::Found(vec![credited.clone()]));
        let mut record = credited;
        record.names = names.map(str::to_owned).to_vec();
        house.asked(NOW, Answer::Found(vec![record]));
        assert_eq!(Sources::findings(&house.db, house.writer.who()).unwrap().len(), found);
    }
}

#[test]
fn a_source_that_only_searches_is_taken_at_its_word_when_the_name_fits() {
    for (name, found) in [("Ann Reed", 1), ("Real Name", 0)] {
        let mut house = House::new();
        house.sources = vec![source("catalogue", &[], true)];
        house.asked(NOW, Answer::Found(vec![person("C1", name, &[("c", "C1")])]));
        assert_eq!(house.next(NOW), None);
        assert_eq!(Sources::findings(&house.db, house.writer.who()).unwrap().len(), found);
    }
}

#[test]
fn a_failure_keeps_what_was_known_and_is_asked_again_later_each_time() {
    let house = House::new();
    house.known_to_both();
    let later = NOW + 180 * DAY;
    let ask = house.next(later).unwrap();
    assert_eq!(ask.source, "encyclopedia");
    house.answer(&ask, Answer::Failed("down".to_owned()), later);
    assert_eq!(house.biographies(), ["Ann Reed, says encyclopedia."]);
    let again = |house: &House| -> i64 {
        house
            .db
            .query_row(
                "SELECT again_at FROM person_record WHERE source='encyclopedia'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(again(&house), later + DAY);
    house.answer(&ask, Answer::Failed("down".to_owned()), later);
    assert_eq!(again(&house), later + 2 * DAY);
}

#[test]
fn a_busy_or_failing_source_rests_as_a_whole() {
    let house = House::new();
    let ask = house.next(NOW).unwrap();
    house.answer(&ask, Answer::Busy { wait_seconds: 300 }, NOW);
    assert_eq!(house.next(NOW + 299), None);
    assert_eq!(
        house.next(NOW + 300).map(|ask| ask.source),
        Some("catalogue".to_owned())
    );

    for _ in 0..3 {
        house.answer(&ask, Answer::Failed("down".to_owned()), NOW + 300);
    }
    let resting: i64 = house
        .db
        .query_row(
            "SELECT rest_until FROM source_state WHERE source='catalogue'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(resting, NOW + 300 + 3600);
}

#[test]
fn a_limit_per_day_holds_until_the_next_day() {
    let mut house = House::new();
    house.sources = vec![Introduction {
        per_day: Some(5),
        ..source("catalogue", &["c"], true)
    }];
    Sources::spent(&house.db, "catalogue", 3, NOW).unwrap();
    assert_eq!(house.next(NOW).unwrap().allowance, 2);
    Sources::spent(&house.db, "catalogue", 2, NOW).unwrap();
    assert_eq!(house.next(NOW), None);
    assert!(!house.due(NOW));
    assert_eq!(house.next(NOW + DAY).unwrap().allowance, 5);
}

#[test]
fn text_and_pictures_without_a_free_licence_are_not_shown() {
    let house = House::new();
    house.catalogued();
    house.asked(NOW, Answer::Found(vec![told("encyclopedia", "CC BY-NC 4.0")]));
    assert_eq!(house.biographies(), Vec::<String>::new());
    assert_eq!(
        Sources::portrait(&house.db, house.writer.who(), &house.sources(), NOW).unwrap(),
        None
    );
}

#[test]
fn a_source_that_is_turned_off_or_removed_says_nothing_and_coming_back_costs_no_questions() {
    let house = House::new();
    house.known_to_both();
    assert!(house.install(&[("encyclopedia", false), ("catalogue", true)]));
    assert_eq!(house.biographies(), Vec::<String>::new());
    assert!(house.install(&[("encyclopedia", true), ("catalogue", true)]));
    assert_eq!(house.biographies().len(), 1);
    assert_eq!(house.next(NOW), None);
    assert!(house.install(&[("catalogue", true)]));
    assert!(house.install(&[("encyclopedia", true), ("catalogue", true)]));
    assert_eq!(house.biographies(), Vec::<String>::new());
    assert_eq!(house.next(NOW).map(|ask| ask.source), Some("encyclopedia".to_owned()));
}

#[test]
fn the_order_decides_whose_portrait_is_fetched_and_the_next_one_follows_a_bad_one() {
    let house = House::new();
    house.catalogued();
    house.asked(NOW, Answer::Found(vec![told("encyclopedia", "CC0")]));
    house
        .db
        .execute(
            "UPDATE person_record SET record=json_set(record,'$.portrait',
                json('{\"address\":\"https://catalogue.test/1.jpg\",\"credit\":{\"licence\":\"CC0\"}}')), portrait='waiting'
             WHERE source='catalogue'",
            [],
        )
        .unwrap();
    let who = house.writer.who();
    let wanted = |now| {
        let portrait = Sources::portrait(&house.db, who, &house.sources(), now).unwrap();
        portrait.map(|portrait| portrait.source)
    };
    assert_eq!(wanted(NOW).as_deref(), Some("encyclopedia"));
    Sources::portrait_fetched(&house.db, who, "encyclopedia", Fetched::Failed, NOW).unwrap();
    assert_eq!(wanted(NOW), None);
    assert_eq!(wanted(NOW + DAY).as_deref(), Some("encyclopedia"));
    Sources::portrait_fetched(&house.db, who, "encyclopedia", Fetched::Unusable, NOW).unwrap();
    assert_eq!(wanted(NOW).as_deref(), Some("catalogue"));
    Sources::portrait_fetched(&house.db, who, "catalogue", Fetched::Kept, NOW).unwrap();
    assert_eq!(wanted(NOW), None);
    Sources::portrait_lost(&house.db, who, "catalogue").unwrap();
    assert_eq!(wanted(NOW).as_deref(), Some("catalogue"));
}

#[test]
fn what_a_source_adds_of_its_own_is_kept_under_its_name() {
    let house = House::new();
    house.catalogued();
    let mut record = told("encyclopedia", "CC0");
    record.link = Some("https://encyclopedia.test/ann".to_owned());
    record.facts = vec![Fact {
        label: "Awards".to_owned(),
        values: vec![FactValue::Number(3.0)],
    }];
    let facts = record.facts.clone();
    house.asked(NOW, Answer::Found(vec![record]));
    let shown = Sources::facts(&house.db, house.writer.who()).unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].name.as_str(), &shown[0].facts), ("The encyclopedia", &facts));
}

#[test]
fn progress_counts_who_is_waiting_and_who_was_found() {
    let house = House::new();
    let writers = [
        house.writer.clone(),
        Writer {
            id: "8".to_owned(),
            ..house.writer.clone()
        },
    ];
    let progress = |now| Sources::progress(&house.db, &writers, &house.sources(), now).unwrap();
    assert_eq!(
        (progress(NOW).writers, progress(NOW).waiting, progress(NOW).found),
        (2, 2, 0)
    );
    house.known_to_both();
    assert_eq!((progress(NOW).waiting, progress(NOW).found), (1, 1));
    assert_eq!(Sources::known(&house.db).unwrap(), [("a".to_owned(), "7".to_owned())]);
}
