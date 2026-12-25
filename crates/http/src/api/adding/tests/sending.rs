use super::*;

#[tokio::test]
async fn a_file_goes_on_where_it_was_after_a_break_and_a_restart() {
    let mut home = Home::new().await;
    let bytes = lantern();
    let half = bytes.len() / 2;
    let input = json!({ "key": "phone-0001", "name": "the-river-gate-3.epub", "bytes": bytes.len() });
    let first = home.ask(&home.bea, "POST", PATH, input.clone()).await;
    assert_eq!(
        (first.status, &first.body["state"]),
        (200, &json!("uploading")),
        "{}",
        first.body
    );
    let id = text(&first.body, "id").to_owned();
    let sent = home.part(&home.bea, &id, 0, &bytes[..half]).await;
    assert_eq!(sent.body["received"], json!(half));

    home.restarts();
    let again = home.ask(&home.bea, "POST", PATH, input).await;
    assert_eq!(
        (text(&again.body, "id"), &again.body["received"]),
        (id.as_str(), &json!(half))
    );
    let twice = home.part(&home.bea, &id, 0, &bytes[..half]).await;
    assert_eq!((twice.status, &twice.body["code"]), (409, &json!("upload_moved")));
    let rest = home.part(&home.bea, &id, half, &bytes[half..]).await;
    assert_eq!(rest.status, 200, "{}", rest.body);

    let item = home.settled(&home.bea, &id).await;
    assert_eq!(
        (&item["state"], &item["audience"]),
        (&json!("added"), &json!("private")),
        "{item}"
    );
    assert_eq!(item["mayShare"], json!(true));
    let book = &item["book"];
    assert_eq!(
        (text(book, "title"), &book["authors"]),
        ("The Lantern Road", &json!(["Mara Ellison"]))
    );
    assert_eq!(
        (text(&book["series"], "name"), &book["series"]["number"]),
        ("The River Gate", &json!(3.0))
    );
    assert_eq!(
        (text(book, "format"), text(book, "language"), &book["cover"]),
        ("epub", "en", &json!(false))
    );
    let opened = home.get(&home.bea, &format!("books/{}", text(book, "id"))).await;
    assert_eq!(text(&opened, "title"), "The Lantern Road");
    let prepared = home
        .ask(
            &home.bea,
            "POST",
            &format!("books/{}/prepare", text(book, "id")),
            json!({}),
        )
        .await;
    assert!(
        matches!(prepared.status, 200 | 202),
        "{} {}",
        prepared.status,
        prepared.body
    );
}

#[tokio::test]
async fn a_file_all_there_before_a_restart_is_checked_after_it() {
    let mut home = Home::new().await;
    let bytes = lantern();
    let id = text(&home.announce(&home.bea, "road.epub", &bytes).await.body, "id").to_owned();
    let folder = home.house.server.places().adding;
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(&id), &bytes).unwrap();
    home.house
        .db
        .execute("UPDATE added_book SET state='checking' WHERE id=?", [&id])
        .unwrap();
    home.restarts();
    super::super::checking::check_waiting(&home.house.server).await;
    let item = home.settled(&home.bea, &id).await;
    assert_eq!(item["state"], "added", "{item}");
}

#[tokio::test]
async fn the_same_file_is_there_already_with_or_without_sending_it() {
    let home = Home::new().await;
    let bytes = lantern();
    let first = home.add(&home.bea, "road.epub", &bytes).await;
    let known = json!({ "key": "phone-0002", "name": "again.epub", "bytes": bytes.len(), "sha256": digest(&bytes) });
    let told = home.ask(&home.bea, "POST", PATH, known).await;
    assert_eq!(
        (told.status, &told.body["state"]),
        (200, &json!("already_there")),
        "{}",
        told.body
    );
    assert_eq!(told.body["book"]["id"], first["book"]["id"]);
    assert_eq!(told.body["mayShare"], json!(false));
    let sent = home.add(&home.bea, "third.epub", &bytes).await;
    assert_eq!(
        (&sent["state"], &sent["book"]["id"]),
        (&json!("already_there"), &first["book"]["id"])
    );
    assert_eq!(home.titles(&home.bea).await, ["The Lantern Road"]);

    let gone = home
        .ask(
            &home.bea,
            "DELETE",
            &format!("{PATH}/{}", text(&sent, "id")),
            Value::Null,
        )
        .await;
    assert_eq!(gone.status, 204);
    assert_eq!(
        home.titles(&home.bea).await,
        ["The Lantern Road"],
        "leaving the list keeps the book"
    );
}

#[tokio::test]
async fn the_first_added_book_makes_the_library_a_server_did_not_have() {
    let home = Home::new().await;
    assert_eq!(home.get(&home.bea, "me").await["libraryAvailable"], false);
    assert_eq!(home.get(&home.bea, PATH).await["items"], json!([]));
    home.add(&home.bea, "lantern.epub", &lantern()).await;
    assert!(home.get(&home.bea, "me").await.get("libraryAvailable").is_none());
    assert_eq!(home.titles(&home.bea).await.len(), 1);
}

#[tokio::test]
async fn a_file_that_cannot_be_read_says_why_and_leaves_nothing() {
    let home = Home::new().await;
    let whole = lantern();
    let long = book::epub("<dc:title>Long</dc:title>", &"The lamp is lit. ".repeat(80_000));
    let cases: [(&str, &[u8], &str, bool); 4] = [
        ("cut.epub", &whole[..whole.len() / 2], "damaged", false),
        ("words.fb2", b"these are only words", "damaged", false),
        ("long.epub", &long, "chapter_too_long", false),
        ("locked.epub", &book::protected(), "protected", false),
    ];
    for (name, bytes, reason, retry) in cases {
        let item = home.add(&home.bea, name, bytes).await;
        assert_eq!(
            (&item["state"], &item["reason"], &item["retry"]),
            (&json!("failed"), &json!(reason), &json!(retry)),
            "{name}: {item}"
        );
        assert!(item.get("book").is_none());
    }
    let empty = home.announce(&home.bea, "empty.epub", b"").await;
    assert_eq!(
        (&empty.body["state"], &empty.body["reason"]),
        (&json!("failed"), &json!("empty"))
    );

    let announced = json!({ "key": "phone-0003", "name": "a.epub", "bytes": whole.len(), "sha256": "0".repeat(64) });
    let id = text(&home.ask(&home.bea, "POST", PATH, announced).await.body, "id").to_owned();
    home.part(&home.bea, &id, 0, &whole).await;
    let changed = home.settled(&home.bea, &id).await;
    assert_eq!(
        (&changed["reason"], &changed["retry"]),
        (&json!("changed"), &json!(true))
    );
    assert_eq!(home.originals(), 0);
    assert_eq!(home.get(&home.bea, "me").await["libraryAvailable"], false);
}

#[tokio::test]
async fn what_cannot_be_added_is_refused_before_it_is_sent() {
    let home = Home::new().await;
    let cases = [
        (
            json!({ "key": "phone-0001", "name": "a.epub", "bytes": 536_870_913 }),
            413,
            "book_too_large",
        ),
        (
            json!({ "key": "phone-0001", "name": "a.docx", "bytes": 10 }),
            415,
            "book_unsupported",
        ),
        (
            json!({ "key": "short", "name": "a.epub", "bytes": 10 }),
            422,
            "invalid_book_file",
        ),
        (
            json!({ "key": "phone-0001", "name": "../a.epub", "bytes": 10 }),
            422,
            "invalid_book_file",
        ),
        (
            json!({ "key": "phone-0001", "name": "a.epub", "bytes": -1 }),
            422,
            "invalid_book_file",
        ),
    ];
    for (input, status, code) in cases {
        let reply = home.ask(&home.bea, "POST", PATH, input).await;
        assert_eq!((reply.status, &reply.body["code"]), (status, &json!(code)));
    }
    let id = text(&home.announce(&home.bea, "a.epub", b"0123456789").await.body, "id").to_owned();
    assert_eq!(home.part(&home.bea, &id, 0, b"01234567890").await.status, 422);
    assert_eq!(
        home.part(&home.carl, &id, 0, b"0").await.status,
        404,
        "only the person who announced it sends it"
    );
    let list = home.get(&home.bea, PATH).await;
    assert_eq!((&list["mayAdd"], &list["startsAs"]), (&json!(true), &json!("private")));
    assert_eq!(list["limits"]["part"], json!(8_388_608));
    assert_eq!(home.get(&home.ada, PATH).await["startsAs"], "everyone");
}

#[tokio::test]
async fn losing_upload_stops_adding_and_nothing_else() {
    let home = Home::new().await;
    let bytes = lantern();
    let item = home.add(&home.bea, "road.epub", &bytes).await;
    let open = text(&home.announce(&home.bea, "open.epub", b"0123").await.body, "id").to_owned();
    home.permit("bea", false, true, None);
    assert_eq!(home.announce(&home.bea, "more.epub", b"0123").await.status, 403);
    assert_eq!(home.part(&home.bea, &open, 0, b"0123").await.status, 403);
    let list = home.get(&home.bea, PATH).await;
    assert_eq!(
        (&list["mayAdd"], list["items"].as_array().unwrap().len()),
        (&json!(false), 2)
    );
    assert_eq!(home.titles(&home.bea).await, ["The Lantern Road"]);
    let gone = home
        .ask(
            &home.bea,
            "DELETE",
            &format!("{PATH}/{}", text(&item, "id")),
            Value::Null,
        )
        .await;
    assert_eq!(gone.status, 204);
    assert_eq!(home.titles(&home.bea).await, Vec::<String>::new());
}
