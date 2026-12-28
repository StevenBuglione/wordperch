use std::sync::{Arc, Weak};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use wordperch_content::blocks::reading_blocks;
use wordperch_content::contents::{Contents, PageMark};
use wordperch_intelligence_api::spaces::Ledgers;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER};

use super::super::super::super::Api;
use super::super::super::super::ai_accounts::{Held, may_use_ai};
use super::super::super::super::ai_turns::Desk;
use super::super::super::super::helpers;
use super::super::super::super::note_pages;
use super::super::super::super::prepare::contents::tests::keep;
use super::super::super::super::served::tests::api;
use super::super::super::{route, serve};
use super::script::{Script, Step, entry};
use crate::{Services as _, Tested};

pub(in crate::api) const BOOK: &str = "work-lantern";
pub(in crate::api) const OTHER_BOOK: &str = "work-river";
pub(in crate::api) const ANN: &str = "r1";
pub(in crate::api) const BOB: &str = "r2";
pub(in crate::api) const ORIGIN: &str = "https://books.test";

pub(in crate::api) struct World {
    pub(in crate::api) api: Arc<Api<Tested>>,
    pub(in crate::api) db: Connection,
    pub(in crate::api) script: Arc<Script>,
    _kavita: FakeKavita,
    _state: tempfile::TempDir,
}

pub(in crate::api) fn cookie_of(reader: &str) -> String {
    if reader == ANN { "A" } else { "B" }.repeat(43)
}

pub(in crate::api) fn lines(line: &str, times: usize) -> String {
    let lines: Vec<String> = (1..=times).map(|n| line.replace('#', &n.to_string())).collect();
    lines.join("\n\n")
}

pub(in crate::api) fn first_text() -> [(&'static str, String); 3] {
    [
        (
            "one",
            lines("Step #: Mara walked past the stones while the lantern swung.", 80),
        ),
        ("two", lines("Gate #: today Jory Vale rang the ferry bell # times.", 80)),
        ("three", lines("Secret #: Mara lost the lantern to Corvane.", 80)),
    ]
}

fn seed(db: &Connection, base: &str, keys: [(&str, i64, &[u8]); 2]) {
    db.execute_batch(&format!(
        "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{base}');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_series(id) VALUES('{BOOK}'),('{OTHER_BOOK}');
         INSERT INTO library_copy VALUES('{BOOK}','{BOOK}','c1','10','101','origin',0,NULL);
         INSERT INTO library_copy VALUES('{OTHER_BOOK}','{OTHER_BOOK}','c1','11','111','origin',0,NULL);"
    ))
    .unwrap();
    for (id, upstream, key) in keys {
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'c1',?,?,?,1)",
            params![id, upstream, id, key],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,99999999999)",
            params![wordperch_crypto::tokens::verifier(&cookie_of(id)).as_slice(), id],
        )
        .unwrap();
    }
}

fn wide(number: usize) -> i64 {
    i64::try_from(number).unwrap()
}

pub(in crate::api) fn scripted(mut server: Api<Tested>, script: &Arc<Script>) -> Arc<Api<Tested>> {
    Arc::new_cyclic(|weak: &Weak<Api<Tested>>| {
        let desk = Arc::new(Desk(Weak::clone(weak)));
        let supplied = Arc::new(wordperch_plugins::harness::Installed::new(None));
        let accounts = Tested::ai_accounts(
            server.store().unwrap(),
            Arc::new(|| None),
            None,
            supplied,
            wordperch_providers_api::accounts::Setup {
                openrouter_api: String::new(),
                turns: desk,
                earlier: None,
                may_use_ai: may_use_ai(weak),
            },
        )
        .adding(entry("small", true, script, Weak::clone(weak)))
        .adding(entry("large", true, script, Weak::clone(weak)))
        .adding(entry("strict", false, script, Weak::clone(weak)))
        .adding(entry("paid", true, script, Weak::clone(weak)));
        server.ai_accounts = Held::holding(accounts);
        server
    })
}

impl World {
    pub(in crate::api) fn new() -> Self {
        Self::set_up(|_| ())
    }

    pub(in crate::api) fn set_up(change: impl FnOnce(&mut Api<Tested>)) -> Self {
        let state = tempfile::tempdir().unwrap();
        wordperch_store::migrate(state.path(), &state.path().join("assets")).unwrap();
        let db = Connection::open(state.path().join(wordperch_store::DATABASE_FILE)).unwrap();
        wordperch_store::filing::register(&db).unwrap();
        let kavita = FakeKavita::start().unwrap();
        let keyset = wordperch_crypto::tink::Keyset::generate().unwrap();
        let sealed = |reader: &str, id: i64, secret: &str| {
            let aad = wordperch_crypto::aad::kavita_key("c1", reader, &id.to_string());
            keyset.aead().unwrap().encrypt(secret.as_bytes(), &aad).unwrap()
        };
        let (ann, bob) = (i64::from(READER.id), i64::from(OWNER.id));
        let keys = [sealed(ANN, ann, READER.secret), sealed(BOB, bob, OWNER.secret)];
        keyset.write_new(&state.path().join("key")).unwrap();
        let readers = [(ANN, ann, keys[0].as_slice()), (BOB, bob, keys[1].as_slice())];
        seed(&db, kavita.base().trim_end_matches('/'), readers);
        let mut server = api(state.path(), true, None);
        server.config.identity.allow_http = true;
        server.config.intelligence.ai_providers = true;
        server.config.ai.providers.claude = true;
        server.config.origins = vec![ORIGIN.to_owned()];
        change(&mut server);
        let script = Arc::<Script>::default();
        let api = scripted(server, &script);
        let world = Self {
            api,
            db,
            script,
            _kavita: kavita,
            _state: state,
        };
        world.edition("e1", BOOK, &first_text());
        world.edition("e2", OTHER_BOOK, &first_text());
        world
    }

    pub(in crate::api) fn titled(&self, edition: &str, titles: &[(&str, &str)]) {
        let digest = "a".repeat(64);
        let source = "UPDATE reading_edition SET source_sha256=? WHERE id=?";
        self.db.execute(source, [digest.as_str(), edition]).unwrap();
        let places: Vec<(String, usize)> = titles.iter().map(|(href, _)| ((*href).to_owned(), 0)).collect();
        let marks = titles.iter().enumerate().map(|(page, (_, title))| PageMark {
            title: (*title).to_owned(),
            parent: None,
            page: Some(page),
        });
        keep(&self.api, &digest, &Contents::paged(&places, marks.collect()));
    }

    pub(in crate::api) fn edition(&self, id: &str, book: &str, sections: &[(&str, String)]) {
        self.db
            .execute(
                "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES(?1,?2,?1,'v')",
                [id, book],
            )
            .unwrap();
        for (spine, (href, text)) in sections.iter().enumerate() {
            self.db
                .execute(
                    "INSERT INTO reading_resource VALUES(?,?,?,'x')",
                    [id, *href, text.as_str()],
                )
                .unwrap();
            self.blocks(id, wide(spine), (href, text));
            self.db
                .execute(
                    "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
                     VALUES(?1,?2,0,length(?3),?4,1,1,0)",
                    params![id, *href, text.as_str(), wide(spine) + 1],
                )
                .unwrap();
        }
    }

    pub(in crate::api) fn rewrite(&self, edition: &str, book: &str, sections: &[(&str, String)]) {
        self.db.pragma_update(None, "foreign_keys", false).unwrap();
        for table in ["reading_block", "reading_resource", "reading_chapter"] {
            let sql = format!("DELETE FROM {table} WHERE edition_id=?");
            self.db.execute(&sql, [edition]).unwrap();
        }
        self.db
            .execute("DELETE FROM reading_edition WHERE id=?", [edition])
            .unwrap();
        self.edition(edition, book, sections);
        self.db.pragma_update(None, "foreign_keys", true).unwrap();
    }

    fn blocks(&self, edition: &str, spine: i64, (href, text): (&str, &str)) {
        let sql = "INSERT INTO reading_block VALUES(?1,?2,?3,?4,?5,?6,'x')";
        for block in reading_blocks([(href, text)]) {
            let name = format!("{href}-{}", block.start);
            let row = params![edition, name, href, spine, wide(block.start), wide(block.end)];
            self.db.execute(sql, row).unwrap();
        }
    }

    pub(in crate::api) fn open_at(&self, reader: &str, edition: &str, href: &str, offset: i32) {
        self.db
            .execute(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES(?,?,?,?,1)
                    ON CONFLICT DO UPDATE SET href=excluded.href, utf16_offset=excluded.utf16_offset, revision=revision+1",
                params![reader, edition, href, offset],
            )
            .unwrap();
    }

    pub(in crate::api) fn read(&self, reader: &str, edition: &str, href: &str, end: i32) {
        self.db
            .execute(
                "INSERT OR REPLACE INTO confirmed_reading_range VALUES(?,?,?,0,?)",
                params![reader, edition, href, end],
            )
            .unwrap();
        self.open_at(reader, edition, href, end);
    }

    pub(in crate::api) async fn send(
        &self,
        reader: &str,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> (u16, Value) {
        let local = path.split('?').next().unwrap();
        let request = Request::builder()
            .method(method.clone())
            .uri(format!("/api/v2/{path}"))
            .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(reader)))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let reply = if let Some(page) = note_pages::route(&method, local) {
            Box::pin(note_pages::serve(&self.api, request, page)).await.unwrap()
        } else if let Some(page) = helpers::route(&method, local) {
            Box::pin(helpers::serve(&self.api, request, page)).await.unwrap()
        } else {
            let route = route(&method, local).unwrap_or_else(|| panic!("no route for {path}"));
            Box::pin(serve(&self.api, request, route)).await.unwrap()
        };
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub(in crate::api) async fn get(&self, reader: &str, path: &str) -> Value {
        let (status, body) = self.send(reader, Method::GET, path, None).await;
        assert_eq!(status, 200, "{path}: {body}");
        body
    }

    pub(in crate::api) async fn space(&self, reader: &str) -> Value {
        self.get(reader, &format!("me/ai/books/{BOOK}/space")).await
    }

    pub(in crate::api) async fn chat_about(&self, reader: &str, book: Option<&str>) -> String {
        let (status, made) = self
            .send(
                reader,
                Method::POST,
                "me/ai/threads",
                Some(&json!({"mode": "ask", "book": book})),
            )
            .await;
        assert_eq!(status, 200, "{made}");
        made["id"].as_str().unwrap().to_owned()
    }

    pub(in crate::api) async fn chat(&self, reader: &str) -> String {
        self.chat_about(reader, Some(BOOK)).await
    }

    pub(in crate::api) async fn ask_model(
        &self,
        model: &str,
        reader: &str,
        thread: &str,
        text: &str,
        steps: Vec<Step>,
    ) -> Value {
        let choice = json!({"account": format!("account:{model}")});
        self.sent(reader, thread, json!({"text": text, "choice": choice}), steps)
            .await
    }

    pub(in crate::api) async fn ask_with(
        &self,
        reader: &str,
        thread: &str,
        text: &str,
        context: Value,
        steps: Vec<Step>,
    ) -> Value {
        let choice = json!({"account": "account:small"});
        let input = json!({"text": text, "choice": choice, "context": context});
        self.sent(reader, thread, input, steps).await
    }

    async fn sent(&self, reader: &str, thread: &str, input: Value, steps: Vec<Step>) -> Value {
        self.post(reader, thread, input, steps).await;
        self.answered(reader, thread).await
    }

    pub(in crate::api) async fn begin(&self, reader: &str, thread: &str, text: &str, steps: Vec<Step>) {
        let input = json!({"text": text, "choice": {"account": "account:small"}});
        self.post(reader, thread, input, steps).await;
    }

    async fn post(&self, reader: &str, thread: &str, mut input: Value, steps: Vec<Step>) {
        self.script.steps.lock().unwrap().extend(steps);
        self.script.told.lock().unwrap().clear();
        input["operationId"] = wordperch_store::uuid().unwrap().into();
        let path = format!("me/ai/threads/{thread}");
        let (status, sent) = self
            .send(reader, Method::POST, &format!("{path}/messages"), Some(&input))
            .await;
        assert_eq!(status, 200, "{sent}");
    }

    pub(in crate::api) async fn answered(&self, reader: &str, thread: &str) -> Value {
        let path = format!("me/ai/threads/{thread}");
        for _ in 0..500 {
            let page = self.get(reader, &path).await;
            if page["thread"]["liveTask"].is_null() {
                assert!(
                    self.script.steps.lock().unwrap().is_empty(),
                    "the model was asked: {page}"
                );
                return page["messages"].as_array().unwrap().last().unwrap().clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the answer never came");
    }

    pub(in crate::api) async fn ask(&self, reader: &str, thread: &str, text: &str, steps: Vec<Step>) -> Value {
        self.ask_model("small", reader, thread, text, steps).await
    }

    pub(in crate::api) async fn told(&self, reader: &str, tool: &'static str, arguments: Value) -> Value {
        let thread = self.chat(reader).await;
        self.ask(
            reader,
            &thread,
            "What did we say before?",
            vec![Step::Call(tool, arguments)],
        )
        .await;
        self.last_told()
    }

    pub(in crate::api) fn last_told(&self) -> Value {
        self.script.told.lock().unwrap().last().cloned().unwrap_or_default()
    }

    pub(in crate::api) fn known(&self) -> Option<String> {
        self.script.asked.lock().unwrap().last().unwrap().known.clone()
    }

    pub(in crate::api) fn notes(&self) -> Option<String> {
        self.script.asked.lock().unwrap().last().unwrap().notes.clone()
    }

    pub(in crate::api) fn requests(&self) -> usize {
        self.script.asked.lock().unwrap().len()
    }

    pub(in crate::api) fn count(&self, sql: &str) -> i64 {
        self.db.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    pub(in crate::api) fn old_chat(&self, reader: &str, id: &str, question: &str, answer: &str) {
        self.db
            .execute(
                "INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,created_at,updated_at,last_line)
                    VALUES(?1,?2,?3,'ask',?4,'The Lantern',1,1,?5)",
                params![id, reader, question, BOOK, answer],
            )
            .unwrap();
        for (seq, role, text, scope) in [(1, "reader", question, None), (2, "assistant", answer, Some("{}"))] {
            self.db
                .execute(
                    "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,scope,created_at,seq)
                        VALUES(?1||'-'||?2,?1,?3,?4,?5,?6,?7,?2,?2)",
                    params![
                        id,
                        seq,
                        reader,
                        role,
                        json!([{"type": "text", "text": text}]).to_string(),
                        text,
                        scope
                    ],
                )
                .unwrap();
        }
    }

    pub(in crate::api) fn unanswered(&self, reader: &str, id: &str, question: &str, at: i64) {
        self.db
            .execute(
                "INSERT OR IGNORE INTO ai_thread(id,principal_id,title,mode,book_id,book_title,created_at,updated_at)
                    VALUES(?1,?2,?3,'ask',?4,'The Lantern',?5,?5)",
                params![id, reader, question, BOOK, at],
            )
            .unwrap();
        self.db
            .execute(
                "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq)
                    VALUES(?1||'-now',?1,?2,'reader',?3,?4,?5,9)",
                params![
                    id,
                    reader,
                    json!([{"type": "text", "text": question}]).to_string(),
                    question,
                    at
                ],
            )
            .unwrap();
    }

    pub(in crate::api) fn many_chats(&self, reader: &str, count: i64) {
        self.db.execute_batch("BEGIN").unwrap();
        for n in 1..=count {
            let id = format!("many-{n:03}");
            let question = format!("Chat {n}");
            let answer = format!(
                "Answer {n}: the lantern swung. {}",
                "It was dark by the river. ".repeat(20)
            );
            self.old_chat(reader, &id, &question, &answer);
            for table in [
                "UPDATE ai_thread SET updated_at=?1 WHERE id=?2",
                "UPDATE ai_message SET created_at=?1 WHERE thread_id=?2",
            ] {
                self.db.execute(table, params![n * 1_000, id]).unwrap();
            }
        }
        self.db.execute_batch("COMMIT").unwrap();
    }

    pub(in crate::api) fn many_items(&self, reader: &str, count: i64) {
        self.db.execute_batch("BEGIN").unwrap();
        for n in 1..=count {
            self.db
                .execute(
                    "INSERT INTO ai_memory(id,principal_id,space,space_id,kind,text,learned,created_at,updated_at)
                        VALUES('item-'||?1,?2,'book',?3,'view',?4,?4,?1,?1)",
                    params![n, reader, BOOK, format!("Wonders about sign number {n} on the wall.")],
                )
                .unwrap();
            self.db
                .execute(
                    "INSERT INTO ai_memory_source SELECT 'item-'||?1, id FROM ai_message WHERE principal_id=?2
                        AND role='reader' ORDER BY (seq*31+?1)%7, id LIMIT 1",
                    params![n, reader],
                )
                .unwrap();
            self.db
                .execute(
                    "INSERT INTO ai_place VALUES('item','item-'||?1,'e1',0,1,1,?2)",
                    params![n, BOOK],
                )
                .unwrap();
        }
        self.db.execute_batch("COMMIT").unwrap();
    }

    pub(in crate::api) fn ledgers(&self) -> &Ledgers {
        &self.api.ledgers
    }

    pub(in crate::api) fn follow(&self, reader: &str) -> impl Future<Output = Vec<Value>> {
        let mut feed = self.api.threads().unwrap().tasks().subscribe(reader).unwrap();
        async move {
            use wordperch_intelligence_api::tasks::wire::{Mode, Wire as _};
            let mut events = Vec::new();
            while let Ok(Some(event)) = tokio::time::timeout(Duration::from_millis(200), feed.next()).await {
                events.push(event.wire(Mode::Full));
            }
            events
        }
    }
}

pub(in crate::api) fn text_of(message: &Value) -> String {
    let parts = message["parts"].as_array().unwrap().iter();
    let texts = parts.filter(|part| part["type"] == "text");
    texts
        .map(|part| part["text"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(in crate::api) fn citations(message: &Value) -> Vec<Value> {
    let parts = message["parts"].as_array().unwrap().iter();
    parts
        .filter(|part| part["origin"] == "chat" || part["origin"] == "note")
        .cloned()
        .collect()
}
