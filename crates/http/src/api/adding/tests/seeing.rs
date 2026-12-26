use super::*;

const LISTS: [&str; 7] = [
    "books",
    "series",
    "authors",
    "search?query=Lantern",
    "search?query=Ellison",
    "search?query=River",
    "me/libraries",
];

impl Home {
    pub(super) async fn sees(&self, who: &str, more: &[String]) -> Vec<(String, u16, Value)> {
        let mut seen = Vec::new();
        for path in LISTS.iter().map(|path| (*path).to_owned()).chain(more.iter().cloned()) {
            let reply = self.ask(who, "GET", &path, Value::Null).await;
            seen.push((path, reply.status, reply.body));
        }
        seen
    }

    pub(super) async fn reads(&self, book: &str) {
        let path = format!("books/{book}/prepare");
        let mut edition = Value::Null;
        for _ in 0..200 {
            let reply = self.ask(&self.bea, "POST", &path, json!({})).await;
            if reply.status == 200 {
                edition = reply.body["editionId"].clone();
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let (bea, edition) = (self.id("bea"), edition.as_str().unwrap().to_owned());
        self.house
            .db
            .execute(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
                 VALUES(?,?,'one.xhtml',40,3)",
                [&bea, &edition],
            )
            .unwrap();
        self.house
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                    created_at,updated_at) VALUES('n1',?1,?2,?3,'one.xhtml',1,9,'lamp','mine',1,1)",
                [&bea, book, &edition],
            )
            .unwrap();
    }

    async fn kept(&self, book: &str) -> [Value; 3] {
        let mut detail = self.get(&self.bea, &format!("books/{book}/detail")).await;
        detail["book"]["library"].take();
        [
            self.get(&self.bea, &format!("books/{book}")).await,
            self.get(&self.bea, &format!("books/{book}/notes")).await,
            detail["book"].take(),
        ]
    }

    pub(super) async fn hides(&self, who: &str, item: &Value) {
        let (id, book) = (text(item, "id"), text(&item["book"], "id"));
        let asked = ["", "/detail", "/cover", "/notes"].map(|path| format!("books/{book}{path}"));
        let own = ["", "/details"].map(|path| format!("{PATH}/{id}{path}"));
        for path in asked.iter().chain(&own) {
            let reply = self.ask(who, "GET", path, Value::Null).await;
            assert_eq!(reply.status, 404, "{path}: {}", reply.body);
        }
        let opened = self.ask(who, "POST", &format!("books/{book}/prepare"), json!({})).await;
        assert_eq!(opened.status, 404, "{}", opened.body);
        assert_eq!(self.show(who, item, "everyone").await.status, 404);
    }

    async fn first(&self, who: &str, list: &str) -> String {
        let found = self.get(who, list).await;
        text(&found[list][0], "id").replace('/', "%2F")
    }
}

#[tokio::test]
async fn a_private_book_changes_nothing_for_anyone_else() {
    let home = Home::new().await;
    let isbn = "<dc:identifier>urn:isbn:9780306406157</dc:identifier>";
    let one = volume("The Gate", "Mara Ellison", Some(("The River Gate", "1")), "");
    let three = volume("The Lantern Road", "Mara Ellison", Some(("The River Gate", "3")), isbn);
    home.add(&home.ada, "one.epub", &one).await;
    let shared = home.add(&home.ada, "three.epub", &three).await;
    assert_eq!(shared["audience"], "everyone");
    let more = [
        format!("series/{}", home.first(&home.carl, "series").await),
        format!("authors/{}", home.first(&home.carl, "authors").await),
        format!("books/{}", text(&shared["book"], "id")),
        format!("books/{}/detail", text(&shared["book"], "id")),
    ];
    let (carl, ada) = (home.sees(&home.carl, &more).await, home.sees(&home.ada, &more).await);

    let hers = volume("The Lantern Road", "Ellison, Mara", Some(("The River Gate", "3")), isbn);
    let two = volume("The Lantern Bridge", "Mara Ellison", Some(("The River Gate", "2")), "");
    let private = [
        home.add(&home.bea, "annotated.epub", &hers).await,
        home.add(&home.bea, "two.epub", &two).await,
    ];
    assert_eq!(home.titles(&home.bea).await.len(), 3);
    assert_eq!(
        private[0]["book"]["id"], shared["book"]["id"],
        "for its owner it is another file of the same book"
    );
    assert_eq!(home.sees(&home.carl, &more).await, carl);
    assert_eq!(home.sees(&home.ada, &more).await, ada);

    for who in [&home.carl, &home.ada] {
        home.hides(who, &private[1]).await;
        let own = format!("{PATH}/{}", text(&private[0], "id"));
        assert_eq!(home.ask(who, "GET", &own, Value::Null).await.status, 404);
    }

    let known = json!({ "key": "carl-00001", "name": "b.epub", "bytes": two.len(), "sha256": digest(&two) });
    let told = home.ask(&home.carl, "POST", PATH, known).await;
    assert_eq!(told.body["state"], "uploading", "nothing says that someone else has it");
    let own = home.add(&home.carl, "b.epub", &two).await;
    assert_eq!(own["state"], "added");
    assert_ne!(own["book"]["id"], private[1]["book"]["id"]);
    assert_eq!(home.originals(), 4, "one file is kept once");
}

#[tokio::test]
async fn sharing_and_taking_back_keep_the_book_and_its_place() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let book = text(&item["book"], "id").to_owned();
    home.reads(&book).await;
    let mine = home.kept(&book).await;
    assert_eq!(mine[1]["notes"].as_array().unwrap().len(), 1, "{}", mine[1]);

    home.permit("bea", true, false, None);
    let refused = home.show(&home.bea, &item, "everyone").await;
    assert_eq!((refused.status, &refused.body["code"]), (403, &json!("sharing_denied")));
    home.permit("bea", true, true, None);
    let shared = home.show(&home.bea, &item, "everyone").await;
    assert_eq!(
        (shared.status, &shared.body["audience"]),
        (200, &json!("everyone")),
        "{}",
        shared.body
    );
    assert_eq!(text(&shared.body["book"], "id"), book);
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
    let theirs = home.ask(&home.carl, "GET", &format!("books/{book}"), Value::Null).await;
    assert_eq!(theirs.status, 200);

    assert_eq!(home.kept(&book).await[1..], mine[1..]);
    let back = home.show(&home.bea, &item, "private").await;
    assert_eq!((back.status, text(&back.body["book"], "id")), (200, book.as_str()));
    assert_eq!(home.titles(&home.carl).await, Vec::<String>::new());
    let theirs = home.ask(&home.carl, "GET", &format!("books/{book}"), Value::Null).await;
    assert_eq!(theirs.status, 404);
    assert_eq!(home.kept(&book).await, mine);
    assert_eq!(home.titles(&home.bea).await, ["The Lantern Road"]);
}

#[tokio::test]
async fn sharing_what_everyone_has_already_is_said() {
    let home = Home::new().await;
    let own = home.add(&home.bea, "road.epub", &lantern()).await;
    let everyones = home.add(&home.ada, "road.epub", &lantern()).await;
    assert_eq!((&own["state"], &everyones["state"]), (&json!("added"), &json!("added")));
    let refused = home.show(&home.bea, &own, "everyone").await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (409, &json!("book_already_shared"))
    );
    let third = home.add(&home.carl, "road.epub", &lantern()).await;
    assert_eq!(
        (&third["state"], &third["book"]["id"]),
        (&json!("already_there"), &everyones["book"]["id"])
    );
    let back = home.show(&home.ada, &everyones, "private").await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert_eq!(
        home.get(&home.carl, PATH).await["items"],
        json!([]),
        "it is no longer theirs to see"
    );
}

#[tokio::test]
async fn a_restricted_reader_keeps_their_own_books_and_cannot_share_into_what_they_do_not_see() {
    let home = Home::new().await;
    home.add(&home.ada, "gate.epub", &volume("The Gate", "Mara Ellison", None, ""))
        .await;
    home.permit("carl", true, true, Some(r#"["somewhere-else"]"#));
    let own = home.add(&home.carl, "road.epub", &lantern()).await;
    assert_eq!((&own["state"], &own["mayShare"]), (&json!("added"), &json!(false)));
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
    let refused = home.show(&home.carl, &own, "everyone").await;
    assert_eq!((refused.status, &refused.body["code"]), (403, &json!("sharing_denied")));
}

#[tokio::test]
async fn the_admin_page_never_names_a_private_library() {
    let home = Home::new().await;
    home.add(&home.bea, "road.epub", &lantern()).await;
    let libraries = home.ask(&home.house.owner, "GET", "admin/libraries", Value::Null).await;
    assert_eq!(libraries.status, 200, "{}", libraries.body);
    assert_eq!(libraries.body["libraries"], json!([]));
    home.add(&home.ada, "gate.epub", &volume("The Gate", "Mara Ellison", None, ""))
        .await;
    let libraries = home.get(&home.house.owner, "admin/libraries").await;
    let shown = libraries["libraries"].as_array().unwrap();
    assert_eq!((shown.len(), text(&shown[0], "name")), (1, "Added books"));
}

#[tokio::test]
async fn a_private_books_picture_is_refused_at_every_size_as_it_is_whole() {
    let home = Home::new().await;
    home.add(&home.ada, "shared.epub", &lantern()).await;
    let item = home
        .add(
            &home.bea,
            "lit.epub",
            &book::illustrated("<dc:title>Lit</dc:title>", "A lamp."),
        )
        .await;
    let id = text(&item["book"], "id");
    home.reads(id).await;
    let edition: String = home
        .house
        .db
        .query_row("SELECT edition_id FROM reader_note WHERE id='n1'", [], |r| r.get(0))
        .unwrap();
    let whole = format!("editions/{edition}/image?path=cover.gif");
    let sized = [480, 720, 1080, 1440, 2160].map(|width| format!("{whole}&width={width}"));
    for path in std::iter::once(&whole).chain(&sized) {
        let hers = home.ask(&home.bea, "GET", path, Value::Null).await;
        assert_eq!(hers.status, 200, "{path}: {}", hers.body);
    }
    for who in [&home.carl, &home.ada] {
        let online = home.ask(who, "GET", &whole, Value::Null).await;
        assert_eq!((online.status, text(&online.body, "code")), (404, "book_not_found"));
        for path in &sized {
            let refused = home.ask(who, "GET", path, Value::Null).await;
            assert_eq!((refused.status, &refused.body), (online.status, &online.body), "{path}");
        }
    }
}
