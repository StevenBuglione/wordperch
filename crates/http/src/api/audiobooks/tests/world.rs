use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request, header};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use wordperch_content::audio::{Answer, AudioFormat};
use wordperch_content::audiobook::Recording;
use wordperch_content::helper::{Helper, JobResult, Limits, Reply};
use wordperch_folders_api::{Files, Folders as _};
use wordperch_library_api::members::Members as _;
use wordperch_store::now;

use crate::api::Api;
use crate::api::audiobooks::scanning;
use crate::api::served::tests::{api, migrated};
use crate::{Services, Tested};

pub(super) const ANN: &str = "00000000-0000-4000-8000-00000000000a";
pub(super) const BOB: &str = "00000000-0000-4000-8000-00000000000b";
pub(super) const TV: &str = "tv";
const DEVICE: &str = "00000000-0000-4000-8000-000000000001";
const ORIGIN: &str = "https://books.test";

pub(super) struct Sent {
    pub(super) status: u16,
    pub(super) headers: HeaderMap,
    pub(super) bytes: Vec<u8>,
}

impl Sent {
    pub(super) fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }

    pub(super) fn code(&self) -> (u16, String) {
        let code = self.json()["code"].as_str().unwrap_or_default().to_owned();
        (self.status, code)
    }

    pub(super) fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |value| value.to_str().unwrap())
    }
}

pub(super) struct World {
    pub(super) api: Arc<Api<Tested>>,
    pub(super) library: String,
    folder: PathBuf,
    _state: tempfile::TempDir,
}

fn token(who: &str) -> String {
    let last = who.chars().next_back().unwrap();
    last.to_string().repeat(43)
}

fn seed(db: &Connection) {
    db.execute_batch(
        "INSERT INTO installation VALUES(1,'installation','owner');
         INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://127.0.0.1:9');
         INSERT INTO library_active_source VALUES(1,'c1');",
    )
    .unwrap();
    let verifier = |who: &str| wordperch_crypto::tokens::verifier(&token(who));
    for (upstream, id) in [(1, ANN), (2, BOB)] {
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?1,'c1',?2,?1,x'01',1)",
            params![id, upstream],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,99999999999)",
            params![verifier(id).as_slice(), id],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
         VALUES(?1,?2,'Living room',?3,99999999999,5)",
        params![DEVICE, ANN, verifier(TV).as_slice()],
    )
    .unwrap();
}

pub(super) fn answers(isbn: Option<&str>) -> String {
    let told = Recording {
        format: Some(AudioFormat::Mp3),
        length_ms: Some(60_000),
        album: Some("The Tide".to_owned()),
        author: Some("A. Writer".to_owned()),
        narrator: Some("N. Reader".to_owned()),
        cover: true,
        isbn: isbn.map(str::to_owned),
        ..Recording::default()
    };
    let done = |result| serde_json::to_string(&Reply::Done { result }).unwrap();
    let recordings = done(JobResult::Audiobook {
        recordings: vec![Some(told), None],
    });
    let (before, after) = recordings.split_once(",null").unwrap();
    let (start, told) = before.split_once('[').unwrap();
    let drawn = done(JobResult::Audio(Answer::Cover(true)));
    format!(
        r#"#!/bin/sh
read -r asked
case "$asked" in
*audio-cover*)
  output=${{asked#*'"output":"'}}
  output=${{output%%'"'*}}
  printf 'drawn' >"$output"
  printf '%s' '{drawn}' ;;
*)
  told='{told}'
  rest=${{asked#*/proc/}}
  while [ "$rest" != "${{rest#*/proc/}}" ]; do told="$told,"'{told}'; rest=${{rest#*/proc/}}; done
  printf '%s' '{start}['"$told"'{after}' ;;
esac
"#
    )
}

fn connected(tx: &rusqlite::Transaction<'_>, files: &Files, name: &str) -> wordperch_store::Result<String> {
    let id = <Tested as Services>::LibraryMembers::register(tx, name, name, "folder", now())?;
    <Tested as Services>::Folders::connect(tx, files.job(&id), name, false)?;
    Ok(id)
}

impl World {
    pub(super) async fn new() -> Self {
        let state = tempfile::tempdir().unwrap();
        seed(&migrated(state.path()));
        let program = state.path().join("answers");
        fs::write(&program, answers(None)).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let mut server = api(state.path(), true, None);
        server.config.identity.allow_http = true;
        server.config.origins = vec![ORIGIN.to_owned()];
        server.prepare.helper = Some(Helper::new(program, Limits::default()));
        let files = server.library_files();
        let folder = files.root.join("Listening");
        fs::create_dir_all(&folder).unwrap();
        let store = server.store().unwrap();
        let library = store.write(|tx| connected(tx, &files, "Listening")).unwrap();
        let world = Self {
            api: Arc::new(server),
            library,
            folder,
            _state: state,
        };
        world.put("Tide/1.mp3", &[1; 1000]);
        world.put("Tide/2.mp3", &(0..=255).cycle().take(200_000).collect::<Vec<u8>>());
        world.scan().await;
        world
    }

    pub(super) fn put(&self, path: &str, bytes: &[u8]) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub(super) fn take(&self, path: &str) {
        fs::remove_file(self.folder.join(path)).unwrap();
    }

    pub(super) fn connect(&self, name: &str, path: &str, bytes: &[u8]) {
        let files = self.api.library_files();
        let path = files.root.join(name).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        self.api
            .store()
            .unwrap()
            .write(|tx| connected(tx, &files, name))
            .unwrap();
    }

    pub(super) async fn renewed(&self, old: &Value) -> (String, Value) {
        for _ in 0..200 {
            let (id, book) = self.book().await;
            if book["version"] != old["version"] {
                return (id, book);
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("the library was not looked at again");
    }

    pub(super) async fn scan(&self) {
        assert!(!scanning::look(&self.api, self.library.clone()).await);
    }

    pub(super) fn limit(&self, reader: &str, libraries: &[&str]) {
        self.api
            .store()
            .unwrap()
            .write(|tx| {
                tx.execute(
                    "INSERT INTO reader_permission(principal_id,upload,metadata,libraries,updated_at) VALUES(?,0,0,?,1)",
                    params![reader, serde_json::to_string(libraries).unwrap()],
                )
                .map_err(wordperch_store::Error::from)
            })
            .unwrap();
    }

    pub(super) async fn send(&self, who: &str, verb: &str, path: &str, body: &Value, headers: &[(&str, &str)]) -> Sent {
        let cookie = if who == TV {
            "wordperch-display"
        } else {
            "wordperch-reader"
        };
        let mut request = Request::builder()
            .method(verb)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");
        if !who.is_empty() {
            request = request.header(header::COOKIE, format!("{cookie}={}", token(who)));
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let reply = Box::pin(self.api.serve(request.body(body).unwrap())).await.unwrap();
        let (parts, body) = reply.into_parts();
        Sent {
            status: parts.status.as_u16(),
            headers: parts.headers,
            bytes: axum::body::to_bytes(body, usize::MAX).await.unwrap().to_vec(),
        }
    }

    pub(super) async fn ask(&self, who: &str, path: &str) -> Sent {
        self.send(who, "GET", path, &Value::Null, &[]).await
    }

    pub(super) async fn get(&self, who: &str, path: &str) -> Value {
        let sent = self.ask(who, path).await;
        assert_eq!(sent.status, 200, "{path}: {}", sent.json());
        sent.json()
    }

    pub(super) async fn book(&self) -> (String, Value) {
        let listed = self.get(ANN, "me/audiobooks").await;
        assert_eq!(listed["total"], json!(1));
        let id = listed["audiobooks"][0]["id"].as_str().unwrap().to_owned();
        let book = self.get(ANN, &format!("me/audiobooks/{id}")).await;
        (id, book)
    }
}
