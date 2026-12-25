use super::*;
use crate::api::adding::tidy;

impl Home {
    pub(super) async fn edit(&self, who: &str, item: &Value, field: &str, value: Value) -> Reply {
        let path = format!("{PATH}/{}/details/{field}", text(item, "id"));
        self.ask(who, "PUT", &path, json!({ "value": value })).await
    }

    pub(super) async fn remove(&self, who: &str, item: &Value) {
        let path = format!("{PATH}/{}", text(item, "id"));
        assert_eq!(self.ask(who, "DELETE", &path, Value::Null).await.status, 204);
    }
}

pub(super) fn field<'a>(details: &'a Value, name: &str) -> &'a Value {
    details["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["field"] == name)
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn an_edit_stays_on_top_and_can_be_taken_back() {
    let home = Home::new().await;
    let isbn = "<dc:identifier>urn:isbn:9780306406157</dc:identifier>";
    let bytes = volume("The Lantern Road", "Ellison, Mara", Some(("The River Gate", "3")), isbn);
    let item = home.add(&home.bea, "road.epub", &bytes).await;
    let details = home
        .get(&home.bea, &format!("{PATH}/{}/details", text(&item, "id")))
        .await;
    assert_eq!(
        field(&details, "title"),
        &json!({ "field": "title", "value": "The Lantern Road", "source": { "kind": "file" }, "editable": true })
    );
    assert_eq!(details["identifiers"][0]["value"], "9780306406157");

    let edited = home.edit(&home.bea, &item, "title", json!("The Lamp Road")).await;
    assert_eq!(edited.status, 200, "{}", edited.body);
    assert_eq!(
        field(&edited.body, "title")["source"],
        json!({ "kind": "person", "you": true })
    );
    assert_eq!(home.titles(&home.bea).await, ["The Lamp Road"]);
    let none = home.edit(&home.bea, &item, "number", Value::Null).await;
    assert_eq!(field(&none.body, "number").get("value"), Some(&Value::Null));
    for (name, value) in [("title", json!("")), ("number", json!("three")), ("shelf", json!("x"))] {
        assert_eq!(home.edit(&home.bea, &item, name, value).await.status, 422, "{name}");
    }

    let path = format!("{PATH}/{}/details", text(&item, "id"));
    let another =
        "UPDATE book_edit SET edited_by=(SELECT principal_id FROM reader_account WHERE principal_id<>edited_by)";
    home.house.db.execute(another, []).unwrap();
    let theirs = home.get(&home.bea, &path).await;
    assert_eq!(field(&theirs, "title")["source"], json!({ "kind": "person" }));

    let path = format!("{PATH}/{}/details/title", text(&item, "id"));
    let back = home.ask(&home.bea, "DELETE", &path, Value::Null).await;
    assert_eq!(field(&back.body, "title")["value"], "The Lantern Road");
    assert_eq!(home.titles(&home.bea).await, ["The Lantern Road"]);
}

#[tokio::test]
async fn a_shared_books_details_need_the_right_to_edit_them() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.show(&home.bea, &item, "everyone").await;
    home.permit("bea", true, false, None);
    let refused = home.edit(&home.bea, &item, "title", json!("Mine")).await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (403, &json!("permission_denied"))
    );
    let details = home
        .get(&home.bea, &format!("{PATH}/{}/details", text(&item, "id")))
        .await;
    assert_eq!(field(&details, "title")["editable"], json!(false));
}

#[tokio::test]
async fn a_removed_book_added_again_is_the_same_book() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.edit(&home.bea, &item, "title", json!("The Lamp Road")).await;
    home.remove(&home.bea, &item).await;
    assert_eq!(home.titles(&home.bea).await, Vec::<String>::new());
    assert_eq!(home.get(&home.bea, PATH).await["items"], json!([]));
    let again = home.add(&home.bea, "road.epub", &lantern()).await;
    assert_eq!(again["state"], "added", "{again}");
    assert_eq!(again["book"]["id"], item["book"]["id"]);
    assert_eq!(home.titles(&home.bea).await, ["The Lamp Road"]);
}

impl Home {
    async fn open(&self, who: &str, item: &Value) -> Value {
        let path = format!("books/{}/prepare", text(&item["book"], "id"));
        let opened = self.ask(who, "POST", &path, json!({})).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        opened.body
    }

    fn words(&self, words: &str) -> i64 {
        self.house.count(&format!(
            "SELECT count(*) FROM reading_resource WHERE text LIKE '%{words}%'"
        ))
    }

    fn leftovers(&self) -> Vec<std::path::PathBuf> {
        let dirs = &self.house.server.prepare.dirs;
        let digest = digest(&lantern());
        [dirs.converted(&digest), dirs.pages(&digest)].into()
    }

    fn leave_behind(&self) {
        let [converted, pages] = self.leftovers().try_into().unwrap();
        std::fs::create_dir_all(converted.parent().unwrap()).unwrap();
        std::fs::write(&converted, "converted").unwrap();
        std::fs::create_dir_all(pages.join("src")).unwrap();
        std::fs::write(pages.join("src/1.xhtml"), "page").unwrap();
    }

    pub(super) fn wall(&self) -> usize {
        let Ok(walls) = std::fs::read_dir(self.house.server.config.assets.join("showcase")) else {
            return 0;
        };
        walls
            .flat_map(|wall| std::fs::read_dir(wall.unwrap().path()).unwrap())
            .filter(|kept| {
                kept.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|kind| kind == "img")
            })
            .count()
    }

    async fn sees_the_cover(&self, path: &str) {
        assert_eq!(self.titles(&self.carl).await, ["The Lantern Road"]);
        let cover = self.ask(&self.carl, "GET", path, Value::Null).await;
        assert_eq!(cover.status, 200, "{}", cover.body);
    }

    fn uploads(&self) -> usize {
        std::fs::read_dir(self.house.server.places().adding).map_or(0, Iterator::count)
    }
}

#[tokio::test]
async fn a_removed_books_file_and_text_go_at_once_unless_someone_has_it() {
    let home = Home::new().await;
    let hers = home.add(&home.bea, "road.epub", &lantern()).await;
    let his = home.add(&home.carl, "road.epub", &lantern()).await;
    home.open(&home.bea, &hers).await;
    home.open(&home.carl, &his).await;
    home.leave_behind();
    home.remove(&home.bea, &hers).await;
    assert_eq!(home.originals(), 1, "carl still reads it");
    assert!(home.leftovers().iter().all(|left| left.exists()));
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
    home.open(&home.carl, &his).await;
    home.remove(&home.carl, &his).await;
    assert_eq!(home.originals(), 0);
    assert_eq!(home.words("lamp"), 0);
    assert!(!home.leftovers().iter().any(|left| left.exists()));
    assert_eq!(home.house.count("SELECT count(*) FROM added_leftover"), 0);
}

#[tokio::test]
async fn the_place_and_the_text_come_back_with_the_same_file() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let first = home.open(&home.bea, &item).await;
    let edition = text(&first, "editionId");
    let measure = "SELECT SUM(LENGTH(text)) FROM reading_resource";
    let (before, length) = (home.words("lamp"), home.house.count(measure));
    assert!(before > 0);
    home.house
        .db
        .execute(
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
             SELECT ?1,edition_id,href,7,1 FROM reading_resource WHERE edition_id=?2 AND text<>'' LIMIT 1",
            [&home.id("bea"), edition],
        )
        .unwrap();
    let book = text(&item["book"], "id").to_owned();
    home.house
        .db
        .execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                created_at,updated_at) VALUES('n1',?1,?2,?3,'one.xhtml',1,9,'the first note','mine',1,1)",
            [&home.id("bea"), &book, edition],
        )
        .unwrap();
    home.remove(&home.bea, &item).await;
    assert_eq!((home.originals(), home.words("lamp")), (0, 0));
    assert_eq!(home.house.count(measure), length, "places keep their measure");
    let again = home.add(&home.bea, "road.epub", &lantern()).await;
    let opened = home.open(&home.bea, &again).await;
    assert_eq!(opened["editionId"], first["editionId"]);
    assert_eq!(home.words("lamp"), before);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM reading_checkpoint WHERE utf16_offset=7"),
        1
    );
    assert!(home.house.count("SELECT count(*) FROM reading_block") > 0);
    let notes = home.get(&home.bea, &format!("books/{book}/notes")).await;
    assert_eq!(notes["notes"][0]["quote"], "the first note", "{notes}");
}

impl Home {
    fn also_in_a_library(&self, item: &Value, digest: &str, joined: bool) {
        let mut rows = vec![
            "INSERT INTO library_connection(id,base_url) VALUES('member-north','http://north.test')".to_owned(),
            "INSERT INTO library_series(id) VALUES('theirs')".to_owned(),
            "INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
             VALUES('theirs','theirs','member-north','10','0','origin',1)"
                .to_owned(),
            format!("INSERT INTO reading_edition VALUES('their-text','theirs','{digest}','wp-epub-text-1')"),
            "INSERT INTO reading_resource VALUES('their-text','one.xhtml','Their own lamp','x')".to_owned(),
            "INSERT INTO library_copy_edition VALUES('theirs','their-text')".to_owned(),
            format!("INSERT INTO offline_original VALUES('{digest}',5,1,NULL)"),
        ];
        if joined {
            let own = text(&item["book"], "id");
            rows.push(format!("INSERT INTO work_alias VALUES('{own}','theirs')"));
        }
        for row in rows {
            self.house
                .db
                .execute(&row, [])
                .unwrap_or_else(|why| panic!("{why}: {row}"));
        }
        let file = self.house.server.places().originals.join(format!("{digest}.epub"));
        std::fs::write(file, "theirs").unwrap();
    }

    fn has_original(&self, digest: &str) -> bool {
        let folder = self.house.server.places().originals;
        folder.join(format!("{digest}.epub")).exists()
    }
}

#[tokio::test]
async fn a_removed_file_of_a_book_a_library_also_has_goes_and_theirs_stays() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.open(&home.bea, &item).await;
    let theirs = digest(b"another file of the same book");
    home.also_in_a_library(&item, &theirs, true);
    assert_eq!(home.words("lamp"), 2);
    home.remove(&home.bea, &item).await;
    assert!(!home.has_original(&digest(&lantern())), "hers is gone");
    assert!(home.has_original(&theirs), "theirs stays");
    assert_eq!((home.words("lamp"), home.words("Their own lamp")), (1, 1));
    let evicted = "SELECT count(*) FROM offline_original WHERE evicted_at IS NOT NULL";
    assert_eq!(home.house.count(evicted), 1);
    assert_eq!(home.house.count("SELECT count(*) FROM added_leftover"), 0);
}

#[tokio::test]
async fn the_very_file_a_library_also_has_stays_with_its_text() {
    for joined in [true, false] {
        let home = Home::new().await;
        let item = home.add(&home.bea, "road.epub", &lantern()).await;
        home.also_in_a_library(&item, &digest(&lantern()), joined);
        home.remove(&home.bea, &item).await;
        assert!(home.has_original(&digest(&lantern())), "joined: {joined}");
        assert_eq!(home.words("Their own lamp"), 1, "joined: {joined}");
        assert_eq!(home.titles(&home.bea).await, Vec::<String>::new());
    }
}

#[tokio::test]
async fn nobody_without_the_book_opens_its_xray() {
    let home = Home::new().await;
    home.add(&home.ada, "gate.epub", &volume("The Gate", "Ines Moor", None, ""))
        .await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.open(&home.bea, &item).await;
    let path = format!("books/{}/xray?scope=book", text(&item["book"], "id"));
    let xray = |who: &str| {
        let who = who.to_owned();
        let (home, path) = (&home, &path);
        async move { home.ask(&who, "GET", path, Value::Null).await.status }
    };
    assert_eq!((xray(&home.bea).await, xray(&home.carl).await), (200, 404));
    home.remove(&home.bea, &item).await;
    assert_eq!((xray(&home.bea).await, xray(&home.carl).await), (404, 404));
    home.permit("bea", true, true, None);
    let again = home.add(&home.bea, "road.epub", &lantern()).await;
    home.show(&home.bea, &again, "everyone").await;
    home.titles(&home.carl).await;
    assert_eq!(xray(&home.carl).await, 200);
    home.remove(&home.bea, &again).await;
    for who in [&home.bea, &home.carl, &home.ada] {
        assert_eq!(xray(who).await, 404);
    }
}

#[tokio::test]
async fn an_interrupted_removal_is_finished_later() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.open(&home.bea, &item).await;
    home.leave_behind();
    let file = home
        .house
        .server
        .places()
        .originals
        .join(format!("{}.epub", digest(&lantern())));
    let bytes = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    home.remove(&home.bea, &item).await;
    assert_eq!(home.house.count("SELECT count(*) FROM added_leftover"), 1);
    assert!(home.words("lamp") > 0, "one step, all or nothing");
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, bytes).unwrap();
    tidy(&home.house.server).await;
    assert_eq!((home.originals(), home.words("lamp")), (0, 0));
    assert_eq!(home.house.count("SELECT count(*) FROM added_leftover"), 0);
}

#[tokio::test]
async fn a_file_that_came_back_while_its_book_was_removed_goes_too() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.open(&home.bea, &item).await;
    home.remove(&home.bea, &item).await;
    let file = home
        .house
        .server
        .places()
        .originals
        .join(format!("{}.epub", digest(&lantern())));
    std::fs::write(&file, lantern()).unwrap();
    home.house
        .db
        .execute("UPDATE offline_original SET evicted_at=NULL", [])
        .unwrap();
    tidy(&home.house.server).await;
    assert_eq!(home.originals(), 0);
}

#[tokio::test]
async fn a_stopped_or_refused_upload_leaves_nothing() {
    let home = Home::new().await;
    let open = home.announce(&home.bea, "road.epub", &lantern()).await.body;
    home.part(&home.bea, text(&open, "id"), 0, &lantern()[..100]).await;
    assert_eq!(home.uploads(), 1);
    home.remove(&home.bea, &open).await;
    assert_eq!(home.uploads(), 0);
    let refused = home.add(&home.bea, "noise.epub", b"not a book at all").await;
    assert_eq!(refused["state"], "failed", "{refused}");
    assert_eq!((home.uploads(), home.originals()), (0, 0));
}

#[tokio::test]
async fn a_private_or_removed_cover_is_not_on_the_sign_in_page() {
    let home = Home::new().await;
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO server_setting(name,value) VALUES('sign_in_covers','true')",
            [],
        )
        .unwrap();
    let bytes = book::illustrated("<dc:title>The Lantern Road</dc:title>", "The lamp is lit at dusk.");
    let item = home.add(&home.bea, "road.epub", &bytes).await;
    let path = format!("books/{}/cover", text(&item["book"], "id"));
    let shown = home.ask(&home.bea, "GET", &path, Value::Null).await.status;
    assert_eq!((shown, home.wall()), (200, 0));
    home.show(&home.bea, &item, "everyone").await;
    home.sees_the_cover(&path).await;
    assert_eq!(home.wall(), 1);
    home.show(&home.bea, &item, "private").await;
    assert_eq!(home.wall(), 0);
    home.show(&home.bea, &item, "everyone").await;
    home.sees_the_cover(&path).await;
    assert_eq!(home.wall(), 1);
    home.remove(&home.bea, &item).await;
    assert_eq!(home.wall(), 0);
}

#[tokio::test]
async fn nobody_is_told_about_the_book_they_added() {
    let home = Home::new().await;
    home.add(&home.ada, "gate.epub", &volume("The Gate", "Ines Moor", None, ""))
        .await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    for who in [&home.ada, &home.bea, &home.carl] {
        let news = home.get(who, "me/inbox").await.to_string();
        assert!(!news.contains("The Lantern Road"), "it is private: {news}");
    }
    home.show(&home.bea, &item, "everyone").await;
    let own = home.get(&home.bea, "me/inbox").await;
    assert!(!own.to_string().contains("The Lantern Road"), "{own}");
    let told = home.get(&home.carl, "me/inbox").await;
    assert!(told.to_string().contains("The Lantern Road"), "{told}");
}

#[tokio::test]
async fn added_files_never_make_room_for_the_offline_cache() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let prepared = format!("books/{}/prepare", text(&item["book"], "id"));
    home.ask(&home.bea, "POST", &prepared, json!({})).await;
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,9000000000000,0,NULL)",
            [digest(&lantern())],
        )
        .unwrap();
    crate::api::prepare::evict(&home.house.server, None).await;
    assert_eq!(home.originals(), 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM offline_original WHERE evicted_at IS NOT NULL"),
        0
    );
}

#[tokio::test]
async fn erasing_ones_records_takes_the_private_books_and_leaves_the_shared_ones() {
    let home = Home::new().await;
    let shared = home.add(&home.bea, "road.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    let diary = volume("A Diary", "Bea", None, "");
    let own = home.add(&home.bea, "diary.epub", &diary).await;
    home.ask(
        &home.bea,
        "POST",
        &format!("books/{}/prepare", text(&own["book"], "id")),
        json!({}),
    )
    .await;
    home.announce(&home.bea, "open.epub", b"0123").await;
    let gone = home.ask(&home.bea, "DELETE", "me", json!({})).await;
    assert!(matches!(gone.status, 200 | 204), "{} {}", gone.status, gone.body);
    assert_eq!(home.originals(), 1);
    assert_eq!(home.house.count("SELECT count(*) FROM added_book"), 0);
    assert_eq!(home.house.count("SELECT count(*) FROM added_library WHERE shared=0"), 0);
    assert_eq!(home.house.count("SELECT count(*) FROM folder_entry"), 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM catalog_book WHERE title='A Diary'"),
        0
    );
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM reading_resource WHERE text LIKE '%Diary%'"),
        0
    );
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
}

#[tokio::test]
async fn a_name_is_shown_the_way_it_is_said_and_the_other_one_sorts() {
    let home = Home::new().await;
    let named = |creators: &str| {
        let metadata = format!("<dc:title>The Lantern Road</dc:title>{creators}");
        book::epub(&metadata, "The lamp is lit at dusk.")
    };
    let marked =
        r#"<dc:creator xmlns:opf="http://www.idpf.org/2007/opf" opf:file-as="Reed, Tom">Tom Reed</dc:creator>"#;
    let refined = r##"<dc:creator id="a">Reed, Tom</dc:creator><meta refines="#a" property="file-as">Tom Reed</meta>"##;
    for (creators, wanted) in [
        ("<dc:creator>Linden, Mae</dc:creator>", "Mae Linden"),
        (marked, "Tom Reed"),
        (refined, "Tom Reed"),
        ("<dc:creator>King, Jr.</dc:creator>", "King, Jr."),
    ] {
        let item = home.add(&home.bea, "road.epub", &named(creators)).await;
        assert_eq!(item["book"]["authors"], json!([wanted]), "{creators}");
        home.remove(&home.bea, &item).await;
    }
}
