use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use rusqlite::{Connection, params};
use serde_json::Value;
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_crypto::tokens::verifier;
use wordperch_reading::position::{self, Saved};
use wordperch_reading::prepared::{self, Contents, Section};
use wordperch_store::now;

use crate::api::Api;
use crate::api::served::tests::{api, migrated};

const ORIGIN: &str = "https://reader.example.test";
const LIBRARY_DOWN: &str = "http://127.0.0.1:1";

struct Away {
    server: Arc<Api<crate::Tested>>,
    db: Connection,
    cookie: String,
    old: String,
    new: String,
    _state: tempfile::TempDir,
}

fn digest(text: &str) -> String {
    use sha2::Digest as _;
    wordperch_content::blocks::hex(&sha2::Sha256::digest(text.as_bytes()))
}

fn stored(db: &Connection, editions: &Value, id: &str) -> String {
    let sections: Vec<Section> = editions[id]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let text = s["canonicalText"].as_str().unwrap();
            Section {
                href: s["file"].as_str().unwrap().to_owned(),
                text: text.to_owned(),
                sha256: digest(text),
            }
        })
        .collect();
    let blocks = wordperch_content::blocks::reading_blocks(sections.iter().map(|s| (s.href.as_str(), s.text.as_str())));
    let contents = Contents {
        sections: &sections,
        blocks: &blocks,
        metadata: "{}",
    };
    prepared::store(db, id, "book", &digest(id), "wp-epub-text-1", &contents).unwrap()
}

impl Away {
    fn new() -> Self {
        let state = tempfile::tempdir().unwrap();
        let db = migrated(state.path());
        let keyset = wordperch_crypto::tink::Keyset::generate().unwrap();
        let sealed = keyset
            .aead()
            .unwrap()
            .encrypt(
                b"synthetic-kavita-key",
                &wordperch_crypto::aad::kavita_key("c1", "ann", "5"),
            )
            .unwrap();
        keyset.write_new(&state.path().join("key")).unwrap();
        db.execute_batch(&format!(
            "INSERT INTO installation(singleton,id) VALUES (1,'test-installation');
             INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{LIBRARY_DOWN}');
             INSERT INTO library_active_source VALUES(1,'c1');
             INSERT INTO library_series(id) VALUES('book');
             INSERT INTO library_copy VALUES('book','book','c1','10','101','origin',0,NULL);"
        ))
        .unwrap();
        let token = "a".repeat(43);
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ann','c1',5,'Ann',?,1)",
            [sealed],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,'ann',?)",
            params![verifier(&token).as_slice(), now() + 86_400],
        )
        .unwrap();
        db.execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES('sofa','ann','Sofa',?,?,?)",
            params![verifier(&token).as_slice(), now() + 86_400, now()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO offline_access(principal_id,work_id,title,confirmed_at) VALUES('ann','book','The Harbor',?)",
            [now()],
        )
        .unwrap();
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/reading.json");
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
        let old = stored(&db, &fixture["editions"], "old");
        let new = stored(&db, &fixture["editions"], "new");
        let mut server = api(state.path(), true, None);
        server.config.identity.allow_http = true;
        server.config.origins.push(ORIGIN.to_owned());
        let originals = server.prepare.dirs.originals();
        std::fs::create_dir_all(&originals).unwrap();
        std::fs::write(originals.join(format!("{}.epub", digest("new"))), b"kept").unwrap();
        Self {
            server: Arc::new(server),
            db,
            cookie: format!("wordperch-reader={token}; wordperch-display={token}"),
            old,
            new,
            _state: state,
        }
    }

    fn read_to(&self, edition: &str, href: &str, offset: i32) {
        let known = position::checkpoint(&self.db, "ann", edition)
            .unwrap()
            .map_or(0, |c| c.revision);
        let request = CheckpointRequest {
            href: href.into(),
            offset,
            device: None,
            reading: Reading::default(),
        };
        let saved = position::save(
            &self.db,
            "ann",
            edition,
            &format!("operation-{edition}-{known}-{offset}"),
            known,
            &request,
        )
        .unwrap();
        assert!(matches!(saved, Saved::Saved(_)), "{saved:?}");
    }

    fn place(&self) -> Option<(String, i32)> {
        position::checkpoint(&self.db, "ann", &self.new)
            .unwrap()
            .map(|c| (c.href, c.offset))
    }

    async fn notice(&self) -> Option<String> {
        let phone = self.opened("/api/v2/books/book/prepare").await;
        let tv = self.opened("/api/v2/display/books/book/open").await;
        assert_eq!(tv, phone, "the TV says what the phone says");
        phone
    }

    async fn opened(&self, path: &str) -> Option<String> {
        let sent = Request::builder()
            .method("POST")
            .uri(path)
            .header(header::ORIGIN, ORIGIN)
            .header(header::COOKIE, &self.cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.server.serve(sent)).await.unwrap();
        let status = reply.status();
        let body = to_bytes(reply.into_body(), 262_144).await.unwrap();
        let copy: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{copy}");
        assert_eq!(copy["editionId"], self.new.as_str());
        copy["placeNotice"].as_str().map(str::to_owned)
    }
}

#[tokio::test]
async fn a_kept_copy_says_the_place_came_from_another_edition_until_one_is_saved() {
    let away = Away::new();
    away.read_to(&away.old, "old-2.xhtml", 65);
    for _ in 0..2 {
        assert_eq!(away.notice().await.as_deref(), Some("another_edition"));
        assert_eq!(away.place(), Some(("chapter-2.xhtml".to_owned(), 0)));
    }
    away.read_to(&away.new, "chapter-2.xhtml", 12);
    assert_eq!(away.notice().await, None);
    assert_eq!(away.place(), Some(("chapter-2.xhtml".to_owned(), 12)));
}

#[tokio::test]
async fn a_kept_copy_without_the_chapter_opens_at_the_start_and_says_so() {
    let away = Away::new();
    away.read_to(&away.old, "old-3.xhtml", 10);
    for _ in 0..2 {
        assert_eq!(away.notice().await.as_deref(), Some("another_edition"));
        assert_eq!(away.place(), None);
    }
    away.read_to(&away.new, "front.xhtml", 0);
    assert_eq!(away.notice().await, None);
}

#[tokio::test]
async fn a_kept_copy_with_the_exact_place_opens_there_and_says_nothing() {
    let away = Away::new();
    assert_eq!(away.notice().await, None, "a book not read before");
    away.read_to(&away.old, "old-2.xhtml", 12);
    assert_eq!(away.notice().await, None);
    assert_eq!(away.place(), Some(("chapter-2.xhtml".to_owned(), 12)));
}
