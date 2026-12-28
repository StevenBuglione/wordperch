use super::*;

impl Home {
    fn mark(&self, name: &str) -> String {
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
