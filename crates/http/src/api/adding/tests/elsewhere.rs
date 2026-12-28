use super::covers::{drawn, draws, illustrated};
use super::fitting::with_two_shared;
use super::*;

impl Home {
    pub(super) fn mark(&self, name: &str) -> String {
        let live = &self.house.server.live;
        live.mark(&live.reader(&self.id(name)))
    }

    async fn hears(&self, name: &str, before: &str) {
        for _ in 0..200 {
            if self.mark(name) != before {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("nothing was told after {before}");
    }
}

#[tokio::test]
async fn a_private_book_is_told_to_its_owner_alone() {
    let home = Home::new().await;
    let [bea, carl] = ["bea", "carl"].map(|name| home.mark(name));
    let bytes = lantern();
    let announced = home.announce(&home.bea, "road.epub", &bytes).await;
    let id = text(&announced.body, "id");
    home.part(&home.bea, id, 0, &bytes).await;
    home.settled(&home.bea, id).await;
    home.hears("bea", &bea).await;
    let removed = home
        .ask(&home.bea, "DELETE", &format!("{PATH}/{id}"), Value::Null)
        .await;
    assert_eq!(removed.status, 204, "{}", removed.body);
    assert_eq!(home.mark("carl"), carl);
}

#[tokio::test]
async fn a_shared_book_is_told_to_everyone_when_it_comes_and_when_it_goes() {
    let home = Home::new().await;
    home.permit("bea", true, true, None);
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let mut before = home.mark("carl");
    for (audience, seen) in [("everyone", 1), ("private", 0), ("everyone", 1)] {
        let shown = home.show(&home.bea, &item, audience).await;
        assert_eq!(shown.status, 200, "{}", shown.body);
        let now = home.mark("carl");
        assert_ne!(now, before, "{audience}");
        assert_eq!(home.titles(&home.carl).await.len(), seen, "{audience}");
        assert_eq!(home.show(&home.bea, &item, audience).await.status, 200);
        assert_eq!(home.mark("carl"), now, "it was {audience} already");
        before = now;
    }
    let path = format!("admin/shared-books/{}", text(&item["book"], "id"));
    let removed = home.ask(&home.house.owner, "DELETE", &path, Value::Null).await;
    assert_eq!(removed.status, 204, "{}", removed.body);
    assert_ne!(home.mark("carl"), before);
    assert_eq!(home.titles(&home.carl).await, Vec::<String>::new());
}

#[tokio::test]
async fn changed_permissions_are_told_to_that_reader_alone() {
    let home = Home::new().await;
    let [bea, carl] = ["bea", "carl"].map(|name| home.mark(name));
    let path = format!("admin/readers/{}/permissions", home.id("bea"));
    let changed = home
        .ask(&home.house.owner, "PUT", &path, json!({ "libraries": [] }))
        .await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert_ne!(home.mark("bea"), bea);
    assert_eq!(home.mark("carl"), carl);
}

#[tokio::test]
async fn a_linked_library_is_told_only_when_it_has_changed() {
    let (home, kavita) = Home::of_two_readers().await;
    let before = [home.mark("ada"), home.mark("bea")];
    home.syncs().await;
    assert_eq!([home.mark("ada"), home.mark("bea")], before);
    kavita.rearrange(|library| {
        let lantern = library.iter_mut().find(|series| series.name == "The Lantern").unwrap();
        lantern.revision = "r2";
    });
    home.syncs().await;
    home.hears("ada", &before[0]).await;
    home.hears("bea", &before[1]).await;
}

#[tokio::test]
async fn a_corrected_title_or_cover_is_told_to_everyone_who_may_see_the_book() {
    let drawing = draws(Home::new().await);
    let home = &drawing.home;
    home.permit("bea", true, true, None);
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id").to_owned();
    let alone = home.mark("carl");
    let renamed = home.changes(&home.bea, &book, "title", json!("The Lantern Way")).await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    home.chooses(&home.bea, &book, "mine").await;
    assert_eq!(home.mark("carl"), alone, "the book is private");

    let shown = home.show(&home.bea, &item, "everyone").await;
    assert_eq!(shown.status, 200, "{}", shown.body);
    let shared = home.mark("carl");
    let renamed = home.changes(&home.bea, &book, "title", json!("The Lantern Path")).await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    let title = home.mark("carl");
    assert_ne!(title, shared);
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Path"]);
    home.chooses(&home.bea, &book, "ours").await;
    let cover = home.mark("carl");
    assert_ne!(cover, title);
    assert_eq!(home.cover(&home.carl, &book).await, drawn("ours"));
    let restored = home.restores(&home.bea, &book, "title").await;
    assert_eq!(restored.status, 200, "{}", restored.body);
    let restored = home.mark("carl");
    assert_ne!(restored, cover);
    let path = format!("{PATH}/{}/details/title", text(&item, "id"));
    let renamed = home
        .ask(&home.bea, "PUT", &path, json!({ "value": "The Lantern" }))
        .await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    assert_ne!(home.mark("carl"), restored);
}

#[tokio::test]
async fn a_decision_about_two_books_and_its_reversal_are_told_to_everyone() {
    let home = with_two_shared().await;
    let [a, b] = ["The Salt Door", "The Paper Lamp"].map(|title| home.book_named(&home.carl, title));
    let (a, b) = (a.await, b.await);
    let before = home.mark("carl");
    let decision = json!({ "same": false, "a": a, "b": b });
    let owner = &home.house.owner;
    let decided = home.ask(owner, "POST", "admin/works/decisions", decision).await;
    assert_eq!(decided.status, 204, "{}", decided.body);
    let apart = home.mark("carl");
    assert_ne!(apart, before);
    let path = format!("admin/works/decisions/{a}/{b}");
    let reversed = home.ask(owner, "DELETE", &path, Value::Null).await;
    assert_eq!(reversed.status, 204, "{}", reversed.body);
    assert_ne!(home.mark("carl"), apart);
}

#[tokio::test]
async fn a_page_without_a_library_hears_of_the_first_one() {
    let home = Home::new().await;
    home.permit("bea", true, true, None);
    let first = home.get(&home.carl, "devices/now").await;
    assert_eq!(first["devices"], json!([]));
    let (mark, version) = (text(&first, "changed"), text(&first, "version"));
    let path = format!("devices/now?wait=20&known={mark}&after={version}");
    let begun = std::time::Instant::now();
    let (heard, item) = tokio::join!(home.get(&home.carl, &path), async {
        let item = home.add(&home.bea, "road.epub", &lantern()).await;
        assert_eq!(home.mark("carl"), mark, "the book is still private");
        assert_eq!(home.get(&home.carl, "me").await["libraryAvailable"], false);
        home.show(&home.bea, &item, "everyone").await
    });
    assert_eq!(item.status, 200, "{}", item.body);
    assert_ne!(text(&heard, "changed"), mark);
    assert!(
        begun.elapsed() < Duration::from_secs(15),
        "it was told, not found later"
    );
    assert!(home.get(&home.carl, "me").await.get("libraryAvailable").is_none());
    assert_eq!(home.titles(&home.carl).await.len(), 1);
}
