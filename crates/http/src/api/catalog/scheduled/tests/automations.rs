use std::fs;

use serde_json::json;
use wordperch_crypto::tokens::automation_folder;
use wordperch_testkit::library::data::{OWNER, RESTRICTED};

use super::Shelves;
use super::lending::REFUSED;
use crate::api::automations::round;
use crate::api::browse::tests::linked::{bind, connect, sync};

impl Shelves {
    async fn finishes(&self, name: &str, cookie: &str, book: &str) -> String {
        let notes = json!({
            "target": "markdown",
            "label": "Notes",
            "events": ["book.finished"],
            "folder": name,
        });
        let made = self.house.call("POST", "me/automations", cookie, notes).await;
        assert!((200..300).contains(&made.status), "{}", made.body);
        let event = format!("finish-{name}");
        self.happens(name, &event, book);
        event
    }

    fn happens(&self, name: &str, event: &str, book: &str) {
        let id = self.id(name);
        self.change(
            "INSERT INTO automation_event(id,principal_id,kind,subject,book_id,data,at) VALUES(?1,?2,'book.finished',?1,?3,'{}',1)",
            [event, &id, book],
        );
        self.change(
            "INSERT INTO automation_delivery(automation_id,event_id,state,next_at) SELECT id,?,'pending',0 FROM automation WHERE principal_id=?",
            [event, &id],
        );
    }

    fn delivery(&self, event: &str) -> String {
        self.house
            .db
            .query_row(
                "SELECT state FROM automation_delivery WHERE event_id=?",
                [event],
                |row| row.get(0),
            )
            .unwrap()
    }
}

#[tokio::test]
async fn an_automation_tells_of_a_book_in_a_folder_and_never_of_a_hidden_one() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let mut events = Vec::new();
    for name in ["ada", "bea", "carl"] {
        let cookie = home.enroll(name).await;
        let books = home.books(&cookie).await;
        let (_, lantern) = books.iter().find(|(title, _)| title == "The Lantern Road").unwrap();
        events.push(home.finishes(name, &cookie, lantern).await);
    }
    home.only_sees("bea", &[&cellar]);
    home.turn_off("carl");

    assert!(Box::pin(round(&home.house.server)).await.is_ok());

    let states: Vec<String> = events.iter().map(|event| home.delivery(event)).collect();
    assert_eq!(states, ["delivered", "skipped", "skipped"]);
    let readers = home.house.state().join("exports");
    let folders = fs::read_dir(&readers).unwrap().count();
    assert_eq!(folders, 1, "nothing is written for the others");
    let folder = readers.join(automation_folder(&home.id("ada"))).join("ada");
    let notes = fs::read_dir(folder)
        .unwrap()
        .map(|file| fs::read_to_string(file.unwrap().path()).unwrap());
    let notes: Vec<String> = notes.collect();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("The Lantern Road"), "{}", notes[0]);
}

#[tokio::test]
async fn an_automation_keeps_the_age_limit_and_waits_for_a_library_that_is_away() {
    let (home, north) = Shelves::reaching(connect);
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &RESTRICTED);
    let bea = home.enroll("bea").await;
    bind(&home.house, &home.id("bea"), &OWNER);
    home.only_sees("bea", &["@north/1"]);
    let books = home.books(&bea).await;
    let (_, riverside) = books.iter().find(|(title, _)| title == "Riverside Tales").unwrap();
    let event = home.finishes("ada", &ada, riverside).await;
    let allowed = home.finishes("bea", &bea, riverside).await;
    assert!(Box::pin(round(&home.house.server)).await.is_ok());
    assert_eq!(
        home.delivery(&event),
        "skipped",
        "the book is above the reader's age limit"
    );
    assert_eq!(home.delivery(&allowed), "delivered");

    home.change(
        "UPDATE automation_delivery SET state='pending',next_at=0,attempts=0",
        [],
    );
    drop(north);
    assert!(Box::pin(round(&home.house.server)).await.is_ok());
    assert_eq!(home.delivery(&event), "pending", "the library that is away may have it");
}

#[tokio::test]
async fn an_automation_waits_until_the_library_is_linked_again() {
    for beside_a_folder in [true, false] {
        let (home, _north) = Shelves::reaching(connect);
        home.enroll("ada").await;
        let hers = home.id("ada");
        home.library("Attic", "The Lantern Road", (!beside_a_folder).then_some(&hers));
        let bea = home.enroll("bea").await;
        bind(&home.house, &home.id("bea"), &OWNER);
        sync(&home.house, &[&bea]).await;
        let books = home.books(&bea).await;
        let (_, riverside) = books.iter().find(|(title, _)| title == "Riverside Tales").unwrap();
        let event = home.finishes("bea", &bea, riverside).await;

        home.happens("bea", "again", riverside);
        if beside_a_folder {
            let (_, lantern) = books.iter().find(|(title, _)| title == "The Lantern Road").unwrap();
            home.happens("bea", "another-book", lantern);
        }

        bind(&home.house, &home.id("bea"), &REFUSED);
        for _ in 0..12 {
            home.change("UPDATE automation_delivery SET next_at=0 WHERE state='pending'", []);
            assert!(Box::pin(round(&home.house.server)).await.is_ok());
            assert!(Box::pin(round(&home.house.server)).await.is_ok());
            assert_eq!(home.delivery(&event), "pending", "{beside_a_folder}");
            assert_eq!(home.delivery("again"), "pending", "{beside_a_folder}");
        }
        if beside_a_folder {
            assert_eq!(home.delivery("another-book"), "delivered");
        }
        let automation = home
            .house
            .call("GET", "me/automations", &bea, serde_json::Value::Null)
            .await;
        assert!(
            automation
                .body
                .to_string()
                .contains("until you link your library again"),
            "{}",
            automation.body
        );

        bind(&home.house, &home.id("bea"), &OWNER);
        home.change("UPDATE automation_delivery SET next_at=0", []);
        assert!(Box::pin(round(&home.house.server)).await.is_ok());
        assert_eq!(home.delivery(&event), "delivered", "{beside_a_folder}");
        assert_eq!(home.delivery("again"), "pending", "one after the other");
        assert!(Box::pin(round(&home.house.server)).await.is_ok());
        assert_eq!(home.delivery("again"), "delivered", "{beside_a_folder}");
    }
}
