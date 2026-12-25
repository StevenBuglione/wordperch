use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::to_bytes;
use axum::http::HeaderMap;
use rusqlite::params;
use wordperch_content::helper::{Helper, Limits};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::covers::illustrated;
use super::*;
use crate::api::browse::tests::linked;

const DRAWS: &str = r#"#!/bin/sh
read -r asked
part() { rest=${asked##*\"$1\":\"}; printf '%s' "${rest%%\"*}"; }
text=
while IFS= read -r line || test -n "$line"; do text="$text$line"; done < "$(part from)" 2>/dev/null
case $asked in
  *\"cover-sizes\"*)
    echo run >> "$0.runs"
    if [ -e "$0.breaks" ]; then exit 1; fi
    printf '\377\330\377small %s' "$text" > "$(part small)"
    printf '\377\330\377medium %s' "$text" > "$(part medium)" ;;
  *\"portrait\"*)
    printf 'small' > "$(part small)"
    printf 'drawn from %s' "$text" > "$(part large)" ;;
  *) exit 1 ;;
esac
printf '{"status":"done","result":{"kind":"portrait","width":640,"height":960}}'
"#;

struct Sent {
    status: u16,
    headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Sent {
    fn says(&self, what: &str) -> bool {
        self.status == 200 && self.bytes.windows(what.len()).any(|part| part == what.as_bytes())
    }

    fn header(&self, name: header::HeaderName) -> &str {
        self.headers.get(name).map_or("", |value| value.to_str().unwrap())
    }
}

struct Shelf {
    home: Home,
    helper: PathBuf,
    _folder: tempfile::TempDir,
}

impl Shelf {
    fn of(mut home: Home) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("draws");
        std::fs::write(&helper, DRAWS).unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let server = Arc::get_mut(&mut home.house.server).unwrap();
        server.prepare.helper = Some(Helper::new(&helper, Limits::default()));
        Self {
            home,
            helper,
            _folder: folder,
        }
    }

    async fn linked() -> (Self, FakeKavita, String) {
        let (home, kavita) = Home::connected().await;
        let shelf = Self::of(home);
        let home = &shelf.home;
        linked::bind(&home.house, &home.id("bea"), &READER);
        linked::sync(&home.house, &[&home.ada, &home.bea]).await;
        let books = home.get(&home.bea, "books?series=%40north%2F10&sort=title").await;
        let book = text(&books["books"][0], "id").to_owned();
        (shelf, kavita, book)
    }

    fn runs(&self) -> usize {
        std::fs::read_to_string(self.helper.with_extension("runs")).map_or(0, |said| said.lines().count())
    }

    async fn sent(&self, who: &str, path: &str, known: Option<&str>) -> Sent {
        let mut asked = Request::get(format!("/api/v2/{path}")).header(header::COOKIE, who);
        if let Some(known) = known {
            asked = asked.header(header::IF_NONE_MATCH, known);
        }
        let asked = asked.body(Body::empty()).unwrap();
        let reply = Box::pin(self.home.house.server.serve(asked)).await.unwrap();
        Sent {
            status: reply.status().as_u16(),
            headers: reply.headers().clone(),
            bytes: to_bytes(reply.into_body(), 1 << 22).await.unwrap().to_vec(),
        }
    }

    async fn hides(&self, who: &str, path: &str, tag: &str) {
        for known in [None, Some(tag), Some("*")] {
            let refused = self.sent(who, path, known).await;
            assert_eq!(refused.status, 404, "{path}");
            assert_eq!(refused.header(header::ETAG), "");
        }
    }

    async fn sized(&self, who: &str, book: &str, size: &str) -> Sent {
        self.sent(who, &format!("{}?size={size}", cover(book)), None).await
    }

    fn kept(&self) -> Vec<PathBuf> {
        let dir = self.home.house.server.prepare.dirs.sized_covers();
        let Ok(folders) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        folders
            .flat_map(|folder| std::fs::read_dir(folder.unwrap().path()).unwrap())
            .map(|file| file.unwrap().path())
            .collect()
    }

    fn looked_at(&self, ago: i64) {
        for file in self.kept() {
            if file.extension().is_some_and(|kind| kind == "json") {
                let mut note: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
                note["at"] = json!(now() - ago);
                std::fs::write(file, note.to_string()).unwrap();
            }
        }
    }
}

fn cover(book: &str) -> String {
    format!("books/{}/cover", book.replace('/', "%2F"))
}

fn repainted(kavita: &FakeKavita, what: &str) {
    kavita.rearrange(|all| {
        for series in all {
            series.cover = [b"\x89PNG\r\n\x1a\n", what.as_bytes()].concat();
        }
    });
}

#[tokio::test]
async fn a_librarys_cover_comes_in_two_sizes_and_the_full_one_stays_as_it_was() {
    let (shelf, _kavita, book) = Shelf::linked().await;
    let bea = &shelf.home.bea;
    let full = shelf.sent(bea, &cover(&book), None).await;
    assert_eq!(full.header(header::CONTENT_TYPE), "image/png");
    assert_eq!(full.header(header::CACHE_CONTROL), "no-store");
    assert_eq!(full.header(header::ETAG), "");
    assert_eq!(shelf.kept().len(), 0);

    let mut tags = Vec::new();
    for size in ["small", "medium"] {
        let sent = shelf.sized(bea, &book, size).await;
        assert!(sent.says(&format!("{size} ")), "{size}: {}", sent.status);
        assert_eq!(sent.header(header::CONTENT_TYPE), "image/jpeg");
        assert_eq!(sent.header(header::CACHE_CONTROL), "private, no-cache");
        let tag = sent.header(header::ETAG).to_owned();
        let path = format!("{}?size={size}", cover(&book));
        for known in [tag.clone(), format!("\"other\", W/{tag}")] {
            let again = shelf.sent(bea, &path, Some(&known)).await;
            assert_eq!((again.status, again.bytes.len()), (304, 0));
            assert_eq!(again.header(header::ETAG), tag);
        }
        let other = shelf.sent(bea, &path, Some("\"other\"")).await;
        assert!(other.says(size));
        tags.push(tag);
    }
    assert_ne!(tags[0], tags[1]);
    assert_eq!(shelf.runs(), 1, "both sizes are made at once");
    for unknown in ["large", "", "Small"] {
        assert_eq!(shelf.sized(bea, &book, unknown).await.status, 422, "{unknown}");
    }
    assert_eq!(shelf.sent(bea, &cover(&book), None).await.bytes, full.bytes);
}

#[tokio::test]
async fn many_requests_at_once_fetch_and_make_a_cover_once() {
    let (shelf, kavita, book) = Shelf::linked().await;
    let before = kavita.covers_sent();
    let (ada, bea) = (&shelf.home.ada, &shelf.home.bea);
    let asked = (0..24).map(|n| shelf.sized([ada, bea][n % 2], &book, ["small", "medium"][n / 2 % 2]));
    let sent = futures_util::future::join_all(asked).await;
    assert!(sent.iter().all(|sent| sent.status == 200));
    assert_eq!((kavita.covers_sent() - before, shelf.runs()), (1, 1));
}

#[tokio::test]
async fn a_new_cover_in_the_library_replaces_the_kept_one() {
    let (shelf, kavita, book) = Shelf::linked().await;
    let ada = &shelf.home.ada;
    shelf.sized(ada, &book, "small").await;
    repainted(&kavita, "a red lamp");
    assert!(!shelf.sized(ada, &book, "small").await.says("a red lamp"));
    shelf
        .home
        .house
        .db
        .execute("UPDATE catalog_series SET changed_at='2027-01-01T00:00:00'", [])
        .unwrap();
    assert!(shelf.sized(ada, &book, "small").await.says("small "));
    assert!(shelf.sized(ada, &book, "medium").await.says("a red lamp"));

    repainted(&kavita, "a blue lamp");
    shelf.looked_at(700);
    assert!(shelf.sized(ada, &book, "small").await.says("a red lamp"));
    for _ in 0..200 {
        if shelf.sized(ada, &book, "small").await.says("a blue lamp") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(shelf.sized(ada, &book, "medium").await.says("a blue lamp"));

    repainted(&kavita, "a green lamp");
    shelf.looked_at(90_000);
    assert!(shelf.sized(ada, &book, "small").await.says("a green lamp"));
}

#[tokio::test]
async fn ones_own_cover_shows_in_every_size_at_once_and_leaves_with_it() {
    let (shelf, _kavita, book) = Shelf::linked().await;
    let home = &shelf.home;
    let found = shelf.sized(&home.bea, &book, "medium").await;
    home.chooses(&home.ada, &book, "a red lamp").await;
    for size in ["small", "medium"] {
        for who in [&home.ada, &home.bea] {
            let sent = shelf.sized(who, &book, size).await;
            assert!(sent.says(&format!("{size} drawn from a red lamp")));
        }
    }
    let beneath = format!("{}?of=found&size=medium", cover(&book));
    assert_eq!(shelf.sent(&home.bea, &beneath, None).await.bytes, found.bytes);
    home.chooses(&home.ada, &book, "a blue lamp").await;
    assert!(shelf.sized(&home.bea, &book, "small").await.says("a blue lamp"));
    assert_eq!(home.takes_back(&home.ada, &book).await.status, 200);
    assert_eq!(shelf.sized(&home.bea, &book, "medium").await.bytes, found.bytes);
    let drawn = format!("books/{}/drawn-cover", book.replace('/', "%2F"));
    assert_eq!(home.ask(&home.ada, "PUT", &drawn, Value::Null).await.status, 200);
    assert_eq!(shelf.sized(&home.bea, &book, "small").await.status, 404);
}

#[tokio::test]
async fn a_private_books_cover_stays_its_owners_in_every_size_and_goes_with_the_book() {
    let shelf = Shelf::of(Home::new().await);
    let home = &shelf.home;
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id").to_owned();
    home.chooses(&home.bea, &book, "a red lamp").await;
    let own = shelf.sized(&home.bea, &book, "small").await;
    assert!(own.says("a red lamp"));
    let tag = own.header(header::ETAG);
    let tv = home.tv("bea", '2');
    let screen = format!("display/covers/{}?size=small", book.replace('/', "%2F"));
    assert_eq!(shelf.sent(&tv, &screen, None).await.bytes, own.bytes);
    assert_eq!(shelf.sent(&tv, &screen, Some(tag)).await.status, 304);
    let path = format!("{}?size=small", cover(&book));
    for (name, who, digit) in [("ada", &home.ada, '1'), ("carl", &home.carl, '3')] {
        shelf.hides(who, &path, tag).await;
        shelf.hides(&home.tv(name, digit), &screen, tag).await;
    }
    assert_eq!(shelf.sent("", &screen, Some(tag)).await.status, 401);
    assert_ne!(shelf.kept(), Vec::<PathBuf>::new());
    home.remove(&home.bea, &item).await;
    assert_eq!(shelf.sized(&home.bea, &book, "small").await.status, 404);
    crate::api::adding::checking::tidy(&home.house.server).await;
    assert_eq!(shelf.kept(), Vec::<PathBuf>::new());
}

#[tokio::test]
async fn a_cover_that_cannot_be_made_smaller_is_sent_as_it_is() {
    let (shelf, kavita, book) = Shelf::linked().await;
    std::fs::write(shelf.helper.with_extension("breaks"), []).unwrap();
    let full = shelf.sent(&shelf.home.bea, &cover(&book), None).await;
    for size in ["small", "medium", "small"] {
        let sent = shelf.sized(&shelf.home.bea, &book, size).await;
        assert_eq!((sent.status, &sent.bytes), (200, &full.bytes));
        assert_eq!(sent.header(header::CONTENT_TYPE), "image/png");
    }
    assert_eq!(shelf.runs(), 1);
    std::fs::remove_file(&shelf.helper).unwrap();
    repainted(&kavita, "a red lamp");
    shelf.looked_at(90_000);
    assert!(shelf.sized(&shelf.home.bea, &book, "small").await.says("a red lamp"));
}

impl Home {
    fn tv(&self, name: &str, digit: char) -> String {
        let token = digit.to_string().repeat(43);
        self.house
            .db
            .execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,?)",
                params![
                    format!("00000000-0000-4000-8000-00000000000{digit}"),
                    self.id(name),
                    name,
                    verifier(&token).as_slice(),
                    now() + 10_000,
                    now()
                ],
            )
            .unwrap();
        format!("wordperch-display={token}")
    }
}
