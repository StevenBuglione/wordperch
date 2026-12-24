use super::keeping::field;
use super::*;

const ISBN: &str = "<dc:identifier>urn:isbn:9780306406157</dc:identifier>";

fn gate(title: &str, author: &str, number: &str) -> Vec<u8> {
    volume(title, author, Some(("The River Gate", number)), "")
}

impl Home {
    async fn item(&self, who: &str, item: &Value) -> Value {
        self.get(who, &format!("{PATH}/{}", text(item, "id"))).await
    }

    async fn answer(&self, who: &str, item: &Value, body: Value) -> Reply {
        self.ask(who, "PUT", &format!("{PATH}/{}/answer", text(item, "id")), body)
            .await
    }

    async fn undo(&self, who: &str, item: &Value) -> Reply {
        let path = format!("{PATH}/{}/undo", text(item, "id"));
        self.ask(who, "POST", &path, Value::Null).await
    }

    async fn authors(&self, who: &str, item: &Value) -> Value {
        let details = self.get(who, &format!("{PATH}/{}/details", text(item, "id"))).await;
        field(&details, "authors").clone()
    }

    pub(super) async fn quotes(&self, who: &str, book: &str) -> usize {
        let notes = self.get(who, &format!("books/{book}/notes")).await;
        notes["notes"].as_array().unwrap().len()
    }

    async fn open_reader(&self, edition: &str) -> Value {
        let page = format!("editions/{edition}/markup?href=one.xhtml");
        self.get(&self.bea, &page).await;
        self.get(&self.bea, &format!("editions/{edition}/progress")).await
    }

    async fn news(&self, who: &str) -> String {
        self.get(who, "me/inbox").await.to_string()
    }
}

fn refused(reply: &Reply) -> (u16, &str) {
    (reply.status, text(&reply.body, "code"))
}

async fn with_two_shared() -> Home {
    let home = Home::new().await;
    home.add(&home.ada, "one.epub", &gate("The Salt Door", "Mara Ellison", "1"))
        .await;
    home.add(&home.ada, "two.epub", &gate("The Paper Lamp", "Mara Ellison", "2"))
        .await;
    home
}

#[tokio::test]
async fn a_private_book_is_placed_in_a_shared_series_for_its_owner_only() {
    let home = with_two_shared().await;
    let series = home.get(&home.carl, "series").await["series"][0].clone();
    let more = [format!("series/{}", text(&series, "id").replace('/', "%2F"))];
    let (carl, ada) = (home.sees(&home.carl, &more).await, home.sees(&home.ada, &more).await);

    let item = home
        .add(&home.bea, "four.epub", &gate("The Lantern Road", "Ellison, Mara", "4"))
        .await;
    assert_eq!(
        item["fitted"],
        json!({
            "changes": [
                { "kind": "author", "from": "Ellison, Mara", "to": "Mara Ellison" },
                { "kind": "series", "series": { "id": series["id"], "name": "The River Gate" }, "number": 4.0 },
            ],
            "missing": [3], "double": [], "undo": true,
        }),
        "{item}"
    );
    assert_eq!(item["question"], Value::Null);
    assert_eq!(item["book"]["series"]["id"], series["id"]);
    assert_eq!(
        home.authors(&home.bea, &item).await,
        json!({ "field": "authors", "value": ["Mara Ellison"], "source": { "kind": "library" }, "editable": true })
    );
    assert_eq!(home.sees(&home.carl, &more).await, carl);
    assert_eq!(home.sees(&home.ada, &more).await, ada);
    home.hides(&home.ada, &item).await;
}

#[tokio::test]
async fn undo_takes_back_the_whole_placement_and_it_is_not_made_again() {
    let mut home = with_two_shared().await;
    let item = home
        .add(&home.bea, "four.epub", &gate("The Lantern Road", "Ellison, Mara", "4"))
        .await;
    assert!(item["fitted"].is_object(), "{item}");
    let back = home.undo(&home.bea, &item).await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert_eq!(
        (&back.body["fitted"], &back.body["question"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(back.body["book"]["id"], item["book"]["id"]);
    assert_eq!(home.authors(&home.bea, &item).await["value"], json!(["Ellison, Mara"]));
    assert_eq!(refused(&home.undo(&home.bea, &item).await), (409, "nothing_to_undo"));
    home.restarts();
    let edited = home.edit(&home.bea, &item, "title", json!("The Lamp Road")).await;
    assert_eq!(edited.status, 200, "{}", edited.body);
    assert_eq!(home.item(&home.bea, &item).await["fitted"], Value::Null);
}

#[tokio::test]
async fn an_unsure_book_is_asked_about_once_and_can_be_read_meanwhile() {
    let home = with_two_shared().await;
    let none = home
        .add(&home.bea, "a.epub", &volume("A Quiet Field", "M. Ellison", None, ""))
        .await;
    assert_eq!((&none["state"], &none["fitted"]), (&json!("added"), &Value::Null));
    let question = &none["question"];
    assert_eq!(
        (&question["about"], &question["subject"]),
        (&json!("author"), &json!("M. Ellison"))
    );
    assert_eq!(question["candidates"][0]["name"], "Mara Ellison");
    let asked = text(question, "id");

    let stale = home.answer(&home.bea, &none, json!({ "question": "another" })).await;
    assert_eq!(refused(&stale), (409, "question_changed"));
    let unknown = json!({ "question": asked, "candidate": "Somebody Else" });
    assert_eq!(
        refused(&home.answer(&home.bea, &none, unknown).await),
        (422, "invalid_answer")
    );
    let someone_elses = home.answer(&home.carl, &none, json!({ "question": asked })).await;
    assert_eq!(someone_elses.status, 404);

    let left = home
        .answer(&home.bea, &none, json!({ "question": asked, "candidate": null }))
        .await;
    assert_eq!(left.status, 200, "{}", left.body);
    assert_eq!(
        (&left.body["question"], &left.body["fitted"]),
        (&Value::Null, &Value::Null)
    );
    home.edit(&home.bea, &none, "title", json!("A Loud Field")).await;
    assert_eq!(
        home.item(&home.bea, &none).await["question"],
        Value::Null,
        "one question, ever"
    );
}

#[tokio::test]
async fn an_answer_places_the_book() {
    let home = with_two_shared().await;
    let item = home
        .add(&home.bea, "b.epub", &volume("A Long Winter", "M. Ellison", None, ""))
        .await;
    let answer = json!({
        "question": item["question"]["id"],
        "candidate": item["question"]["candidates"][0]["id"],
    });
    let placed = home.answer(&home.bea, &item, answer).await;
    assert_eq!(placed.status, 200, "{}", placed.body);
    assert_eq!(placed.body["question"], Value::Null);
    assert_eq!(placed.body["fitted"]["changes"][0]["to"], "Mara Ellison");
    assert_eq!(home.authors(&home.bea, &item).await["value"], json!(["Mara Ellison"]));

    let other = home
        .add(
            &home.bea,
            "c.epub",
            &volume("Another Lamp", "Ines Moor", Some(("Salt", "1")), ""),
        )
        .await;
    assert_eq!((&other["fitted"], &other["question"]), (&Value::Null, &Value::Null));
}

#[tokio::test]
async fn joining_an_edition_and_undoing_it_keep_notes_and_both_names() {
    let home = Home::new().await;
    let hers = volume("The Lantern Road", "Mara Ellison", None, ISBN);
    let item = home.add(&home.bea, "hers.epub", &hers).await;
    let own = text(&item["book"], "id").to_owned();
    home.reads(&own).await;
    assert_eq!(home.quotes(&home.bea, &own).await, 1);
    let prepared = home
        .ask(&home.bea, "POST", &format!("books/{own}/prepare"), json!({}))
        .await;
    let edition = text(&prepared.body, "editionId").to_owned();
    let place = home.open_reader(&edition).await;
    assert!(place.to_string().contains("40"), "{place}");
    let shared = home
        .add(
            &home.ada,
            "shared.epub",
            &volume("The Lantern Road", "Mara Ellison", None, &format!("{ISBN} ")),
        )
        .await;
    let first = text(&shared["book"], "id").to_owned();
    assert_ne!(own, first);

    home.edit(&home.bea, &item, "title", json!("The Lantern Road")).await;
    let joined = home.item(&home.bea, &item).await;
    assert_eq!(joined["book"]["id"], first, "{joined}");
    assert_eq!(joined["fitted"]["changes"][0]["of"]["id"], first);
    for name in [&own, &first] {
        assert_eq!(
            home.get(&home.bea, &format!("books/{name}")).await["title"],
            "The Lantern Road"
        );
        assert_eq!(home.quotes(&home.bea, name).await, 1, "{name}");
        assert_eq!(home.quotes(&home.ada, name).await, 0, "{name}");
    }

    assert_eq!(home.open_reader(&edition).await, place, "an open reader goes on");

    let back = home.undo(&home.bea, &item).await;
    assert_eq!(home.open_reader(&edition).await, place);
    assert_eq!(back.body["book"]["id"], own, "{}", back.body);
    assert_eq!(home.quotes(&home.bea, &own).await, 1);
    assert_eq!(home.get(&home.bea, &format!("books/{own}")).await["id"], own);
    home.hides(&home.ada, &back.body).await;
}

#[tokio::test]
async fn sharing_places_the_book_again_for_everyone() {
    let home = Home::new().await;
    home.permit("bea", true, true, None);
    home.add(&home.bea, "one.epub", &gate("The Salt Door", "Mara Ellison", "1"))
        .await;
    let item = home
        .add(
            &home.bea,
            "four.epub",
            &volume("A Quiet Field", "Ellison, Mara", None, ""),
        )
        .await;
    assert_eq!(item["fitted"]["changes"][0]["to"], "Mara Ellison", "{item}");
    let shared = home.show(&home.bea, &item, "everyone").await;
    assert_eq!(shared.status, 200, "{}", shared.body);
    assert_eq!(
        shared.body["fitted"],
        Value::Null,
        "what only she sees no longer spells the author for everyone"
    );
    let seen = home.get(&home.carl, "authors").await.to_string();
    assert!(!seen.contains("Mara Ellison"), "{seen}");
}

#[tokio::test]
async fn an_admin_can_remove_what_someone_shared_but_never_sees_a_private_book() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let path = format!("admin/shared-books/{}", text(&item["book"], "id"));
    for method in ["GET", "DELETE"] {
        assert_eq!(
            home.ask(&home.house.owner, method, &path, Value::Null).await.status,
            404
        );
    }
    home.permit("bea", true, true, None);
    let shared = home.show(&home.bea, &item, "everyone").await;
    assert_eq!(shared.status, 200, "{}", shared.body);
    assert_eq!(home.ask(&home.carl, "DELETE", &path, Value::Null).await.status, 403);
    let shown = home.get(&home.house.owner, &path).await;
    assert_eq!(
        (&shown["title"], &shown["by"], &shown["stays"]),
        (&json!("The Lantern Road"), &json!("bea"), &json!(false)),
        "{shown}"
    );
    let removed = home.ask(&home.house.owner, "DELETE", &path, Value::Null).await;
    assert_eq!(removed.status, 204, "{}", removed.body);
    for who in [&home.bea, &home.carl] {
        assert_eq!(home.titles(who).await, Vec::<String>::new());
    }
    assert_eq!(home.get(&home.bea, PATH).await["items"], json!([]));
    assert_eq!(home.originals(), 0);
}

#[tokio::test]
async fn nobody_is_told_about_their_own_or_a_private_book() {
    let home = Home::new().await;
    home.add(&home.ada, "gate.epub", &volume("The Gate", "Ines Moor", None, ""))
        .await;
    assert!(!home.news(&home.ada).await.contains("The Gate"));
    assert!(home.news(&home.carl).await.contains("The Gate"));
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    for who in [&home.ada, &home.bea, &home.carl] {
        assert!(!home.news(who).await.contains("Lantern"));
    }
    home.permit("bea", true, true, None);
    home.show(&home.bea, &item, "everyone").await;
    assert!(!home.news(&home.bea).await.contains("Lantern"));
    assert!(home.news(&home.carl).await.contains("Lantern"));
}
