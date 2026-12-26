use serde_json::{Value, json};
use wordperch_testkit::library::data::OWNER;

use super::{KEPT_OUT, Key, Kind, Shelves, answered};

const EVERY_SCOPE: [&str; 4] = ["library:read", "notes:read", "notes:write", "progress:read"];

struct Noted {
    book: String,
    edition: String,
    note: String,
    mark: String,
}

fn id(number: usize) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

impl Shelves {
    async fn makes_noting(&self, cookie: &str, libraries: Option<&[&str]>) -> Key {
        let mut asked = json!({ "label": "Script", "scopes": EVERY_SCOPE });
        if let Some(libraries) = libraries {
            asked["libraries"] = json!(libraries);
        }
        self.made(cookie, Kind::Script, "me/keys", asked).await
    }

    async fn annotates(&self, cookie: &str, title: &str, word: &str, number: usize) -> Noted {
        let book = self.book(cookie, title).await;
        let opened = self.prepares(cookie, &book).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        let edition = opened.body["editionId"].as_str().unwrap().to_owned();
        let href = "(SELECT min(href) FROM reading_resource WHERE edition_id=";
        let reader = self.id("ada");
        let (note, mark) = (id(number), id(number + 10));
        self.writes_note(&note, &book, &edition, word, 100);
        self.change(
            &format!("INSERT INTO reader_bookmark VALUES(?1,?2,?3,?4,{href}?4),3,?5,1,1)"),
            [&mark, &reader, &book, &edition, word],
        );
        let prompt = json!({ "question": format!("Why {word}?"), "quote": word, "href": "", "start": 0, "end": 0 });
        let saved = id(number + 20);
        self.change(
            &format!(
                "INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at)
                 VALUES(?1,?2,?3,{href}?3),?1,?4,100)"
            ),
            [&saved, &reader, &edition, &prompt.to_string()],
        );
        self.change(
            "INSERT INTO note_search_fts(note_id,principal_id,edition_id,href,question,quote,reflection)
             VALUES(?1,?2,?3,'','Why does it glow?',?4,'')",
            [&saved, &reader, &edition, word],
        );
        self.change(
            "INSERT INTO ai_card_review(id,principal_id,note_id,note_revision) VALUES(?1,?2,?1,1)",
            [&note, &reader],
        );
        self.change(
            &format!(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
                 VALUES(?1,?2,{href}?2),40,1)"
            ),
            [&reader, &edition],
        );
        self.change(
            "INSERT INTO reader_finish_event VALUES(?1,?2,100,'mark')",
            [&reader, &book],
        );
        Noted {
            book,
            edition,
            note,
            mark,
        }
    }

    fn writes_note(&self, note: &str, book: &str, edition: &str, word: &str, at: i64) {
        self.change(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,
                created_at,updated_at)
             VALUES(?1,?2,?3,?4,(SELECT min(href) FROM reading_resource WHERE edition_id=?4),1,9,?5,?6,1,?7,?7)",
            rusqlite::params![
                note,
                self.id("ada"),
                book,
                edition,
                word,
                format!("Remember #{word}"),
                at
            ],
        );
    }

    fn keeps_a_vault_note(&self) {
        self.change(
            "INSERT INTO legacy_markdown_note VALUES('vault','archive',?1,'old','diary.md','sum','# Loose diary','imported',100)",
            [self.id("ada")],
        );
    }

    async fn gets(&self, key: &Key, path: &str) -> (u16, String) {
        self.sends("GET", &format!("/api/v2/{path}"), &key.sent, Value::Null)
            .await
    }

    async fn status(&self, key: &Key, path: &str) -> u16 {
        self.gets(key, path).await.0
    }

    async fn told(&self, key: &Key, path: &str) -> String {
        let (status, body) = self.gets(key, path).await;
        assert_eq!(status, 200, "{path}: {body}");
        body
    }

    async fn sorted_tour() -> (Self, String, Noted, Noted, String) {
        let home = Self::new();
        let attic = home.library("Attic", "The Lantern Road", None);
        home.library("Cellar", "The Iron Gate", None);
        let ada = home.enroll("ada").await;
        let inside = home.annotates(&ada, "The Lantern Road", "wick", 1).await;
        let outside = home.annotates(&ada, "The Iron Gate", "anvil", 2).await;
        home.keeps_a_vault_note();
        (home, ada, inside, outside, attic)
    }
}

const LISTS: [&str; 6] = [
    "highlights",
    "highlights/export",
    "highlights/export?format=csv",
    "notebook",
    "home",
    "me/stats",
];

fn mentions(body: &str, words: &[&str]) -> bool {
    let body = body.to_lowercase();
    words.iter().any(|word| body.contains(word))
}

#[tokio::test]
async fn a_limited_key_lists_only_what_was_noted_in_its_libraries() {
    let (home, ada, inside, outside, attic) = Shelves::sorted_tour().await;
    let key = home.makes_noting(&ada, Some(&[&attic])).await;
    for path in LISTS {
        let body = home.told(&key, path).await;
        assert!(mentions(&body, &["wick", "lantern"]), "{path}: {body}");
        assert!(!mentions(&body, &["anvil", "iron gate", "diary"]), "{path}: {body}");
        assert!(!body.contains(&outside.note) && !body.contains(&outside.book), "{path}");
    }
    let page = answered(home.gets(&key, "highlights").await).unwrap();
    assert_eq!((&page["total"], &page["tags"]), (&json!(1), &json!(["wick"])));
    assert_eq!(page["books"].as_array().unwrap().len(), 1);
    assert_eq!(page["highlights"][0]["id"], inside.note);
    let nothing = answered(home.gets(&key, &format!("highlights?book={}", outside.book)).await).unwrap();
    assert_eq!(nothing["total"], 0);
    let first = answered(home.gets(&key, "home").await).unwrap();
    assert_eq!(
        first["catchUp"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|card| card["title"] == "1 card due")
            .count(),
        1
    );
    let found = home.told(&key, "notes/search?q=glow").await;
    assert!(mentions(&found, &["wick"]) && !mentions(&found, &["anvil"]), "{found}");
    assert_eq!(home.told(&key, "notes/search?q=anvil").await, "[]");
}

#[tokio::test]
async fn a_limited_key_reaches_no_note_by_its_id_outside_its_libraries() {
    let (home, ada, inside, outside, attic) = Shelves::sorted_tour().await;
    let key = home.makes_noting(&ada, Some(&[&attic])).await;
    let paths = |noted: &Noted| {
        [
            format!("notes/{}/revisions", noted.note),
            format!("books/{}/notes", noted.book),
            format!("books/{}/bookmarks", noted.book),
            format!("editions/{}/progress", noted.edition),
        ]
    };
    for path in paths(&inside) {
        assert_eq!(home.status(&key, &path).await, 200, "{path}");
    }
    for path in paths(&outside) {
        assert_eq!(home.status(&key, &path).await, KEPT_OUT, "{path}");
    }
    let changes = |noted: &Noted| {
        [
            (
                "PATCH",
                format!("/api/v2/notes/{}", noted.note),
                json!({ "body": "Changed" }),
            ),
            ("DELETE", format!("/api/v2/notes/{}", noted.note), Value::Null),
            ("DELETE", format!("/api/v2/bookmarks/{}", noted.mark), Value::Null),
        ]
    };
    for (method, path, body) in changes(&outside) {
        let (status, told) = home.sends(method, &path, &key.sent, body).await;
        assert_eq!(status, KEPT_OUT, "{method} {path}: {told}");
        assert!(!mentions(&told, &["anvil"]), "{told}");
        let (missing, unknown) = home
            .sends(
                method,
                &path.replace("00000000-", "11111111-"),
                &key.sent,
                json!({ "body": "x" }),
            )
            .await;
        assert_eq!((missing, unknown), (KEPT_OUT, told), "{method}: as if it weren't there");
    }
    let kept = "SELECT (SELECT count(*) FROM reader_note WHERE body='Remember #anvil')
        + (SELECT count(*) FROM reader_bookmark WHERE excerpt='anvil')";
    assert_eq!(home.house.count(kept), 2);
    for ((method, path, body), expected) in changes(&inside).into_iter().zip([200, 204, 204]) {
        let (status, told) = home.sends(method, &path, &key.sent, body).await;
        assert_eq!(status, expected, "{method} {path}: {told}");
    }
}

#[tokio::test]
async fn a_limited_key_adds_only_to_its_books_and_never_learns_of_a_note_by_reusing_its_id() {
    let (home, ada, inside, outside, attic) = Shelves::sorted_tour().await;
    let key = home.makes_noting(&ada, Some(&[&attic])).await;
    let href = "one.xhtml";
    let note = json!({ "href": href, "start": 1, "end": 9, "quote": "flame", "body": "Mine" });
    let mark = json!({ "href": href, "offset": 7, "excerpt": "flame" });
    for (list, body) in [("notes", &note), ("bookmarks", &mark)] {
        for (book, expected) in [(&outside.book, KEPT_OUT), (&inside.book, 201)] {
            let path = format!("/api/v2/books/{book}/{list}");
            let (status, told) = home.sends("POST", &path, &key.sent, body.clone()).await;
            assert_eq!(status, expected, "{path}: {told}");
        }
    }
    let (draft, path) = (id(50), format!("/api/v2/books/{}/notes", inside.book));
    home.change(
        "INSERT INTO note_draft(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at)
         VALUES(?1,?2,?3,?4,'one.xhtml',1,9,'anvil','anvil',1)",
        [&draft, &home.id("ada"), &outside.book, &outside.edition],
    );
    for known in [&outside.note, &draft] {
        let mut again = note.clone();
        again["id"] = json!(known);
        let (status, told) = home.sends("POST", &path, &key.sent, again).await;
        assert_eq!(status, 422, "{told}");
        assert!(!mentions(&told, &["anvil"]), "{told}");
    }
    assert_eq!(home.house.count("SELECT count(*) FROM note_draft"), 1);
    assert_eq!(home.house.count("SELECT count(*) FROM reader_note"), 3);
    let mut again = note.clone();
    again["id"] = json!(inside.note);
    let (status, told) = home.sends("POST", &path, &key.sent, again).await;
    assert_eq!((status, mentions(&told, &["wick"])), (201, true), "{told}");
}

#[tokio::test]
async fn notes_outside_the_limit_leave_no_gaps_in_the_notebook() {
    let (home, ada, inside, outside, attic) = Shelves::sorted_tour().await;
    for number in 100..180 {
        home.writes_note(&id(number), &outside.book, &outside.edition, "anvil", 1_000);
    }
    let key = home.makes_noting(&ada, Some(&[&attic])).await;
    let page = answered(home.gets(&key, "notebook").await).unwrap();
    let ids: Vec<&str> = page["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [inside.note.as_str(), id(21).as_str()]);
    assert_eq!(page["more"], false);
}

#[tokio::test]
async fn a_key_without_a_limit_and_the_app_see_every_note() {
    let (home, ada, inside, outside, _) = Shelves::sorted_tour().await;
    let key = home.makes_noting(&ada, None).await;
    for path in LISTS {
        let body = home.told(&key, path).await;
        assert!(mentions(&body, &["wick", "lantern"]), "{path}: {body}");
        assert!(mentions(&body, &["anvil", "iron gate"]), "{path}: {body}");
        if path != "highlights/export" && !path.ends_with("csv") {
            let shown = home.house.call("GET", path, &ada, Value::Null).await;
            assert_eq!(shown.body, serde_json::from_str::<Value>(&body).unwrap(), "{path}");
        }
    }
    assert!(mentions(&home.told(&key, "notebook").await, &["loose diary"]));
    for noted in [&inside, &outside] {
        let path = format!("notes/{}/revisions", noted.note);
        assert_eq!(home.status(&key, &path).await, 200);
    }
}

#[tokio::test]
async fn a_limited_key_gets_no_offline_shelf_when_its_library_is_down() {
    let (home, (_north, kavita)) = Shelves::beside_kavita();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.main_library("ada", &kavita, &OWNER);
    home.waits_for(&ada, "The Iron Key").await;
    home.annotates(&ada, "The Lantern Road", "wick", 1).await;
    let key = home.makes_noting(&ada, Some(&["1"])).await;
    drop(kavita);
    for path in LISTS {
        let (_, body) = home.gets(&key, path).await;
        assert!(!mentions(&body, &["wick", "lantern road"]), "{path}: {body}");
    }
}
