use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use wordperch_sources_api::records::{
    BookRecord, Credit, CreditedText, Fact, FactValue, Identifier, PersonRecord, PictureLink, Question,
};
use wordperch_sources_api::source::{About, Answer, Answered, Introduction, Pending, Source};
use wordperch_sources_api::{Installed, Sources as _};

use super::*;
use crate::api::people::looking::{Asked, Queue, arrange, step};
use crate::api::people::order::{reorder, shown};

#[derive(Debug)]
struct Speaks {
    introduction: Introduction,
    questions: Mutex<Vec<Question>>,
    down: AtomicBool,
}

fn source(id: &str) -> Arc<Speaks> {
    Arc::new(Speaks {
        introduction: Introduction {
            id: id.to_owned(),
            name: format!("The {id}"),
            version: "1.0.0".to_owned(),
            people: Some(About {
                reads: vec![id.to_owned()],
                finds: true,
                supplies: ["biography", "portrait", "years"].map(str::to_owned).to_vec(),
                languages: ["en", "es"].map(str::to_owned).to_vec(),
            }),
            ..Introduction::default()
        },
        questions: Mutex::default(),
        down: AtomicBool::new(false),
    })
}

impl Speaks {
    fn answer<R>(answer: Answer<R>) -> Answered<R> {
        Answered { answer, requests: 1 }
    }

    fn record(&self, name: &str, languages: &[String]) -> PersonRecord {
        let id = &self.introduction.id;
        let credit = Credit {
            licence: Some("CC BY-SA 4.0".to_owned()),
            creator: Some(format!("A friend of {id}")),
            ..Credit::default()
        };
        PersonRecord {
            id: name.to_owned(),
            names: vec![name.to_owned()],
            identifiers: vec![Identifier {
                kind: id.clone(),
                value: name.to_owned(),
            }],
            born: Some("1901-02-03".to_owned()),
            biographies: languages
                .iter()
                .map(|language| CreditedText {
                    text: match language.as_str() {
                        "en" => format!("{name}, says {id}."),
                        other => format!("{name}, says {id} in {other}."),
                    },
                    language: Some(language.clone()),
                    credit: credit.clone(),
                })
                .collect(),
            portrait: Some(PictureLink {
                address: format!("https://{id}.test/{name}.jpg"),
                width: None,
                height: None,
                credit,
            }),
            facts: vec![Fact {
                label: "Awards".to_owned(),
                values: vec![FactValue::Number(3.0)],
            }],
            ..PersonRecord::default()
        }
    }

    fn asked(&self) -> Vec<Question> {
        std::mem::take(&mut self.questions.lock().unwrap())
    }
}

impl Source for Speaks {
    fn introduction(&self) -> &Introduction {
        &self.introduction
    }

    fn people<'a>(&'a self, question: &'a Question, _: u32) -> Pending<'a, Answered<Vec<PersonRecord>>> {
        self.questions.lock().unwrap().push(question.clone());
        let answer = match question {
            _ if self.down.load(Ordering::Relaxed) => Answer::Failed("It is down.".to_owned()),
            Question::FindPeople(query) => {
                let mut record = self.record(&query.names[0], &[]);
                record.works = query.works.clone();
                Answer::Found(vec![record])
            }
            Question::ReadPerson(asked) => Answer::Found(vec![self.record(&asked.identifier.value, &asked.languages)]),
            Question::ReadBook(_) | Question::FindBooks(_) => Answer::Nothing,
        };
        Box::pin(async move { Self::answer(answer) })
    }

    fn books<'a>(&'a self, _: &'a Question, _: u32) -> Pending<'a, Answered<Vec<BookRecord>>> {
        Box::pin(async { Self::answer(Answer::Nothing) })
    }

    fn picture<'a>(&'a self, address: &'a str, _: u32) -> Pending<'a, Answered<Vec<u8>>> {
        Box::pin(async move { Self::answer(Answer::Found(address.as_bytes().to_vec())) })
    }
}

fn installed(id: &str, on: bool) -> Installed {
    Installed {
        id: id.to_owned(),
        name: format!("The {id}"),
        on,
        asks: Vec::new(),
    }
}

struct Told {
    shelf: Shelf,
    sources: Vec<Arc<Speaks>>,
}

impl Told {
    async fn by(ids: &[&str]) -> Self {
        let shelf = Shelf::new().await;
        let told = Self {
            shelf,
            sources: ids.iter().map(|id| source(id)).collect(),
        };
        told.arranged(&ids.iter().map(|id| (*id, true)).collect::<Vec<_>>())
            .await;
        told.asked().await;
        told
    }

    fn sources(&self) -> Vec<Asked> {
        let mut asked: Vec<Asked> = Vec::with_capacity(self.sources.len());
        for one in &self.sources {
            asked.push(Arc::<Speaks>::clone(one));
        }
        asked
    }

    async fn arranged(&self, plugins: &[(&str, bool)]) {
        for (id, _) in plugins {
            wordperch_sources::Sources::agree(&self.shelf.ada.house.db, id, &[]).unwrap();
        }
        let plugins = plugins.iter().map(|(id, on)| installed(id, *on)).collect();
        arrange(&self.shelf.ada.house.server, plugins, false).await.unwrap();
    }

    async fn asked(&self) {
        let mut queue = Queue::default();
        let server = &self.shelf.ada.house.server;
        for _ in 0..50 {
            if step(server, self.sources(), &mut queue).await.unwrap() > Duration::from_secs(1) {
                return;
            }
        }
        panic!("the writers were never all looked up");
    }

    async fn detail(&self, name: &str) -> Value {
        let id = self.shelf.id_of(name).await;
        self.shelf.ask(&format!("authors/{id}")).await
    }

    async fn biography(&self, name: &str) -> Option<String> {
        self.detail(name).await["biography"]["text"].as_str().map(str::to_owned)
    }
}

#[tokio::test]
async fn sources_fill_what_the_library_leaves_out_and_say_whose_it_is() {
    let told = Told::by(&["a"]).await;
    let [mara, jory] = AUTHORS;
    let detail = told.detail(jory.name).await;
    let source = json!({
        "kind": "source", "name": "The a", "licence": "CC BY-SA 4.0", "creator": "A friend of a"
    });
    assert_eq!(
        detail["biography"],
        json!({ "text": format!("{}, says a.", jory.name), "language": "en", "source": source })
    );
    assert_eq!(detail["portrait"]["source"], source);
    assert_eq!(
        detail["years"],
        json!({ "born": 1901, "source": { "kind": "source", "name": "The a" } })
    );
    assert_eq!(
        detail["facts"],
        json!([{ "source": { "kind": "source", "name": "The a" },
            "facts": [{ "label": "Awards", "values": [{ "kind": "number", "text": "3" }] }] }])
    );
    let id = told.shelf.id_of(jory.name).await;
    let version = told.shelf.author(jory.name).await["portrait"]
        .as_str()
        .unwrap()
        .to_owned();
    let picture = told
        .shelf
        .picture(&format!("authors/{id}/portrait?size=small&v={version}"))
        .await;
    assert_eq!(
        (picture.status, picture.bytes.as_slice()),
        (200, b"a small picture".as_slice())
    );

    let detail = told.detail(mara.name).await;
    assert_eq!(detail["biography"]["source"]["kind"], "library");
    assert_eq!(detail["portrait"]["source"]["kind"], "library");
    assert_eq!(detail["years"]["born"], 1901);
}

#[tokio::test]
async fn a_source_hears_names_titles_and_numbers_only_and_nobody_is_asked_twice() {
    let told = Told::by(&["a"]).await;
    let questions = told.sources[0].asked();
    assert_ne!(questions.len(), 0);
    for question in &questions {
        let (Question::FindPeople(_) | Question::ReadPerson(_)) = question else {
            panic!("{question:?}");
        };
    }
    told.asked().await;
    assert_eq!(told.sources[0].asked().len(), 0);
}

#[tokio::test]
async fn a_writer_of_private_books_alone_is_never_looked_up() {
    let shelf = Shelf::new().await;
    shelf
        .ada
        .house
        .db
        .execute_batch(
            "INSERT INTO ai_book_policy(principal_id, book_id, private, revision)
             SELECT (SELECT id FROM library_reader LIMIT 1), id, 1, 1 FROM library_series WHERE true",
        )
        .unwrap();
    let told = Told {
        shelf,
        sources: vec![source("a")],
    };
    told.arranged(&[("a", true)]).await;
    for author in AUTHORS {
        told.detail(author.name).await;
    }
    told.asked().await;
    assert_eq!(told.sources[0].asked().len(), 0);
}

#[tokio::test]
async fn the_author_a_reader_opened_last_is_the_next_to_be_looked_up() {
    for wanted in AUTHORS {
        let told = Told {
            shelf: Shelf::new().await,
            sources: vec![source("a")],
        };
        told.arranged(&[("a", true)]).await;
        for author in AUTHORS.iter().filter(|author| author.name != wanted.name) {
            told.detail(author.name).await;
        }
        told.detail(wanted.name).await;
        let server = &told.shelf.ada.house.server;
        step(server, told.sources(), &mut Queue::default()).await.unwrap();
        let asked = told.sources[0].asked();
        let Some(Question::FindPeople(query)) = asked.first() else {
            panic!("{asked:?}");
        };
        assert_eq!(query.names, [wanted.name]);
    }
}

#[tokio::test]
async fn a_reader_sees_the_biography_in_the_apps_language_and_english_when_it_is_an_odd_one() {
    let told = Told::by(&["a"]).await;
    let name = AUTHORS[1].name;
    let id = told.shelf.id_of(name).await;
    let page = async |language: &str| {
        let page = told.shelf.ask(&format!("authors/{id}?language={language}")).await;
        page["biography"]["text"].as_str().unwrap().to_owned()
    };
    let (english, spanish) = (format!("{name}, says a."), format!("{name}, says a in es."));
    told.sources[0].asked();
    assert_eq!(page("es").await, english, "nobody asked in Spanish yet");
    told.asked().await;
    let asked = told.sources[0].asked();
    let languages: Vec<&[String]> = asked
        .iter()
        .filter_map(|question| match question {
            Question::ReadPerson(lookup) => Some(lookup.languages.as_slice()),
            Question::FindPeople(_) | Question::ReadBook(_) | Question::FindBooks(_) => None,
        })
        .collect();
    assert_eq!((languages.len(), asked.len()), (AUTHORS.len(), AUTHORS.len()));
    assert!(languages.iter().all(|one| *one == ["es"]), "{languages:?}");
    assert_eq!(page("es").await, spanish);
    assert_eq!(page("es-MX").await, spanish);
    for odd in ["en", "fr", "", "%00", "es%2F.."] {
        assert_eq!(page(odd).await, english, "{odd}");
    }
}

#[tokio::test]
async fn turning_a_source_off_shows_the_next_and_turning_it_on_brings_it_back_without_a_question() {
    let told = Told::by(&["a", "b"]).await;
    let name = AUTHORS[1].name;
    let says = |id: &str| Some(format!("{name}, says {id}."));
    assert_eq!(told.biography(name).await, says("a"));
    told.sources[0].asked();
    told.arranged(&[("a", false), ("b", true)]).await;
    assert_eq!(told.biography(name).await, says("b"));
    assert_eq!(told.detail(name).await["facts"].as_array().unwrap().len(), 1);
    told.arranged(&[("a", true), ("b", true)]).await;
    assert_eq!(told.biography(name).await, says("a"));
    told.asked().await;
    assert_eq!(told.sources[0].asked().len(), 0);
    told.arranged(&[]).await;
    let detail = told.detail(name).await;
    for gone in ["biography", "portrait", "years", "facts"] {
        assert_eq!(detail.get(gone), None, "{gone}");
    }
}

#[tokio::test]
async fn an_admin_changes_the_order_and_sees_how_far_it_is() {
    let told = Told::by(&["a", "b"]).await;
    let name = AUTHORS[1].name;
    let server = &told.shelf.ada.house.server;
    let subject = wordperch_sources_api::Subject::People;
    let order = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    reorder(server, subject, &told.sources(), order(&["b", "a"]))
        .await
        .map_err(|_| "refused")
        .unwrap();
    assert_eq!(told.biography(name).await, Some(format!("{name}, says b.")));
    for wrong in [&["b", "b"][..], &["c"]] {
        assert!(reorder(server, subject, &told.sources(), order(wrong)).await.is_err());
    }
    let shown = shown(server, told.sources()).await.map_err(|_| "refused").unwrap();
    let ids: Vec<&str> = shown.people.iter().map(|one| one.id.as_str()).collect();
    assert_eq!((ids, shown.books.len()), (vec!["b", "a"], 0));
    assert_eq!((shown.authors.waiting, shown.authors.found), (0, shown.authors.total));
}

#[tokio::test]
async fn an_admins_choice_outlives_every_lookup() {
    let told = Told::by(&[]).await;
    let name = AUTHORS[1].name;
    let id = told.shelf.id_of(name).await;
    for field in ["biography", "portrait"] {
        let gone = told
            .shelf
            .admin("DELETE", &format!("admin/authors/{id}/{field}"), Value::Null)
            .await;
        assert_eq!(gone.0, 200);
    }
    let told = Told {
        sources: vec![source("a")],
        ..told
    };
    told.arranged(&[("a", true)]).await;
    told.asked().await;
    let detail = told.detail(name).await;
    assert_eq!((detail.get("biography"), detail.get("portrait")), (None, None));
    assert_eq!(detail["years"]["born"], 1901);
    let found = told
        .shelf
        .admin("POST", &format!("admin/authors/{id}/portrait/found"), Value::Null)
        .await;
    assert_eq!(found.0, 200);
    told.asked().await;
    assert_eq!(told.detail(name).await["portrait"]["source"]["name"], "The a");
}

#[tokio::test]
async fn a_source_that_is_down_holds_nobody_up_and_changes_nothing() {
    let shelf = Shelf::new().await;
    let told = Told {
        shelf,
        sources: vec![source("a"), source("b")],
    };
    told.sources[0].down.store(true, Ordering::Relaxed);
    told.arranged(&[("a", true), ("b", true)]).await;
    told.asked().await;
    let name = AUTHORS[1].name;
    assert_eq!(told.biography(name).await, Some(format!("{name}, says b.")));
}

#[tokio::test]
async fn only_an_admin_sees_or_orders_the_sources() {
    let shelf = Shelf::new().await;
    let (status, sources) = shelf.admin("GET", "admin/sources", Value::Null).await;
    assert_eq!(status, 200, "{sources}");
    assert_eq!((&sources["people"], &sources["books"]), (&json!([]), &json!([])));
    assert_eq!(
        shelf
            .admin("PUT", "admin/sources/people", json!({ "order": [] }))
            .await
            .0,
        200
    );
    assert_eq!(
        shelf
            .admin("PUT", "admin/sources/people", json!({ "order": ["x"] }))
            .await
            .0,
        422
    );
    let house = &shelf.ada.house;
    let reader = house.call("GET", "admin/sources", &shelf.ada.cookie, Value::Null).await;
    assert!(matches!(reader.status, 401 | 403), "{}", reader.status);
}
