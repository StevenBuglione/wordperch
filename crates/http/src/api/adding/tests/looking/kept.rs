use super::*;

impl Home {
    fn keeps_from_ai(&self, who: &str, book: &str, private: bool) {
        self.house
            .db
            .execute(
                "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,?)
                 ON CONFLICT DO UPDATE SET private=excluded.private",
                rusqlite::params![self.id(who), book, private],
            )
            .unwrap();
    }
}

#[tokio::test]
async fn no_request_leaves_for_a_book_that_any_reader_keeps_private_from_ai() {
    let home = Home::new().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.permit("bea", true, true, None);
    let mine = home.add(&home.bea, "a.epub", &with_isbn()).await;
    let shared = home
        .add(&home.bea, "b.epub", &volume("The Salt Hours", "Ines Vale", None, ""))
        .await;
    assert_eq!(home.show(&home.bea, &shared, "everyone").await.status, 200);
    home.keeps_from_ai("bea", text(&mine["book"], "id"), true);
    home.keeps_from_ai("carl", text(&shared["book"], "id"), true);
    for item in [&mine, &shared] {
        assert_eq!(
            home.now(&home.bea, item).await.get("notLookedUp"),
            None,
            "no source is on"
        );
    }

    home.turns_on(&[&source]).await;
    home.looks().await;
    assert_eq!(home.now(&home.bea, &mine).await["notLookedUp"], "kept_from_ai");
    let others = home.now(&home.bea, &shared).await;
    assert_eq!(
        others["notLookedUp"], "unavailable",
        "nothing is said about another reader"
    );
    home.keeps_from_ai("bea", text(&shared["book"], "id"), true);
    assert_eq!(home.now(&home.bea, &shared).await["notLookedUp"], "kept_from_ai");
    home.keeps_from_ai("bea", text(&shared["book"], "id"), false);
    for item in [&mine, &shared] {
        assert_eq!(home.now(&home.bea, item).await["lookup"], Value::Null);
        let path = format!("{PATH}/{}/lookup", text(item, "id"));
        let again = home.ask(&home.bea, "POST", &path, Value::Null).await;
        assert_eq!(again.status, 200, "{}", again.body);
        home.looks().await;
        for body in [json!({ "title": "The Lantern Road" }), json!({ "isbn": ISBN })] {
            let found = home.searches(&home.bea, item, body).await;
            assert_eq!(
                (found.status, &found.body["candidates"], &found.body["silent"]),
                (200, &json!([]), &json!(["The shelf"]))
            );
        }
    }
    assert_eq!(source.asked(), Vec::new());

    home.keeps_from_ai("bea", text(&mine["book"], "id"), false);
    home.looks().await;
    assert_eq!(source.asked().len(), 1);
    let open = home.now(&home.bea, &mine).await;
    assert_eq!(
        (&open["lookup"], open.get("notLookedUp")),
        (&lookup("certain", false), None)
    );
    let path = format!("{PATH}/{}/lookup", text(&mine, "id"));
    let left = home.ask(&home.bea, "DELETE", &path, Value::Null).await;
    assert_eq!(
        (left.status, &left.body["lookup"]),
        (200, &Value::Null),
        "{}",
        left.body
    );
    assert_eq!(left.body.get("notLookedUp"), None);
}
