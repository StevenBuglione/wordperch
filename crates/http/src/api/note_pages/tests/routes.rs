use axum::http::{Method, header};
use serde_json::{Value, json};
use wordperch_contract::types::{
    BookJournal, NotePage, NotePageChanged, NotePageConflict, NotePageHistory, NotePageUndone, NotePages, NotebookHome,
};

use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, World};
use super::desk::{PAGES, answer, get, page, post, rewrite, send, words};

#[tokio::test]
async fn a_page_is_made_read_changed_searched_and_deleted() {
    let world = World::new();
    let input = page("page-tide", Some(BOOK), &[words("b1", "The tide keeps the lamp.")]);
    let (status, made) = send(&world, ANN, Method::POST, PAGES, Some(&input)).await;
    assert_eq!(status, 201, "{made}");
    let made: NotePageChanged = serde_json::from_value(made).unwrap();
    assert_eq!((made.page.id.as_str(), made.page.revision), ("page-tide", 1));
    post(
        &world,
        ANN,
        PAGES,
        &page("page-loose", None, &[words("b1", "Nothing yet.")]),
    )
    .await;

    let path = format!("{PAGES}/page-tide");
    let changed = post(
        &world,
        ANN,
        &format!("{path}/changes"),
        &rewrite("edit-one", "b1", "A kept lamp."),
    )
    .await;
    assert_eq!((changed.page.revision, changed.blocks[0].revision), (2, 2));
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!(read.blocks[0].text, "A kept lamp.");

    let found: NotePages = get(&world, ANN, &format!("{PAGES}?q=kept%20lamp")).await;
    assert_eq!(
        found.pages.iter().map(|card| card.id.as_str()).collect::<Vec<_>>(),
        ["page-tide"]
    );
    let of_book: NotePages = get(&world, ANN, &format!("{PAGES}?book={BOOK}")).await;
    assert_eq!(of_book.pages.len(), 1);
    let home: NotebookHome = get(&world, ANN, "me/notebook").await;
    assert_eq!(
        (home.recent.len(), home.books.len(), home.books[0].book.as_str()),
        (2, 1, BOOK)
    );

    let history: NotePageHistory = get(&world, ANN, &format!("{path}/changes")).await;
    assert_eq!(history.changes.len(), 2);
    let (status, undone) = send(
        &world,
        ANN,
        Method::POST,
        &format!("me/notebook/changes/{}/undo", changed.change.id),
        None,
    )
    .await;
    assert_eq!(status, 200, "{undone}");
    let undone: NotePageUndone = serde_json::from_value(undone).unwrap();
    assert_eq!(undone.kept.len(), 0);
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!(read.blocks[0].text, "The tide keeps the lamp.");

    let (status, gone) = send(&world, ANN, Method::DELETE, &path, None).await;
    assert_eq!(status, 200, "{gone}");
    let gone: NotePageChanged = serde_json::from_value(gone).unwrap();
    assert_eq!(send(&world, ANN, Method::GET, &path, None).await.0, 404);
    assert_eq!(send(&world, ANN, Method::DELETE, &path, None).await.0, 404);
    let back = format!("me/notebook/changes/{}/undo", gone.change.id);
    assert_eq!(send(&world, ANN, Method::POST, &back, None).await.0, 200);
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!(read.blocks[0].text, "The tide keeps the lamp.");
}

#[tokio::test]
async fn a_change_to_a_block_edited_since_answers_with_the_block_as_it_is() {
    let world = World::new();
    let blocks = [words("b1", "One."), words("b2", "Two.")];
    post(&world, ANN, PAGES, &page("page-tide", None, &blocks)).await;
    let path = format!("{PAGES}/page-tide/changes");
    let first = rewrite("from-phone", "b1", "From the phone.");
    post(&world, ANN, &path, &first).await;
    post(&world, ANN, &path, &rewrite("from-tablet", "b2", "From the tablet.")).await;
    let repeated = post(&world, ANN, &path, &first).await;
    assert_eq!(repeated.page.revision, 3, "sent again, it changes nothing more");
    let late = rewrite("from-late", "b1", "Too late.");
    let (status, conflict) = send(&world, ANN, Method::POST, &path, Some(&late)).await;
    assert_eq!((status, &conflict["code"]), (409, &json!("notebook_changed")));
    let conflict: NotePageConflict = serde_json::from_value(conflict).unwrap();
    assert_eq!(conflict.blocks[0].text, "From the phone.");
    let read: NotePage = get(&world, ANN, &format!("{PAGES}/page-tide")).await;
    let texts: Vec<_> = read.blocks.iter().map(|block| block.text.as_str()).collect();
    assert_eq!(texts, ["From the phone.", "From the tablet."]);
}

#[tokio::test]
async fn another_reader_finds_nothing_and_changes_nothing() {
    let world = World::new();
    let made = post(
        &world,
        ANN,
        PAGES,
        &page("page-tide", Some(BOOK), &[words("b1", "Mine.")]),
    )
    .await;
    let path = format!("{PAGES}/page-tide");
    let edit = rewrite("not-mine", "b1", "Theirs.");
    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (Method::GET, format!("{path}/changes"), None),
        (Method::GET, format!("{path}/markdown"), None),
        (Method::POST, format!("{path}/changes"), Some(&edit)),
        (Method::DELETE, path.clone(), None),
        (
            Method::POST,
            format!("me/notebook/changes/{}/undo", made.change.id),
            None,
        ),
    ] {
        let (status, body) = send(&world, BOB, method.clone(), &path, body).await;
        assert_eq!(status, 404, "{method} {path}: {body}");
        assert!(!body.to_string().contains("Mine."), "{body}");
    }
    let taken = send(&world, BOB, Method::POST, PAGES, Some(&page("page-tide", None, &[]))).await;
    assert!(taken.0 >= 400, "{taken:?}");
    for path in [
        PAGES.to_owned(),
        format!("{PAGES}?q=Mine"),
        format!("{PAGES}?book={BOOK}"),
    ] {
        let listed: NotePages = get(&world, BOB, &path).await;
        assert_eq!(listed.pages.len(), 0, "{path}");
    }
    let journal: BookJournal = get(&world, BOB, &format!("me/notebook/books/{BOOK}")).await;
    assert_eq!((journal.pages.len(), journal.page_count), (0, 0));
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!((read.blocks[0].text.as_str(), read.page.revision), ("Mine.", 1));
}

#[tokio::test]
async fn only_the_reader_hears_which_page_changed() {
    let world = World::new();
    let (ann, bob) = (world.follow(ANN), world.follow(BOB));
    let made = post(&world, ANN, PAGES, &page("page-tide", None, &[words("b1", "One.")])).await;
    post(&world, ANN, PAGES, &page("page-tide", None, &[words("b1", "One.")])).await;
    let path = format!("{PAGES}/page-tide/changes");
    let edited = post(&world, ANN, &path, &rewrite("edit-one", "b1", "Two.")).await;
    for change in [&edited.change.id, &made.change.id] {
        let undo = format!("me/notebook/changes/{change}/undo");
        assert_eq!(send(&world, ANN, Method::POST, &undo, None).await.0, 200);
    }
    let heard =
        |events: Vec<Value>| -> Vec<Value> { events.into_iter().filter(|event| event["type"] == "notebook").collect() };
    let told = |revision: i64, change: &str| json!({"type": "notebook", "page": "page-tide", "revision": revision, "change": change});
    let ann = heard(ann.await);
    assert_eq!(
        ann[..3],
        [
            told(1, &made.change.id),
            told(2, &edited.change.id),
            told(3, &edited.change.id)
        ]
    );
    assert_eq!((ann.len(), &ann[3]["change"]), (4, &json!(made.change.id)));
    assert_eq!(heard(bob.await), Vec::<Value>::new());
}

#[tokio::test]
async fn a_page_leaves_as_markdown_with_its_name() {
    let world = World::new();
    let blocks = [
        json!({"id": "h", "kind": "heading", "text": "Keeping", "fields": {"level": 2}}),
        words("p", "The lamp."),
    ];
    post(&world, ANN, PAGES, &page("page-tide", None, &blocks)).await;
    let reply = answer(&world, ANN, Method::GET, &format!("{PAGES}/page-tide/markdown"), None).await;
    let header = |name| reply.headers()[&name].to_str().unwrap().to_owned();
    assert_eq!(header(header::CONTENT_TYPE), "text/markdown; charset=utf-8");
    assert_eq!(
        header(header::CONTENT_DISPOSITION),
        "attachment; filename=\"About page-tide.md\""
    );
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains("## Keeping\n\nThe lamp."), "{text}");
}

#[tokio::test]
async fn what_cannot_be_kept_is_refused_with_a_plain_code() {
    let world = World::new();
    let unknown = page("page-tide", Some("work-nowhere"), &[]);
    let (status, body) = send(&world, ANN, Method::POST, PAGES, Some(&unknown)).await;
    assert_eq!((status, &body["code"]), (404, &json!("book_not_found")));
    let mut wrong = page("page-tide", None, &[words("b1", "One.")]);
    wrong["blocks"][0]["depth"] = json!(40);
    let (status, body) = send(&world, ANN, Method::POST, PAGES, Some(&wrong)).await;
    assert_eq!((status, &body["code"]), (422, &json!("invalid_notebook_block")));
    let (status, body) = send(&world, ANN, Method::POST, PAGES, Some(&json!({"title": 4}))).await;
    assert_eq!((status, &body["code"]), (400, &json!("invalid_notebook")));
    let (status, _) = send(
        &world,
        ANN,
        Method::GET,
        &format!("{PAGES}/page-tide/changes?before=soon"),
        None,
    )
    .await;
    assert_eq!(status, 422);
}
