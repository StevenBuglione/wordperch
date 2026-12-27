use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use futures_util::StreamExt as _;
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_contract::contract::Method;
use wordperch_store::now;
use wordperch_testkit::book;

use super::Shelves;
use crate::api::signed_in::tests::ORIGIN;
use crate::api::tv::tests::{DEN, pair};

const TITLE: &str = "The Lantern Road";
const COVER: &str = "GIF89a a lantern";
const TEXT: &str = "is lit at dusk";
const WORDS: &str = "Zephyrine";
const MARKS: [&str; 5] = [TITLE, COVER, TEXT, WORDS, "The lamp"];
const JOB: &str = "00000000-0000-4000-8000-0000000000a1";
const NOTE: &str = "00000000-0000-4000-8000-0000000000b1";
const LATER_NOTE: &str = "00000000-0000-4000-8000-0000000000b2";
const CHAT: &str = "00000000-0000-4000-8000-0000000000c1";
const TASK: &str = "00000000-0000-4000-8000-0000000000d1";
const PAGE: &str = "00000000-0000-4000-8000-0000000000f1";
const STUDIED: &str = "00000000-0000-4000-8000-0000000000e1";
const QUIET: Duration = Duration::from_millis(400);
const KEPT: [&str; 6] = [
    "SELECT group_concat(id||principal_id||quote||body||revision) FROM reader_note",
    "SELECT group_concat(id||principal_id||excerpt||utf16_offset) FROM reader_bookmark",
    "SELECT group_concat(principal_id||edition_id||href||utf16_offset||revision) FROM reading_checkpoint",
    "SELECT group_concat(principal_id||href||start_utf16||end_utf16) FROM confirmed_reading_range",
    "SELECT group_concat(id||principal_id||content) FROM saved_study_note",
    "SELECT group_concat(id||principal_id||parts) FROM ai_message",
];
const THEIR_OWN: [&str; 20] = [
    "displayHighlights",
    "displayHome",
    "displayNotebook",
    "getNotesNoteRevisions",
    "listDisplayAiThreads",
    "listReaderAiThreads",
    "notePageMarkdown",
    "readDisplayAiTask",
    "readDisplayAiThread",
    "readReaderAiTask",
    "readReaderAiThread",
    "readerBookJournal",
    "readerExport",
    "readerHighlightExport",
    "readerHighlights",
    "readerHome",
    "readerNotePage",
    "readerNotePages",
    "readerNotebook",
    "readerNotebookHome",
];
const STILL_ANSWERS: [&str; 5] = [
    "displayBookMarks",
    "displayBookMusic",
    "getMeBookMusic",
    "readerBookJournal",
    "readerBookMarks",
];
const TOLD_BEFORE: [&str; 16] = [
    "bookCover",
    "bookDetail",
    "displayBookDetail",
    "displayBookNotes",
    "displaySearch",
    "getDisplayEditionsEditionSection",
    "getOriginalEpub",
    "listStudyNotes",
    "readTvSharedText",
    "readWebSharedText",
    "readerAiBookSpace",
    "readerBookmarks",
    "readerInbox",
    "readerSearch",
    "readerShelf",
    "readerXray",
];

struct Reading {
    shelves: Shelves,
    attic: String,
    cellar: String,
    phone: String,
    neighbour: String,
    tv: String,
    book: String,
    edition: String,
    href: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Said {
    status: u16,
    tells: Vec<&'static str>,
}

type Answers = BTreeMap<&'static str, (String, Said)>;

impl Reading {
    async fn new() -> Self {
        let shelves = Shelves::new();
        let about = format!("<dc:title>{TITLE}</dc:title><dc:creator>Mara Ellison</dc:creator>");
        let words = format!("The lamp of {TITLE} is lit at dusk. They lived in {TITLE}. ").repeat(40);
        let attic = shelves.shelved("Attic", &book::illustrated(&about, &words), None);
        let cellar = shelves.library("Cellar", "The Iron Gate", None);
        let phone = shelves.enroll("ada").await;
        let neighbour = shelves.enroll("bob").await;
        let tv = pair(&shelves.house, &phone, (DEN, "Den", 't'));
        let books = shelves.books(&phone).await;
        let book = books.into_iter().find(|(title, _)| title == TITLE).unwrap().1;
        let opened = shelves.prepares(&phone, &book).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        let edition = opened.body["editionId"].as_str().unwrap().to_owned();
        let first = "SELECT href FROM reading_resource WHERE edition_id=? AND length(text)>9 ORDER BY rowid LIMIT 1";
        let href = shelves.house.db.query_row(first, [&edition], |row| row.get(0)).unwrap();
        let reading = Self {
            shelves,
            attic,
            cellar,
            phone,
            neighbour,
            tv,
            book,
            edition,
            href,
        };
        reading.keeps_work().await;
        reading
    }

    async fn sends(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let reply = self.shelves.house.call(method, path, &self.phone, body).await;
        (reply.status, reply.body)
    }

    async fn adds(&self, id: &str, words: &str) -> (u16, Value) {
        let path = format!("books/{}/notes", self.book);
        let passage = "SELECT substr(text,5,10) FROM reading_resource WHERE edition_id=? AND href=?";
        let quote: String = self
            .shelves
            .house
            .db
            .query_row(passage, [&self.edition, &self.href], |row| row.get(0))
            .unwrap();
        let note = json!({ "id": id, "href": self.href, "start": 4, "end": 14, "quote": quote, "body": words });
        self.sends("POST", &path, note).await
    }

    async fn keeps_work(&self) {
        let ada = self.shelves.id("ada");
        let (status, note) = self.adds(NOTE, "Zephyrine asks why").await;
        assert!(status < 300, "{note}");
        let mark = json!({ "href": self.href, "offset": 0, "excerpt": "The lamp" });
        let (status, said) = self
            .sends("POST", &format!("books/{}/bookmarks", self.book), mark)
            .await;
        assert!(status < 300, "{said}");
        let place = json!({ "deviceId": DEN, "href": self.href, "offset": 4 });
        let (status, said) = self
            .sends("POST", &format!("editions/{}/display", self.edition), place)
            .await;
        assert!(status < 300, "{said}");
        let together = json!({ "deviceId": DEN, "href": self.href, "offset": 4, "wpm": 300 });
        let (status, said) = self
            .sends("POST", &format!("editions/{}/shared-reading", self.edition), together)
            .await;
        assert!(status < 300, "{said}");
        let (edition, href, book) = (&self.edition, &self.href, &self.book);
        let made = self.prompt();
        let said = json!([{ "type": "text", "text": "Zephyrine carries the lamp." }]).to_string();
        let change = |sql: &str, args: &[&dyn rusqlite::ToSql]| self.shelves.change(sql, args);
        change(
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES(?,?,?,4,1)",
            params![ada, edition, href],
        );
        change(
            "INSERT INTO confirmed_reading_range(principal_id,edition_id,href,start_utf16,end_utf16) VALUES(?,?,?,0,400)",
            params![ada, edition, href],
        );
        change(
            "INSERT INTO study_prompt_job(id,principal_id,owner_session,edition_id,href,profile,operation,state,result,
                expires_at,created_at) VALUES(?,?,x'00',?,?,'p','o','queued',NULL,?,1)",
            params![JOB, ada, edition, href, now() + 9000],
        );
        change(
            "INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at)
             VALUES(?,?,?,?,?,?,1)",
            params![STUDIED, ada, edition, href, JOB, made],
        );
        change(
            "INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,created_at,updated_at,last_line)
             VALUES(?,?,'Who is Zephyrine?','ask',?,?,1,1,'Zephyrine carries the lamp.')",
            params![CHAT, ada, book, TITLE],
        );
        change(
            "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,scope,created_at,seq)
             VALUES('m1',?,?,'assistant',?,'Zephyrine carries the lamp.','{}',1,1)",
            params![CHAT, ada, said],
        );
        change(
            "INSERT INTO notebook_page(id,principal_id,book_id,kind,author,title,title_by,title_revision,title_change,
                layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
             VALUES(?,?,?,'page','reader','Zephyrine page','reader',1,'c','plain','reader','c',1,1,1,'c')",
            params![PAGE, ada, book],
        );
        change(
            "INSERT INTO ai_task(id,principal_id,kind,status,origin,title,book_id,book_title,thread_id,started_at)
             VALUES(?,?,'ask','done','reader','Who is Zephyrine?',?,?,?,1)",
            params![TASK, ada, book, TITLE, CHAT],
        );
    }

    fn aimed(&self, path: &str) -> String {
        let id = if path.contains("/books/") {
            &self.book
        } else if path.contains("/threads/") {
            CHAT
        } else if path.contains("/tasks/") {
            TASK
        } else if path.contains("/study-jobs/") {
            JOB
        } else {
            "x"
        };
        let note = if path.contains("/study-notes/") { STUDIED } else { NOTE };
        let filled = path
            .replace("{edition}", &self.edition)
            .replace("{book}", &self.book)
            .replace("{note}", note)
            .replace("{page}", PAGE)
            .replace("{id}", id);
        let filled: Vec<_> = filled
            .split('/')
            .map(|part| if part.starts_with('{') { "x" } else { part })
            .collect();
        format!(
            "{}?href={}&query=lantern+road&words=lantern+road",
            filled.join("/"),
            self.href
        )
    }

    async fn asks(&self, path: &str, cookie: &str) -> Said {
        let sent = Request::builder()
            .uri(path)
            .header(header::ORIGIN, ORIGIN)
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let Ok(reply) = Box::pin(self.shelves.house.server.serve(sent)).await else {
            return Said {
                status: 0,
                tells: Vec::new(),
            };
        };
        let status = reply.status().as_u16();
        let mut stream = reply.into_body().into_data_stream();
        let mut bytes = Vec::new();
        while let Ok(Some(Ok(part))) = tokio::time::timeout(QUIET, stream.next()).await {
            bytes.extend_from_slice(&part);
        }
        let text = String::from_utf8_lossy(&bytes);
        let tells = MARKS.into_iter().filter(|mark| text.contains(mark)).collect();
        Said { status, tells }
    }

    async fn everything(&self) -> Answers {
        self.everything_for(&self.phone, &self.tv).await
    }

    async fn everything_for(&self, phone: &str, tv: &str) -> Answers {
        let mut answers = Answers::new();
        for (id, path) in self.reads() {
            let cookie = if path.starts_with("/api/v2/display") { tv } else { phone };
            let said = self.asks(&path, cookie).await;
            answers.insert(id, (path, said));
        }
        answers
    }

    fn reads(&self) -> Vec<(&'static str, String)> {
        let paths = wordperch_contract::operations::paths().into_iter();
        let everyones = paths.filter(|item| !item.path.contains("/admin/"));
        let operations = everyones.flat_map(|item| item.operations.iter().map(|operation| (item.path, operation)));
        operations
            .filter(|(_, operation)| matches!(operation.method, Method::Get))
            .map(|(path, operation)| (operation.id, self.aimed(path)))
            .collect()
    }

    async fn saves_the_place(&self, offset: i64, revision: i64) -> u16 {
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/editions/{}/progress", self.edition))
            .header(header::ORIGIN, ORIGIN)
            .header(header::COOKIE, &self.phone)
            .header(header::CONTENT_TYPE, "application/json")
            .header("WordPerch-Reader", self.shelves.id("ada"))
            .header("Idempotency-Key", format!("00000000-0000-4000-8000-{offset:012}"))
            .header(header::IF_MATCH, format!("\"{revision}\""))
            .body(Body::from(json!({ "href": self.href, "offset": offset }).to_string()))
            .unwrap();
        self.shelves.house.send(sent).await.status
    }

    fn prompt(&self) -> String {
        let made =
            json!({ "question": "Why Zephyrine?", "quote": "The lamp", "href": self.href, "start": 0, "end": 8 });
        made.to_string()
    }

    fn a_study_answer_comes_late(&self) {
        let answer = self.prompt();
        self.shelves.change(
            "UPDATE study_prompt_job SET state='succeeded',result=? WHERE id=?",
            [answer.as_str(), JOB],
        );
    }

    fn kept(&self) -> Vec<Option<String>> {
        KEPT.iter()
            .map(|sql| self.shelves.house.db.query_row(sql, [], |row| row.get(0)).unwrap())
            .collect()
    }
}

fn telling(answers: &Answers) -> BTreeSet<&'static str> {
    let told = answers.iter().filter(|(_, (_, said))| !said.tells.is_empty());
    told.map(|(id, _)| *id).collect()
}

fn answering(answers: &Answers, reading: &Reading) -> BTreeSet<&'static str> {
    let about = |path: &str| path.contains(&reading.book) || path.contains(&reading.edition);
    let answered = answers
        .iter()
        .filter(|(_, (path, said))| said.status < 300 && about(path));
    answered.map(|(id, _)| *id).collect()
}

fn anyone_elses(answers: &Answers) -> Vec<&'static str> {
    let told = answers.iter().filter(|(_, (_, said))| said.tells.contains(&WORDS));
    told.map(|(id, _)| *id).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_book_taken_away_leaves_only_the_readers_own_words_and_comes_back_whole() {
    let reading = Reading::new().await;
    let before = reading.everything().await;
    let missing: Vec<_> = TOLD_BEFORE
        .iter()
        .filter(|id| !telling(&before).contains(*id))
        .collect();
    assert!(missing.is_empty(), "{missing:?} {before:#?}");
    let neighbour = reading.everything_for(&reading.neighbour, "").await;
    assert_eq!(anyone_elses(&neighbour), [""; 0]);
    let broken: Vec<_> = before.iter().filter(|(_, (_, said))| said.status >= 500).collect();
    assert!(broken.is_empty(), "{broken:#?}");

    reading.shelves.only_sees("ada", &[&reading.cellar]);
    reading.a_study_answer_comes_late();
    let kept = reading.kept();
    let taken = reading.everything().await;
    assert_eq!(telling(&taken), BTreeSet::from(THEIR_OWN));
    assert_eq!(answering(&taken, &reading), BTreeSet::from(STILL_ANSWERS));
    for (id, (_, said)) in &taken {
        assert!(!said.tells.contains(&TEXT) && !said.tells.contains(&COVER), "{id}");
    }
    let (status, refused) = reading.adds(LATER_NOTE, "Zephyrine later").await;
    assert_eq!((status, &refused["code"]), (404, &json!("book_not_found")));
    assert_eq!(reading.saves_the_place(40, 1).await, 404);
    assert_eq!(reading.kept(), kept);
    assert_eq!(reading.everything_for(&reading.neighbour, "").await, neighbour);

    reading.shelves.only_sees("ada", &[&reading.attic, &reading.cellar]);
    let back = reading.everything().await;
    for (id, (_, said)) in before.iter().filter(|(_, (path, _))| !path.contains("/study-jobs")) {
        assert_eq!(&back[id].1, said, "{id}");
    }
    let late = |answers: &Answers| {
        let mut jobs = answers.values().filter(|(path, _)| path.contains(JOB));
        jobs.any(|(_, said)| said.tells.contains(&WORDS))
    };
    assert!(late(&back) && !late(&taken));
    for _ in 0..2 {
        let (status, note) = reading.adds(LATER_NOTE, "Zephyrine later").await;
        assert!(status < 300, "{note}");
        assert_eq!(reading.saves_the_place(40, 1).await, 200);
    }
    let count = |sql: &str| reading.shelves.house.count(sql);
    assert_eq!(count("SELECT count(*) FROM reader_note"), 2);
    assert_eq!(count("SELECT count(DISTINCT principal_id) FROM reader_note"), 1);
    assert_eq!(count("SELECT count(*) FROM reading_checkpoint"), 1);
    assert_eq!(count("SELECT utf16_offset FROM reading_checkpoint"), 40);
    let neighbour = reading.everything_for(&reading.neighbour, "").await;
    assert_eq!(anyone_elses(&neighbour), [""; 0]);
}
