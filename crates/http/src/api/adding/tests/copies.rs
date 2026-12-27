use wordperch_library_api::works::Works as _;
use wordperch_store::now;

use super::*;
use crate::api::browse::tests::linked;
use crate::{Services, Tested};

const KEY: &str = "The Iron Key";
const LISTS: [&str; 5] = ["books", "series", "authors", "home", "search?query=Iron"];

impl Home {
    fn copy_of(&self, title: &str, native: bool) -> (String, String) {
        self.house
            .db
            .query_row(
                "SELECT copy_id,book_id FROM catalog_book WHERE title=? AND (connection_id='native-folders')=?",
                rusqlite::params![title, native],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }

    fn joins_works(&self, one: &str, other: &str) {
        self.house
            .server
            .store()
            .unwrap()
            .write(|tx| <Tested as Services>::LibraryWorks::confirm(tx, one, other, now()))
            .unwrap();
    }

    async fn with_two_copies() -> (Self, String, [String; 2], impl Sized) {
        let (home, kavita) = Self::connected().await;
        linked::sync(&home.house, &[&home.ada]).await;
        home.add(&home.ada, "key.epub", &volume(KEY, "Ines Moor", None, ""))
            .await;
        let (theirs, one) = home.copy_of(KEY, false);
        let (own, other) = home.copy_of(KEY, true);
        if one != other {
            home.joins_works(&one, &other);
        }
        let work = home.copy_of(KEY, false).1;
        assert_eq!(home.copy_of(KEY, true).1, work);
        (home, work, [theirs, own], kavita)
    }

    async fn copies(&self, who: &str, book: &str) -> Vec<Value> {
        let detail = self.get(who, &format!("books/{book}/detail")).await;
        detail["copies"].as_array().cloned().unwrap_or_default()
    }

    async fn opens_copy(&self, who: &str, book: &str, copy: &str) -> String {
        let path = format!("books/{book}/prepare?copy={copy}");
        let reply = self.ask(who, "POST", &path, json!({})).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        text(&reply.body, "editionId").to_owned()
    }

    fn notes_on(&self, name: &str, book: &str, edition: &str) {
        self.house
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                    created_at,updated_at) VALUES('kept',?1,?2,?3,'one.xhtml',1,9,'lamp','about the lamp',1,1)",
                [&self.id(name), book, edition],
            )
            .unwrap();
    }

    async fn searched(&self, who: &str, words: &str) -> Vec<Value> {
        let found = self.get(who, &format!("search?query={words}")).await;
        found["books"].as_array().unwrap().clone()
    }

    async fn finished(&self, who: &str, book: &str) {
        let reply = self
            .ask(who, "POST", "me/stats/finishes", json!({"bookId": book, "to": now()}))
            .await;
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    async fn remembers(&self, who: &str, book: &str) -> Value {
        let stats = self.get(who, "me/stats").await;
        let books = stats["books"].as_array().unwrap();
        books.iter().find(|one| one["bookId"] == book).unwrap()["title"].clone()
    }

    async fn knows_nothing_of(&self, who: &str, book: &str, words: &str) {
        let path = format!("books/{book}/detail");
        assert_eq!(self.ask(who, "GET", &path, Value::Null).await.status, 404);
        assert_eq!(self.searched(who, words).await, Vec::<Value>::new());
    }
}

fn ids(copies: &[Value]) -> Vec<&str> {
    copies.iter().map(|copy| text(copy, "id")).collect()
}

#[tokio::test]
async fn a_book_in_two_libraries_is_one_card_that_follows_the_owners_order() {
    let (home, work, _, _kavita) = Home::with_two_copies().await;
    for path in LISTS {
        let shown = home.get(&home.ada, path).await.to_string();
        assert!(!shown.contains("unavailable"), "{path}: {shown}");
    }
    let books = home.get(&home.ada, "books").await;
    let cards = books["books"].as_array().unwrap();
    assert_eq!(cards.iter().filter(|book| book["title"] == KEY).count(), 1);
    let found = home.searched(&home.ada, "Iron").await;
    assert_eq!(found.iter().filter(|book| book["id"] == work.as_str()).count(), 1);
    let mut authors = Vec::new();
    for behind in ["key<>'north'", "key='north'"] {
        home.house
            .db
            .execute_batch(&format!(
                "DELETE FROM library_priority;
                 INSERT INTO library_priority(connection_id,rank) SELECT connection_id,{behind} FROM library_member;"
            ))
            .unwrap();
        let found = home.searched(&home.ada, "Iron").await;
        let card = found.iter().find(|book| book["id"] == work.as_str()).unwrap();
        authors.push(text(card, "author").to_owned());
    }
    assert_ne!(authors[0], authors[1], "each library tells its own author");
    assert_eq!(authors[1], "Ines Moor");
}

#[tokio::test]
async fn a_book_page_tells_every_copy_and_the_chosen_one_opens_from_then_on() {
    let (home, work, [theirs, own], _kavita) = Home::with_two_copies().await;
    let copies = home.copies(&home.ada, &work).await;
    assert_eq!(copies.len(), 2, "{copies:?}");
    assert!(copies.iter().all(|copy| copy["library"].is_string()), "{copies:?}");
    assert_eq!(
        copies.iter().find(|copy| copy["id"] == own.as_str()).unwrap()["format"],
        "epub"
    );

    let from_own = home.opens_copy(&home.ada, &work, &own).await;
    let from_theirs = home.opens_copy(&home.ada, &work, &theirs).await;
    assert_ne!(from_own, from_theirs);
    for (copy, edition) in [(&own, &from_own), (&theirs, &from_theirs), (&own, &from_own)] {
        home.house
            .db
            .execute("UPDATE reader_open_edition SET opened_at=opened_at-60", [])
            .unwrap();
        assert_eq!(&home.opens_copy(&home.ada, &work, copy).await, edition);
        assert_eq!(&home.opens(&home.ada, &work).await, edition, "plain Read stays on it");
        let copies = home.copies(&home.ada, &work).await;
        assert_eq!(ids(&copies)[0], copy, "the one Read opens comes first");
        assert!(copies.iter().all(|copy| copy["bytes"].as_i64() > Some(0)), "{copies:?}");
    }
    let nobodys = format!("books/{work}/prepare?copy=nobodys");
    assert_eq!(home.ask(&home.ada, "POST", &nobodys, json!({})).await.status, 404);
    assert_eq!(ids(&home.copies(&home.carl, &work).await), Vec::<&str>::new());
    let reply = home
        .ask(
            &home.carl,
            "POST",
            &format!("books/{work}/prepare?copy={theirs}"),
            json!({}),
        )
        .await;
    assert_eq!(
        reply.status, 404,
        "a copy in a library someone doesn't see: {}",
        reply.body
    );
}

#[tokio::test]
async fn a_copy_whose_library_is_gone_is_left_out_and_the_other_opens() {
    let (home, work, [theirs, own], _kavita) = Home::with_two_copies().await;
    let read = home.opens_copy(&home.ada, &work, &theirs).await;
    home.notes_on("ada", &work, &read);
    home.house
        .db
        .execute("UPDATE library_member SET enabled=0 WHERE key='north'", [])
        .unwrap();
    let detail = home.get(&home.ada, &format!("books/{work}/detail")).await;
    assert_eq!(
        (detail.get("copies"), detail.get("unavailable"), &detail["canRead"]),
        (None, None, &json!(true)),
        "one copy left to read is no choice"
    );
    assert_eq!(detail["notes"].as_array().unwrap().len(), 1, "{detail}");
    assert_ne!(home.opens(&home.ada, &work).await, read);
    let path = format!("books/{work}/prepare?copy={theirs}");
    assert_eq!(home.ask(&home.ada, "POST", &path, json!({})).await.status, 404);
    home.opens_copy(&home.ada, &work, &own).await;
}

#[tokio::test]
async fn a_library_that_doesnt_answer_moves_nobody_to_another_copy() {
    let (home, work, [theirs, own], kavita) = Home::with_two_copies().await;
    let read = home.opens_copy(&home.ada, &work, &theirs).await;
    drop(kavita);
    let path = format!("books/{work}/prepare");
    let reply = home.ask(&home.ada, "POST", &path, json!({})).await;
    assert!(
        reply.status == 503 || text(&reply.body, "editionId") == read,
        "today's words or the kept file of the same copy, never the other copy: {}",
        reply.body
    );
    let copies = home.copies(&home.ada, &work).await;
    assert_eq!(ids(&copies), [&theirs, &own], "both are still offered");
    assert_ne!(
        home.opens_copy(&home.ada, &work, &own).await,
        read,
        "the reader can choose the other"
    );
}

#[tokio::test]
async fn a_book_no_library_has_any_more_stays_with_its_notes_for_who_read_it() {
    let home = Home::new().await;
    let item = home
        .add(&home.ada, "tide.epub", &volume("Gone Tide", "Ines Moor", None, ""))
        .await;
    let book = text(&item["book"], "id").to_owned();
    let edition = home.opens(&home.ada, &book).await;
    home.notes_on("ada", &book, &edition);
    home.finished(&home.ada, &book).await;
    let road = home.add(&home.ada, "road.epub", &lantern()).await;
    let path = format!("{PATH}/{}", text(&item, "id"));
    assert_eq!(home.ask(&home.ada, "DELETE", &path, Value::Null).await.status, 204);

    let detail = home.get(&home.ada, &format!("books/{book}/detail")).await;
    assert_eq!(
        (&detail["unavailable"], &detail["canRead"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(detail["book"]["title"], "Gone Tide");
    assert_eq!(detail["notes"].as_array().unwrap().len(), 1, "{detail}");
    let found = home.searched(&home.ada, "tide").await;
    assert_eq!((found.len(), &found[0]["unavailable"]), (1, &json!(true)), "{found:?}");
    assert_eq!(home.remembers(&home.ada, &book).await, "Gone Tide");
    assert_eq!(home.searched(&home.ada, "harbour").await, Vec::<Value>::new());
    assert_eq!(home.titles(&home.ada).await, ["The Lantern Road"]);
    for path in ["series", "authors"] {
        let shown = home.get(&home.ada, path).await.to_string();
        assert!(
            !shown.contains("Gone Tide") && !shown.contains("Ines Moor"),
            "{path}: {shown}"
        );
    }
    let reply = home
        .ask(&home.ada, "POST", &format!("books/{book}/prepare"), json!({}))
        .await;
    assert_eq!(reply.status, 404, "{}", reply.body);

    home.knows_nothing_of(&home.carl, &book, "tide").await;
    assert_eq!(home.show(&home.ada, &road, "private").await.status, 200);
    home.permit("ada", true, true, Some(r#"["somewhere-else"]"#));
    home.knows_nothing_of(&home.ada, &book, "tide").await;
}

#[tokio::test]
async fn a_book_of_a_library_that_was_taken_out_is_found_by_its_author_and_comes_back_with_it() {
    let (home, _kavita) = Home::connected().await;
    linked::sync(&home.house, &[&home.ada]).await;
    let (_, book) = home.copy_of("Old Ledger", false);
    let edition = home.opens(&home.ada, &book).await;
    home.notes_on("ada", &book, &edition);
    home.finished(&home.ada, &book).await;
    let known = home.searched(&home.ada, "ledger").await;
    let author = text(&known[0], "author").to_owned();
    let served = |enabled: bool| {
        home.house
            .db
            .execute("UPDATE library_member SET enabled=? WHERE key='north'", [enabled])
            .unwrap();
    };
    served(false);
    home.add(&home.ada, "road.epub", &lantern()).await;
    let surname = author.split(' ').next_back().unwrap();
    let found = home.searched(&home.ada, surname).await;
    assert_eq!((found.len(), &found[0]["unavailable"]), (1, &json!(true)), "{found:?}");
    assert_eq!(home.titles(&home.ada).await, ["The Lantern Road"]);
    assert_eq!(home.remembers(&home.ada, &book).await, "Old Ledger");
    served(true);
    assert_eq!(home.searched(&home.ada, "ledger").await, known);
}
