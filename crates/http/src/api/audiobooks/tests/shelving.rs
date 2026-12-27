use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_content::helper::{Helper, Limits};
use wordperch_folders_api::Folders as _;
use wordperch_library_api::members::Members as _;
use wordperch_library_api::works::Works as _;
use wordperch_store::now;
use wordperch_testkit::book;

use super::world::answers;
use crate::api::audiobooks::scanning;
use crate::api::served::tests::api;
use crate::api::signed_in::tests::{From, House, ORIGIN, Reply};
use crate::{Services, Tested};

pub(super) const ISBN: &str = "9780306406157";

pub(super) struct Shelf {
    pub(super) house: House,
    pub(super) ann: String,
    pub(super) bob: String,
    pub(super) library: String,
}

pub(super) fn text(title: &str, more: &str) -> Vec<u8> {
    book::epub(
        &format!("<dc:title>{title}</dc:title><dc:creator>A. Writer</dc:creator><dc:language>en</dc:language>{more}"),
        &format!("The lamp of {title} is lit at dusk. ").repeat(40),
    )
}

impl Shelf {
    pub(super) async fn new(isbn: Option<&str>) -> Self {
        let mut house = House::new();
        let ann = house.enroll("ann", From::OldApp).await;
        let bob = house.enroll("bob", From::OldApp).await;
        house
            .db
            .execute(
                "INSERT OR IGNORE INTO library_connection(id,base_url) VALUES('native-folders','')",
                [],
            )
            .unwrap();
        let program = house.state().join("answers");
        fs::write(&program, answers(isbn)).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let mut server = api(house.state(), true, None);
        server.config.origins.push(ORIGIN.to_owned());
        server.prepare.helper = Some(Helper::new(program, Limits::default()));
        house.server = Arc::new(server);
        let mut shelf = Self {
            house,
            ann,
            bob,
            library: String::new(),
        };
        shelf.library = shelf.library("Shelf");
        shelf.put("Tide/1.mp3", &[1; 1000]);
        shelf.put("Tide/2.mp3", &[2; 2000]);
        shelf.scan().await;
        shelf
    }

    pub(super) fn library(&self, name: &str) -> String {
        let files = self.house.server.library_files();
        fs::create_dir_all(files.root.join(name)).unwrap();
        self.house
            .server
            .store()
            .unwrap()
            .write(|tx| {
                let id = <Tested as Services>::LibraryMembers::register(tx, name, name, "folder", now())?;
                <Tested as Services>::Folders::connect(tx, files.job(&id), name, false)?;
                Ok::<_, wordperch_store::Error>(id)
            })
            .unwrap()
    }

    pub(super) fn put(&self, path: &str, bytes: &[u8]) {
        self.put_in("Shelf", path, bytes);
    }

    pub(super) fn put_in(&self, library: &str, path: &str, bytes: &[u8]) {
        let path = self.house.server.library_files().root.join(library).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub(super) async fn scan(&self) {
        self.scan_one(&self.library).await;
    }

    pub(super) async fn scan_one(&self, library: &str) {
        let (server, library) = (Arc::clone(&self.house.server), library.to_owned());
        let listed = library.clone();
        self.house
            .server
            .db(move |store| {
                let files = server.library_files();
                <Tested as Services>::Folders::scan(store, files.job(&library), 256, now())
            })
            .await
            .unwrap();
        self.house.server.folders.clear();
        self.house.server.home.libraries_changed();
        assert!(!scanning::look(&self.house.server, listed).await);
    }

    pub(super) async fn ask(&self, who: &str, method: &str, path: &str, body: Value) -> Reply {
        self.house.call_from(From::OldApp, (method, path), who, body).await
    }

    pub(super) async fn get(&self, path: &str) -> Value {
        let reply = self.ask(&self.ann, "GET", path, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    pub(super) async fn only(&self) -> Value {
        let books = self.get("books").await;
        assert_eq!(books["total"], json!(1), "{books}");
        books["books"][0].clone()
    }

    pub(super) async fn listen(&self, part: u32, at: i64) {
        let recording = self.only().await["recording"]["id"].as_str().unwrap().to_owned();
        let version = self.get(&format!("me/audiobooks/{recording}")).await["version"].clone();
        let me = self.get("me").await["id"].as_str().unwrap().to_owned();
        let body = json!({"version": version, "part": part, "atMs": at});
        let operation = format!("operation-{part}-{at:0>10}");
        let headers = [
            ("wordperch-reader", me.as_str()),
            ("idempotency-key", operation.as_str()),
            ("if-none-match", "*"),
        ];
        let saved = self
            .puts(&format!("me/audiobooks/{recording}/place"), &body, &headers)
            .await;
        assert_eq!(saved.status, 200, "{}", saved.body);
    }

    async fn puts(&self, path: &str, body: &Value, headers: &[(&str, &str)]) -> Reply {
        let mut sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.ann);
        for (name, value) in headers {
            sent = sent.header(*name, *value);
        }
        self.house.send(sent.body(Body::from(body.to_string())).unwrap()).await
    }
}

#[tokio::test]
async fn an_audiobook_stands_among_the_books() {
    let shelf = Shelf::new(None).await;
    let tide = shelf.only().await;
    let id = tide["id"].as_str().unwrap();
    assert_eq!(
        (&tide["title"], &tide["author"]),
        (&json!("The Tide"), &json!("A. Writer"))
    );
    let recording = &tide["recording"];
    assert_eq!(
        (
            &recording["alone"],
            &recording["playable"],
            &recording["format"],
            &recording["narrator"],
            &recording["lengthMs"]
        ),
        (
            &json!(true),
            &json!(true),
            &json!("mp3"),
            &json!("N. Reader"),
            &json!(120_000)
        )
    );
    assert_eq!(
        (&recording["percent"], &recording["latest"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(tide["coverState"], Value::Null);
    let mix = "UPDATE audiobook_part SET format=? WHERE part=1";
    assert_eq!(shelf.house.db.execute(mix, ["ogg"]).unwrap(), 1);
    assert_eq!(shelf.only().await["recording"]["format"], Value::Null);
    assert_eq!(shelf.house.db.execute(mix, ["mp3"]).unwrap(), 1);

    shelf.put("orchard.epub", &text("The Orchard", ""));
    shelf.scan().await;
    let all = shelf.get("books?sort=title").await;
    assert_eq!((&all["total"], &all["counts"]["listening"]), (&json!(2), &json!(1)));
    let listening = shelf.get("books?status=listening").await;
    assert_eq!(
        (&listening["total"], &listening["books"][0]["id"]),
        (&json!(1), &json!(id))
    );
    assert_eq!(listening["books"].as_array().unwrap().len(), 1);

    let found = shelf.get("search?query=tide").await;
    assert_eq!(found["books"][0]["recording"]["alone"], json!(true));
    let authors = shelf.get("authors").await;
    assert_eq!(authors["authors"][0]["books"], json!(2));
    let detail = shelf.get(&format!("books/{id}/detail")).await;
    assert_eq!(
        (&detail["canRead"], &detail["book"]["recording"]),
        (&json!(false), recording)
    );
    assert_eq!(detail["ownCover"]["found"]["name"], json!("Shelf"));
    let known = shelf.get(&format!("books/{id}/details")).await.to_string();
    assert!(known.contains("Shelf") && !known.contains("Kavita"), "{known}");
    for path in ["", "?size=medium"] {
        let cover = shelf
            .ask(&shelf.ann, "GET", &format!("books/{id}/cover{path}"), Value::Null)
            .await;
        assert_eq!(cover.status, 200, "{path}");
    }
}

#[tokio::test]
async fn an_audiobook_in_progress_is_read_like_a_book() {
    let shelf = Shelf::new(None).await;
    let id = shelf.only().await["id"].clone();
    let path = |end: &str| format!("me/books/{}/{end}", id.as_str().unwrap());
    shelf.listen(1, 30_000).await;
    let tide = shelf.only().await;
    assert_eq!(
        (&tide["status"], &tide["progressPercent"]),
        (&json!("reading"), &json!(75))
    );
    let recording = &tide["recording"];
    assert_eq!(
        (&recording["percent"], &recording["leftMs"]),
        (&json!(75), &json!(30_000))
    );
    assert_eq!(recording["latest"], json!(true));
    let home = shelf.get("home").await;
    assert_eq!(
        (&home["featured"]["id"], &home["featured"]["recording"]),
        (&id, recording)
    );
    assert_eq!(home["featured"]["progressPercent"], json!(75));
    let heard = home["featured"]["lastReadAt"].as_i64().unwrap();
    assert!((now() - heard).abs() < 60, "{heard}");
    assert_eq!(shelf.get("books?status=reading&sort=opened").await["total"], json!(1));

    let over = shelf.ask(&shelf.ann, "POST", &path("start-over"), Value::Null).await;
    assert_eq!(over.status, 204);
    assert_eq!(shelf.only().await["status"], json!("unread"));
    shelf.listen(1, 60_000).await;
    assert_eq!(shelf.only().await["status"], json!("finished"));
    assert_eq!(shelf.get("home").await["reading"], json!([]));
}

#[tokio::test]
async fn an_audiobook_started_over_keeps_the_day_the_last_hearing_ended() {
    let shelf = Shelf::new(None).await;
    let tide = shelf.only().await;
    let (id, recording) = (tide["id"].as_str().unwrap(), tide["recording"]["id"].as_str().unwrap());
    shelf.listen(1, 30_000).await;
    let path = format!("me/books/{id}/start-over");
    assert_eq!(shelf.ask(&shelf.ann, "POST", &path, Value::Null).await.status, 204);

    let details = shelf.get(&format!("me/audiobooks/{recording}")).await;
    let me = shelf.get("me").await["id"].as_str().unwrap().to_owned();
    let old = json!({"version": details["version"], "part": 1, "atMs": 50_000});
    let headers = [
        ("wordperch-reader", me.as_str()),
        ("idempotency-key", "operation-of-the-last"),
        ("if-match", "\"1\""),
        ("wordperch-reading-began", "0"),
    ];
    let place = format!("me/audiobooks/{recording}/place");
    assert_eq!(shelf.puts(&place, &old, &headers).await.status, 412);
    assert_eq!(shelf.only().await["status"], json!("unread"));

    let marks = format!("me/books/{id}/marks");
    for (at, finished) in [("1700000000", false), ("1700000000", false), ("99999999999", true)] {
        let ended = [("wordperch-finished-at", at)];
        let marked = shelf.puts(&marks, &json!({"finished": true}), &ended).await;
        assert_eq!((marked.status, &marked.body["finished"]), (200, &json!(finished)));
    }
    assert_eq!(shelf.house.count("SELECT count(*) FROM reader_finish_event"), 2);
}

#[tokio::test]
async fn forgetting_a_book_forgets_its_recording_too() {
    let shelf = Shelf::new(None).await;
    let tide = shelf.only().await;
    let (id, recording) = (tide["id"].as_str().unwrap(), tide["recording"]["id"].as_str().unwrap());
    shelf.listen(1, 30_000).await;
    let quiet = json!({"on": true, "set": "none"});
    let music = format!("me/books/{recording}/music");
    let kept = shelf.ask(&shelf.ann, "PUT", &music, quiet).await;
    assert_eq!((kept.status, &kept.body["on"]), (200, &json!(true)), "{}", kept.body);
    let gone = shelf
        .ask(&shelf.ann, "DELETE", &format!("me/books/{id}"), Value::Null)
        .await;
    assert_eq!(gone.status, 204, "{}", gone.body);
    let after = shelf.only().await;
    assert_eq!(
        (&after["status"], &after["recording"]["percent"]),
        (&json!("unread"), &Value::Null)
    );
    let left = shelf.get(&music).await;
    assert_eq!((&left["on"], &left["book"]), (&json!(false), &Value::Null), "{left}");
}

#[tokio::test]
async fn a_text_and_its_recording_are_one_book_when_their_isbn_is_the_same() {
    let shelf = Shelf::new(Some(ISBN)).await;
    let first = shelf.only().await["id"].clone();
    let isbn = format!(r#"<dc:identifier opf:scheme="ISBN">{ISBN}</dc:identifier>"#);
    shelf.put("orchard.epub", &text("The Orchard", &isbn));
    shelf.scan().await;
    let both = shelf.only().await;
    assert_eq!((&both["id"], &both["title"]), (&first, &json!("The Orchard")));
    assert_eq!(both["recording"]["alone"], json!(false));
    assert_eq!(shelf.get("authors").await["authors"][0]["books"], json!(1));
    let detail = shelf.get(&format!("books/{}/detail", first.as_str().unwrap())).await;
    assert_eq!(
        (&detail["canRead"], &detail["book"]["title"]),
        (&json!(true), &json!("The Orchard"))
    );
    let counts = shelf.get("books").await["counts"].clone();
    assert_eq!((&counts["all"], &counts["listening"]), (&json!(1), &json!(1)));
}

#[tokio::test]
async fn a_text_and_a_recording_of_the_same_title_wait_for_an_admin() {
    let shelf = Shelf::new(None).await;
    shelf.put("tide.epub", &text("The Tide", ""));
    shelf.scan().await;
    let books = shelf.get("books").await;
    assert_eq!(books["total"], json!(2));
    let ids: Vec<String> = [0, 1]
        .map(|at| books["books"][at]["id"].as_str().unwrap().to_owned())
        .into();
    let store = shelf.house.server.store().unwrap();
    let matches = store
        .read(|db| Ok::<_, wordperch_store::Error>(wordperch_library::works::matches(db, &[], "An earlier library")?))
        .unwrap();
    let [offered] = matches.suggestions.as_slice() else {
        panic!("{matches:?}");
    };
    assert!(!offered.same_library);
    assert_eq!(
        (&*offered.a.library, &*offered.b.library),
        ("An earlier library", "An earlier library")
    );
    let admin = |path: &'static str| shelf.ask(&shelf.house.owner, "GET", path, Value::Null);
    let pair = admin("admin/works/matches").await.body["suggestions"][0].clone();
    assert_eq!(
        (&pair["a"]["library"], &pair["b"]["library"]),
        (&json!("Shelf"), &json!("Shelf"))
    );
    let libraries = admin("admin/libraries").await.body;
    assert_eq!(libraries["libraries"][0]["books"], json!(2), "{libraries}");
    assert_ne!(offered.a.recording, offered.b.recording);
    store
        .write(|tx| <Tested as Services>::LibraryWorks::confirm(tx, &ids[0], &ids[1], now()))
        .unwrap();
    let both = shelf.only().await;
    assert_eq!(both["recording"]["alone"], json!(false));
    store
        .write(|tx| <Tested as Services>::LibraryWorks::reverse(tx, &ids[0], &ids[1]))
        .unwrap();
    assert_eq!(shelf.get("books").await["total"], json!(2));
}

#[tokio::test]
async fn a_recording_a_reader_may_not_open_is_never_mentioned() {
    let shelf = Shelf::new(Some(ISBN)).await;
    let open = shelf.library("Open");
    let isbn = format!(r#"<dc:identifier opf:scheme="ISBN">{ISBN}</dc:identifier>"#);
    shelf.put_in("Open", "orchard.epub", &text("The Orchard", &isbn));
    shelf.put("Alone/1.mp3", &[3; 1500]);
    shelf.scan().await;
    shelf.scan_one(&open).await;
    shelf
        .house
        .db
        .execute(
            "INSERT INTO reader_permission(principal_id,upload,metadata,libraries,updated_at)
             SELECT id,0,0,json_array(?),1 FROM library_reader WHERE name='bob'",
            [&open],
        )
        .unwrap();
    let all = shelf.get("books").await;
    let bobs = shelf.ask(&shelf.bob, "GET", "books", Value::Null).await.body;
    assert_eq!(bobs["total"], json!(1), "{bobs}");
    assert_eq!(
        (&bobs["books"][0]["title"], &bobs["books"][0]["recording"]),
        (&json!("The Orchard"), &Value::Null)
    );
    assert_eq!(bobs["counts"]["listening"], Value::Null);
    let listening = shelf
        .ask(&shelf.bob, "GET", "books?status=listening", Value::Null)
        .await
        .body;
    assert_eq!(listening["books"], json!([]));
    let shared = bobs["books"][0]["id"].clone();
    for book in all["books"].as_array().unwrap() {
        let path = format!("books/{}/detail", book["id"].as_str().unwrap());
        let seen = shelf.ask(&shelf.bob, "GET", &path, Value::Null).await;
        assert_eq!(seen.status == 200, book["id"] == shared, "{path}");
        assert_eq!(seen.body["book"]["recording"], Value::Null);
    }
}
