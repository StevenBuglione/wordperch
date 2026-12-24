#![expect(clippy::expect_used, reason = "tests fail by panicking")]

mod common;

use std::sync::{Arc, Mutex};

use common::{Lab, fixture};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use wordperch_plugins_api::host::Host;
use wordperch_sources_api::records::{
    BookQuery, FactValue, Identifier, KnownWork, Level, PersonLookup, PersonQuery, Question,
};
use wordperch_sources_api::source::{Answer, Source};
use wordperch_store::Sqlite;

const LAB: &str = "fixture.facts-lab";
const KEY: &str = "a-secret-key";
const PLENTY: u32 = 20;

struct Origin {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Origin {
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().expect("the list"))
    }
}

fn reply(path: &str, address: &str) -> String {
    let said = |status: &str, headers: &str, body: &str| {
        format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    };
    let moved = |to: &str| said("302 Found", &format!("Location: {to}\r\n"), "");
    match path {
        "/people/moved" => moved(&format!("{address}/people/ann")),
        "/people/away" => moved("http://elsewhere.example/people/ann"),
        "/people/home" => moved("https://192.168.1.1/people/ann"),
        "/people/told-away" => said("200 OK", "", "next https://elsewhere.example/people/ann"),
        "/people/told-more" => said("200 OK", "", &format!("next {address}/people/ann")),
        "/people/round" => said("200 OK", "", &format!("next {address}/people/round")),
        "/people/busy" => said("429 Too Many Requests", "Retry-After: 90\r\n", ""),
        "/people/gone" => said("404 Not Found", "", ""),
        "/people/ann" | "/find/people/Ann%20Reed" => said("200 OK", "", "Ann <i>Reed</i>"),
        "/books/9780306406157" | "/find/books/A%20Synthetic%20Book" => said("200 OK", "", "A Synthetic Book"),
        "/picture" => said("200 OK", "", "a picture"),
        _ => said("500 Internal Server Error", "", ""),
    }
}

async fn serve(mut stream: TcpStream, address: String, asked: Arc<Mutex<Vec<String>>>) {
    let mut head = Vec::new();
    let mut chunk = [0; 2048];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let count = stream.read(&mut chunk).await.expect("a request");
        if count == 0 {
            return;
        }
        head.extend(chunk.iter().take(count));
    }
    let head = String::from_utf8(head).expect("text");
    let path = head.split(' ').nth(1).expect("a path").to_owned();
    asked.lock().expect("the list").push(head);
    stream
        .write_all(reply(&path, &address).as_bytes())
        .await
        .expect("answered");
}

async fn origin() -> Origin {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (seen, here) = (Arc::clone(&asked), address.clone());
    drop(tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            drop(tokio::spawn(serve(stream, here.clone(), Arc::clone(&seen))));
        }
    }));
    Origin { address, asked }
}

fn sources(lab: &Lab) -> Vec<Arc<dyn Source>> {
    Host::<Sqlite>::sources(&lab.host)
}

async fn running(lab: &Lab, origin: &Origin) -> Arc<dyn Source> {
    lab.host.install(fixture("facts-lab")).await.expect("installed");
    assert!(sources(lab).is_empty(), "nothing is asked before an admin agrees");
    let settings = [
        ("address".to_owned(), origin.address.clone()),
        ("token".to_owned(), KEY.to_owned()),
    ];
    lab.host.configure(LAB, &settings).await.expect("configured");
    lab.host
        .approve(LAB, &["network:127.0.0.1".to_owned()])
        .await
        .expect("approved");
    let mut sources = sources(lab);
    assert_eq!(sources.len(), 1);
    sources.remove(0)
}

fn person(value: &str) -> Question {
    Question::ReadPerson(PersonLookup {
        identifier: Identifier {
            kind: "lab".to_owned(),
            value: value.to_owned(),
        },
        languages: vec!["es".to_owned()],
        otherwise: Some("en".to_owned()),
    })
}

fn read_book() -> Question {
    Question::ReadBook(Identifier {
        kind: "isbn".to_owned(),
        value: "9780306406157".to_owned(),
    })
}

fn failure<R: std::fmt::Debug>(answer: Answer<R>) -> String {
    let shown = format!("{answer:?}");
    let Answer::Failed(reason) = answer else {
        unreachable!("{shown}");
    };
    reason
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_comes_through_as_plain_text_with_only_what_the_plugin_said_it_supplies() {
    let (origin, lab) = (origin().await, Lab::new(|_| {}));
    let source = running(&lab, &origin).await;
    let find = Question::FindPeople(PersonQuery {
        names: vec!["Ann Reed".to_owned()],
        works: vec![KnownWork {
            title: "A Synthetic Book".to_owned(),
            identifiers: Vec::new(),
        }],
    });
    let asked = [
        (person("ann"), "/people/ann", vec!["es", "en"]),
        (find, "/find/people/Ann%20Reed", vec!["en"]),
    ];
    for (question, path, languages) in asked {
        let answered = source.people(&question, PLENTY).await;
        assert_eq!(answered.requests, 1);
        let Answer::Found(people) = answered.answer else {
            panic!("{answered:?}");
        };
        let ann = people.first().expect("a person");
        assert_eq!((people.len(), ann.id.as_str()), (1, "P1"));
        assert_eq!(ann.names, ["Ann Reed"]);
        assert_eq!(ann.sort_name, None);
        assert_eq!(ann.years(), (Some(1901), None));
        let given: Vec<&str> = ann
            .biographies
            .iter()
            .filter_map(|one| one.language.as_deref())
            .collect();
        assert_eq!(given, languages);
        let biography = ann.biographies.first().expect("a biography");
        assert_eq!(biography.credit.creator.as_deref(), Some("A painter"));
        assert_eq!(biography.credit.link.as_deref(), Some("https://lab.example/page"));
        assert!(biography.text.starts_with("Ann Reed wrote."), "{}", biography.text);
        assert!(!biography.text.contains(['<', '>']), "{}", biography.text);
        assert!(biography.text.ends_with("no key seen"), "{}", biography.text);
        let asked = origin.asked();
        assert!(
            asked.iter().all(|head| head.starts_with(&format!("GET {path} "))),
            "{asked:?}"
        );
        assert!(
            asked
                .iter()
                .all(|head| head.to_lowercase().contains(&format!("x-lab-key: {KEY}"))),
            "{asked:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_book_comes_through_the_same_way_by_its_number_and_by_its_title() {
    let (origin, lab) = (origin().await, Lab::new(|_| {}));
    let source = running(&lab, &origin).await;
    let find = Question::FindBooks(BookQuery {
        title: "A Synthetic Book".to_owned(),
        ..BookQuery::default()
    });
    for question in [read_book(), find] {
        let Answer::Found(books) = source.books(&question, PLENTY).await.answer else {
            panic!("{question:?}");
        };
        let book = books.first().expect("a book");
        assert_eq!((books.len(), book.title.as_deref()), (1, Some("A Synthetic Book")));
        let levels: Vec<Level> = book.identifiers.iter().map(|one| one.level).collect();
        assert_eq!(levels, [Level::Edition, Level::Work]);
        assert_eq!(book.authors.first().map(|one| one.name.as_str()), Some("Ann Reed"));
        assert_eq!(book.series.first().and_then(|one| one.number.as_deref()), Some("1.5"));
        assert_eq!(book.published.as_deref(), Some("2001-05"));
        assert_eq!(book.publisher, None);
        assert_eq!(book.covers.len(), 1);
        let fact = book.facts.first().expect("a fact");
        assert_eq!(
            (fact.label.as_str(), &fact.values[..]),
            ("Pages read aloud", &[FactValue::Number(12.0)][..])
        );
    }
    let crossed = source.people(&read_book(), PLENTY).await.answer;
    assert_eq!(failure(crossed), "The plugin answered another question.");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_step_leaves_the_hosts_the_admin_agreed_to() {
    let (origin, lab) = (origin().await, Lab::new(|_| {}));
    let source = running(&lab, &origin).await;
    for (who, steps) in [("moved", 2), ("told-more", 2)] {
        let answered = source.people(&person(who), PLENTY).await;
        assert!(matches!(answered.answer, Answer::Found(_)), "{who}: {answered:?}");
        assert_eq!((answered.requests, origin.asked().len()), (steps, 2), "{who}");
    }
    for who in ["away", "home", "told-away"] {
        let answered = source.people(&person(who), PLENTY).await;
        assert_eq!(answered.requests, 1, "{who}");
        drop(failure(answered.answer));
        assert_eq!(origin.asked().len(), 1, "{who}");
    }
    let picture = source.picture(&format!("{}/picture", origin.address), PLENTY).await;
    assert_eq!(picture.answer, Answer::Found(b"a picture".to_vec()));
    origin.asked();
    drop(failure(
        source.picture("https://elsewhere.example/picture", PLENTY).await.answer,
    ));
    assert_eq!(origin.asked(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_busy_silent_or_endless_source_is_no_answer() {
    let (origin, lab) = (origin().await, Lab::new(|_| {}));
    let source = running(&lab, &origin).await;
    let busy = source.people(&person("busy"), PLENTY).await.answer;
    assert_eq!(busy, Answer::Busy { wait_seconds: 90 });
    assert_eq!(source.people(&person("gone"), PLENTY).await.answer, Answer::Nothing);
    drop(failure(source.people(&person("broken"), PLENTY).await.answer));
    drop(failure(source.people(&person("round"), PLENTY).await.answer));
    origin.asked();
    let spent = source.people(&person("round"), 3).await;
    assert!(matches!(spent.answer, Answer::Busy { .. }), "{spent:?}");
    assert_eq!((spent.requests, origin.asked().len()), (3, 3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turning_the_plugin_off_takes_the_source_away() {
    let (origin, lab) = (origin().await, Lab::new(|_| {}));
    drop(running(&lab, &origin).await);
    lab.host.set_enabled(LAB, false).await.expect("turned off");
    assert_eq!(sources(&lab).len(), 0);
    lab.host.set_enabled(LAB, true).await.expect("turned on");
    assert_eq!(sources(&lab).len(), 1);
    assert_eq!(origin.asked(), Vec::<String>::new());
}
