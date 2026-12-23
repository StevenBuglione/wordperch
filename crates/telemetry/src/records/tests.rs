use std::io::Read as _;
use std::os::unix::fs::PermissionsExt as _;

use wordperch_signals::device::{App, Happened, Reported, Stack, Trouble, error_type, platform};
use wordperch_signals::event::{Failed, Job, Outcome, Request, Seen, Tool};
use wordperch_signals::record::Reporter;
use wordperch_signals::turn::{Asked, Begun, Ended, Turn};
use wordperch_signals::{Development, Label, Name, Trace, development};

use super::*;

const IDLE: Gauges = Gauges {
    free: Some(1 << 40),
    queued: Some(0),
};

const BOOK: &str = "Call me Ishmael, said the narrator";
const SECRETS: [&str; 5] = [
    "hunter2-Correct-Horse",
    "sk-ant-api03-Zx81kQm20PvLr7TtYw55",
    "wp_reader_9fK2mQ7xT4vB8nL1",
    "s3ss10nC00kieValue99",
    "BDWP-HJKM",
];

fn planted() -> String {
    let [password, key, token, cookie, code] = SECRETS;
    format!(
        "{BOOK}. password={password} x-api-key: {key} Authorization: Bearer {token}\nCookie: wordperch-reader={cookie}\npairing code {code}"
    )
}

fn now() -> i64 {
    wordperch_signals::record::now()
}

struct Lab {
    folder: tempfile::TempDir,
    kept: Kept,
}

fn lab() -> Lab {
    let folder = tempfile::tempdir().unwrap();
    let kept = Kept::open(folder.path(), "2.0.0").unwrap();
    Lab { folder, kept }
}

impl Lab {
    fn collect(&self) -> Option<Batch> {
        self.kept.collect(now(), IDLE).unwrap()
    }

    fn file(&self, content_of: Option<&str>) -> String {
        let mut out = Vec::new();
        self.kept.file(content_of, None, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn on_disk(&self) -> Vec<u8> {
        let mut all = Vec::new();
        for entry in fs::read_dir(self.folder.path()).unwrap() {
            fs::File::open(entry.unwrap().path())
                .unwrap()
                .read_to_end(&mut all)
                .unwrap();
        }
        all
    }

    fn size(&self) -> u64 {
        fs::read_dir(self.folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .sum()
    }
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|part| part == text.as_bytes())
}

fn develop(readers: &[&str]) {
    hub::develop(readers.iter().map(|reader| ((*reader).to_owned(), i64::MAX)));
}

fn request(trace: &Trace, status: u16) -> Request<'_> {
    Request {
        trace,
        method: Label::new("GET"),
        route: Label::new("/api/v2/search"),
        status,
        took: Duration::from_millis(12),
    }
}

fn reported(reader: &str) -> Reported {
    Reported {
        from: Reporter {
            reader: reader.into(),
            device: "phone".into(),
        },
        app: App {
            platform: platform("ios"),
            version: Name::of("2.0.0"),
            system: Name::of("26.1"),
            model: Name::of("iPhone17,1"),
        },
        at: now(),
        trace: None,
        span: None,
        screen: None,
        happened: Happened::Trouble {
            what: Trouble::Crash,
            error: error_type("StateError"),
            stack: Stack::parse(&[
                planted(),
                "#0 main (package:wordperch_playground/main.dart:3:1)".to_owned(),
            ]),
            took: None,
        },
    }
}

fn everything(reader: &str) {
    let trace = Trace::fresh();
    if let Some(development) = development(reader) {
        trace.develop(development);
    }
    let text = planted();
    trace.clone().within(|| {
        hub::send(request(&trace, 500));
        if let Some(development) = trace.development() {
            hub::send(Seen {
                request: request(&trace, 500),
                development,
                path: "/api/v2/search",
                searched: Some(&text),
            });
            hub::send(Failed::of(development, "search", &text));
            hub::send(reported(reader).told(development, &text));
        }
        hub::send(reported(reader));
        hub::send(Job {
            job: Label::new("backup"),
            outcome: Outcome::Failed,
            reason: Some(wordperch_signals::fault::of(&text)),
            took: Duration::from_secs(1),
        });
        let turn = Turn::begin(Begun {
            id: "turn",
            reader: Some(reader),
            task: "ask",
            book: Some("b1"),
            thread: Some("chat"),
        });
        turn.asked(Asked {
            provider: "claude",
            model: Some(&text),
            question: Some(&text),
            passages: std::slice::from_ref(&text),
            earlier: &text,
            about: Some(&text),
            known: Some(&text),
            tools: &[],
            language: "en",
        });
        turn.sent();
        Tool {
            tool: Label::new("search"),
            outcome: Outcome::Failed,
            took: Duration::from_millis(4),
            arguments: &text,
            result: &text,
        }
        .send(Some(turn.trace()));
        turn.thought(&text);
        turn.said(&text);
        turn.failed(&text);
        turn.ended(Ended {
            provider: Some("claude"),
            model: Some(&text),
            outcome: Outcome::Done,
            problem: Some(&text),
            passages: 1,
            notes: 1,
        });
    });
}

#[test]
fn the_everyday_level_holds_no_reading_content_and_no_secret_anywhere() {
    let lab = lab();
    hub::export(true);
    everything("ann");
    let batch = lab.collect().unwrap();
    let sent: Vec<u8> = batch.parts().flat_map(|(_, body)| body).collect();
    let file = lab.file(None);
    assert!(file.contains("device_crash") && file.contains("\"job\""));
    assert!(holds(&sent, "wordperch-app") && holds(&sent, "resourceSpans"));
    for planted in SECRETS.iter().chain(&["Ishmael", "narrator"]) {
        assert!(!holds(file.as_bytes(), planted), "the file holds {planted}");
        assert!(!holds(&lab.on_disk(), planted), "the disk holds {planted}");
        assert!(!holds(&sent, planted), "the collector was sent {planted}");
    }
    assert!(
        !holds(&sent, "ann") && !file.contains("\"ann\""),
        "a reader's id leaves"
    );
}

#[test]
fn development_mode_holds_content_but_never_a_secret_and_never_sends_it() {
    let lab = lab();
    hub::export(true);
    develop(&["ann"]);
    everything("ann");
    everything("bo");
    let batch = lab.collect().unwrap();
    let sent: Vec<u8> = batch.parts().flat_map(|(_, body)| body).collect();
    assert!(!holds(&sent, "Ishmael"), "content goes to no collector");
    assert!(!lab.file(None).contains("Ishmael"), "content is asked for on purpose");
    assert!(
        !lab.file(Some("bo")).contains("Ishmael"),
        "the second reader's is not kept"
    );
    let file = lab.file(Some("ann"));
    assert!(file.contains("Ishmael"));
    for kind in ["prompt", "thinking", "answer", "tool", "turn", "request", "error"] {
        let line = |line: &str| line.contains("\"development\"") && line.contains(&format!("\"event\":\"{kind}\""));
        assert!(file.lines().any(line), "{kind}");
    }
    for secret in SECRETS {
        assert!(!holds(file.as_bytes(), secret), "the file holds {secret}");
        assert!(!holds(&lab.on_disk(), secret), "the disk holds {secret}");
        assert!(!holds(&sent, secret), "the collector was sent {secret}");
    }
}

fn told(development: &Development, text: &str) {
    hub::send(Failed::of(development, "test", text));
}

#[test]
fn what_is_deleted_is_gone_from_the_disk() {
    let lab = lab();
    develop(&["ann", "bo"]);
    everything("ann");
    let (ann, bo) = (development("ann").unwrap(), development("bo").unwrap());
    told(&ann, "a note about the white whale\\n and the sea");
    told(&bo, "a note about the green knight");
    lab.collect();
    hub::forget(Forget::Mention {
        reader: "ann".to_owned(),
        texts: vec!["short".to_owned(), "A note about the white whale".to_owned()],
    });
    hub::forget(Forget::Thread {
        reader: "ann".to_owned(),
        thread: "chat".to_owned(),
    });
    lab.collect();
    let file = lab.file(Some("ann"));
    assert!(!file.contains("white whale") && !file.contains("\"thinking\"") && !file.contains("\"answer\""));
    lab.kept.erase(Erase::Development("ann")).unwrap();
    assert!(!holds(&lab.on_disk(), "Ishmael"));
    assert_eq!(lab.kept.held(Some("ann")).unwrap().development, 0);
    assert!(lab.kept.held(Some("ann")).unwrap().everyday > 0);
    hub::forget(Forget::Reader("ann".to_owned()));
    lab.collect();
    assert_eq!(lab.kept.held(Some("ann")).unwrap().everyday, 0);
    assert!(lab.file(Some("bo")).contains("green knight"));
    lab.kept.erase(Erase::Everything).unwrap();
    assert!(!holds(&lab.on_disk(), "green knight"));
    assert_eq!(lab.kept.problems(None, 10).unwrap(), []);
}

#[test]
fn a_hidden_book_takes_everything_recorded_about_it_along() {
    let lab = lab();
    develop(&["ann", "bo"]);
    everything("ann");
    everything("bo");
    told(&development("ann").unwrap(), "nothing about that book");
    lab.collect();
    let everyday = lab.kept.held(Some("ann")).unwrap().everyday;
    everything("ann");
    hub::forget(Forget::Book {
        reader: "ann".to_owned(),
        book: "b1".to_owned(),
    });
    lab.collect();
    let file = lab.file(Some("ann"));
    let mut left = file.lines().filter(|line| line.contains("Ishmael"));
    assert!(left.all(|line| line.contains("\"device_crash\"")), "{file}");
    assert!(file.contains("nothing about that book"));
    assert!(lab.file(Some("bo")).contains("Ishmael"), "another reader keeps theirs");
    assert!(lab.kept.held(Some("ann")).unwrap().everyday > everyday);
}

#[test]
fn a_long_run_stays_under_its_limits() {
    let lab = lab();
    develop(&["ann", "bo"]);
    let ann = development("ann").unwrap();
    let bo = development("bo").unwrap();
    told(&bo, "a quiet reader keeps theirs");
    let long = "word ".repeat(12_000);
    for _ in 0..16 {
        for _ in 0..100 {
            told(&ann, &long);
        }
        lab.collect();
    }
    hub::send(request(&Trace::fresh(), 500));
    let record = hub::drain().records.remove(0);
    let mut writer = lab.kept.writer();
    let tx = writer.db.transaction().unwrap();
    for _ in 0..80_000 {
        insert(&tx, &record).unwrap();
    }
    trim(&tx, EVERYDAY, EVERYDAY_BYTES).unwrap();
    assert!(weigh(&tx, EVERYDAY).unwrap() <= EVERYDAY_BYTES);
    assert!(weigh(&tx, DEVELOPMENT).unwrap() <= DEVELOPMENT_BYTES);
    tx.commit().unwrap();
    drop(writer);
    lab.kept.sweep(now()).unwrap();
    let most = u64::try_from(PAGES * 4096).unwrap() + 8 * 1024 * 1024;
    assert!(lab.size() < most, "{}", lab.size());
    assert!(lab.file(Some("bo")).contains("a quiet reader"));
    lab.kept.sweep(now() + DEVELOPMENT_AGE + 1).unwrap();
    let held = lab.kept.held(None).unwrap();
    assert!(held.development == 0 && held.everyday > 0, "{held:?}");
    lab.kept.sweep(now() + EVERYDAY_AGE + 1).unwrap();
    assert_eq!(lab.kept.held(None).unwrap().everyday, 0);
    assert!(lab.size() < 1024 * 1024, "the file shrinks: {}", lab.size());
}

#[test]
fn a_nearly_full_disk_stops_recording_and_gives_space_back() {
    let lab = lab();
    develop(&["ann"]);
    everything("ann");
    lab.collect();
    everything("ann");
    let low = Gauges {
        free: Some(LEAST_FREE - 1),
        queued: None,
    };
    let before = lab.kept.held(None).unwrap();
    lab.kept.collect(now(), low).unwrap();
    let after = lab.kept.held(None).unwrap();
    assert!(after.paused && after.development == 0 && after.everyday == before.everyday);
    assert_eq!(lab.kept.take("phone", "b1", 3, now()).unwrap(), Taken::Paused);
    lab.collect();
    assert_eq!(lab.kept.take("phone", "b1", 3, now()).unwrap(), Taken::New);
}

#[test]
fn a_batch_counts_once_and_a_device_has_a_daily_share() {
    let lab = lab();
    let at = now();
    assert_eq!(lab.kept.take("phone", "b1", 200, at).unwrap(), Taken::New);
    assert_eq!(lab.kept.take("phone", "b1", 200, at).unwrap(), Taken::Again);
    assert_eq!(lab.kept.take("tablet", "b1", 200, at).unwrap(), Taken::New);
    for batch in 2..=25 {
        assert_eq!(
            lab.kept.take("phone", &format!("b{batch}"), 200, at).unwrap(),
            Taken::New
        );
    }
    assert_eq!(lab.kept.take("phone", "b26", 1, at).unwrap(), Taken::Full);
    assert_eq!(lab.kept.take("phone", "b26", 1, at + DAY + 1).unwrap(), Taken::New);
}

#[test]
fn a_damaged_or_older_file_starts_again() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(FILE), vec![7; 9000]).unwrap();
    drop(Kept::open(folder.path(), "2.0.0").unwrap());
    let db = Connection::open(folder.path().join(FILE)).unwrap();
    db.execute_batch("PRAGMA user_version=99").unwrap();
    drop(db);
    let kept = Kept::open(folder.path(), "2.0.0").unwrap();
    assert_eq!(kept.held(None).unwrap(), Held::default());
    let mode = fs::metadata(folder.path().join(FILE)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn an_answers_own_ending_is_never_told_as_the_servers_error() {
    let lab = lab();
    let endings = [
        (Outcome::Done, "ask", None),
        (Outcome::Stopped, "ask", Some("ai_task_stopped")),
        (Outcome::Refused, "ask", Some("intelligence_limit_daily")),
        (Outcome::Blank, "ask", Some("ai_answer_empty")),
        (Outcome::TooManySteps, "ask", Some("ai_turn_budget")),
        (Outcome::TooMuchText, "ask", Some("ai_turn_budget")),
        (Outcome::OutOfTime, "ask", Some("ai_turn_budget")),
        (Outcome::OutOfTime, "talk", None),
        (Outcome::Failed, "ask", Some("claude_failed")),
    ];
    for (outcome, task, problem) in endings {
        let turn = Turn::begin(Begun {
            id: "turn",
            reader: Some("ann"),
            task,
            book: None,
            thread: None,
        });
        turn.ended(Ended {
            provider: None,
            model: None,
            outcome,
            problem,
            passages: 0,
            notes: 0,
        });
    }
    lab.collect();
    let problems = lab.kept.problems(None, 10).unwrap();
    let mut texts: Vec<_> = problems
        .iter()
        .map(|p| (p.severity.as_str(), p.text.as_str()))
        .collect();
    texts.sort_unstable();
    assert_eq!(
        texts,
        [
            ("error", "An AI answer failed (claude failed)."),
            ("warn", "An AI answer ended because it looked things up too many times."),
            ("warn", "An AI answer ended because it read too much text."),
            ("warn", "An AI answer ended because it took too long."),
            ("warn", "An AI model sent back a blank answer."),
            ("warn", "An AI question was refused (intelligence limit daily)."),
        ]
    );
    let timings = lab.kept.timings().unwrap();
    let answers: Vec<_> = timings
        .iter()
        .filter(|timing| timing.metric == "gen_ai.client.operation.duration" && timing.what == "ask")
        .map(|timing| (timing.count, timing.failed))
        .collect();
    assert_eq!(answers, [(8, 1)], "only the one that failed counts as an error");
}

#[test]
fn problems_read_as_sentences_and_group() {
    let lab = lab();
    for _ in 0..3 {
        hub::send(request(&Trace::fresh(), 503));
        hub::send(request(&Trace::fresh(), 200));
    }
    hub::send(reported("ann"));
    lab.collect();
    let problems = lab.kept.problems(None, 10).unwrap();
    let mut texts: Vec<_> = problems.iter().map(|p| (p.text.as_str(), p.count)).collect();
    texts.sort_unstable();
    assert_eq!(
        texts,
        [
            ("The app crashed (StateError).", 1),
            ("The server couldn't answer /api/v2/search (503).", 3),
        ]
    );
    assert_eq!(lab.kept.problems(Some("ann"), 10).unwrap().len(), 1);
    assert_eq!(lab.kept.problems(Some("bo"), 10).unwrap(), []);
}

#[test]
fn timings_add_up_across_collections() {
    let lab = lab();
    for _ in 0..2 {
        metric::Route::named(Label::new("/api/v2/search")).answered(200, Duration::from_millis(30));
        metric::Route::named(Label::new("/api/v2/search")).answered(500, Duration::from_millis(90));
        lab.collect();
    }
    let timings = lab.kept.timings().unwrap();
    assert_eq!(timings.len(), 1);
    let timing = &timings[0];
    assert_eq!(
        (timing.count, timing.failed, timing.average_ms, timing.longest_ms),
        (4, 2, 60, 90)
    );
    assert!(lab.file(None).contains("process.memory.usage"));
}
