use wordperch_signals::event::Outcome;
use wordperch_signals::turn::{Begun, Ended, Turn};
use wordperch_signals::{Label, Why};

use super::*;

#[test]
fn problems_read_as_sentences_and_group() {
    let lab = lab();
    for _ in 0..3 {
        hub::send(request(&Trace::fresh(), 503));
        hub::send(request(&Trace::fresh(), 200));
    }
    hub::send(reported("ann"));
    lab.collect();
    let problems = lab.kept.problems(None, 10, Language::English).unwrap();
    let mut texts: Vec<_> = problems.iter().map(|p| (p.text.as_str(), p.count)).collect();
    texts.sort_unstable();
    assert_eq!(
        texts,
        [("A search didn’t work", 3), ("The app closed unexpectedly", 1),]
    );
    assert_eq!(lab.kept.problems(Some("ann"), 10, Language::English).unwrap().len(), 1);
    assert_eq!(lab.kept.problems(Some("bo"), 10, Language::English).unwrap(), []);
}

#[test]
fn a_failed_answers_page_says_why_and_which_versions() {
    let lab = lab();
    let failed = |form: Option<&str>, setting: Option<&'static str>| {
        let turn = Turn::begin(Begun {
            id: "turn-1",
            reader: Some("ann"),
            task: "ask",
            book: None,
            thread: None,
        });
        turn.trace().because(Why {
            setting: setting.map(Label::new),
            frame: form.map(Name::of),
            plugin: Some((Name::of("wordperch-claude"), Name::of("1.1.0"))),
            program: Some(Name::of("2.1.337")),
            ..Why::plain("not_a_reply")
        });
        turn.ended(Ended {
            provider: Some("claude"),
            model: None,
            outcome: Outcome::Failed,
            problem: Some("claude_failed"),
            passages: 0,
            notes: 0,
        });
    };
    failed(Some("user/text"), None);
    failed(Some("user/text"), None);
    failed(None, None);
    failed(None, Some("skills"));
    failed(None, Some("tools"));
    lab.collect();
    let problems = lab.kept.problems(None, 10, Language::English).unwrap();
    assert_eq!(problems.len(), 1, "one sentence, one row: {problems:?}");
    let mut codes = lab
        .kept
        .problem(problems[0].id, Language::English)
        .unwrap()
        .unwrap()
        .codes;
    codes.sort_unstable();
    let start = "turn · ask · claude_failed · not_a_reply";
    let end = "plugin 1.1.0 · program 2.1.337";
    assert_eq!(
        codes,
        [
            (format!("{start} · {end}"), 1),
            (format!("{start} · skills · {end}"), 1),
            (format!("{start} · tools · {end}"), 1),
            (format!("{start} · user/text · {end}"), 2),
        ]
    );
}

#[test]
fn a_problems_page_has_the_codes_the_versions_and_what_came_before() {
    let lab = lab();
    hub::send(wordperch_signals::event::Started {
        version: Name::of("9.8.7"),
        took: Duration::from_millis(40),
    });
    let seen = |ago: i64, screen: Option<&str>, happened: Happened| {
        hub::send(Reported {
            at: now() - ago,
            screen: screen.map(wordperch_signals::device::screen),
            happened,
            ..reported("ann")
        });
    };
    let crash = |error: &str| Happened::Trouble {
        what: Trouble::Crash,
        error: error_type(error),
        stack: Stack::parse(&["#0 main (package:wordperch_playground/main.dart:3:1)".to_owned()]),
        took: None,
    };
    let took = Duration::from_millis(900);
    seen(3_600_000, Some("reader"), Happened::Opened { took });
    seen(50_000, None, crash("StateError"));
    seen(40_000, None, Happened::Started { took });
    seen(30_000, Some("reader"), Happened::Opened { took });
    seen(0, Some("reader"), crash("SIGABRT"));
    hub::send(reported("bo"));
    hub::send(request(&Trace::fresh(), 503));
    lab.collect();
    let problems = lab.kept.problems(Some("ann"), 10, Language::English).unwrap();
    assert_eq!(problems.len(), 1, "one sentence, one row: {problems:?}");
    let detail = lab.kept.problem(problems[0].id, Language::English).unwrap().unwrap();
    assert_eq!(detail.problem, problems[0]);
    assert_eq!(
        (
            detail.problem.count,
            detail.problem.last - detail.problem.first >= 50_000
        ),
        (2, true)
    );
    assert_eq!(
        detail.codes,
        [
            ("device_crash · SIGABRT".to_owned(), 1),
            ("device_crash · StateError".to_owned(), 1)
        ]
    );
    assert_eq!(detail.places, ["main package:wordperch_playground/main.dart:3:1"]);
    assert_eq!(
        (detail.app.as_deref(), detail.system.as_deref(), detail.model.as_deref()),
        (Some("2.0.0"), Some("iOS 26.1"), Some("iPhone17,1"))
    );
    assert_eq!(detail.server, "9.8.7");
    let before: Vec<_> = detail
        .before
        .iter()
        .map(|step| (step.text.as_str(), step.code.as_str()))
        .collect();
    assert_eq!(
        before,
        [
            ("The app closed unexpectedly", "device_crash · StateError"),
            ("The app started", "device_start · 900 ms"),
            ("A book was opened", "device_book · reader · 900 ms"),
        ]
    );
    assert_eq!(lab.kept.problem(problems[0].id + 100, Language::English).unwrap(), None);
}

#[test]
fn a_warning_of_a_failed_job_is_not_a_second_problem() {
    let lab = lab();
    let warned = || {
        hub::send(wordperch_signals::event::Logged {
            severity: wordperch_signals::record::Severity::Warn,
            file: "crates/somewhere.rs",
            line: 7,
            said: None,
            fault: None,
        });
    };
    let ended = |ok: bool| {
        hub::send(Job {
            job: Label::new("backup_copy"),
            outcome: Outcome::from_ok(ok),
            reason: (!ok).then(|| Label::new("storage_full")),
            took: Duration::from_millis(5),
        });
    };
    let texts = || {
        lab.collect();
        let mut texts: Vec<_> = lab
            .kept
            .problems(None, 10, Language::English)
            .unwrap()
            .into_iter()
            .map(|p| p.text)
            .collect();
        texts.sort_unstable();
        texts
    };
    let failed = "Copying a backup to your storage didn’t finish: the storage is full";
    let alone = "Something on your server went wrong";
    Trace::fresh().within(|| {
        warned();
        ended(false);
    });
    assert_eq!(texts(), [failed]);
    Trace::fresh().within(|| {
        warned();
        ended(true);
    });
    warned();
    assert_eq!(texts(), [failed, alone]);
}

#[test]
fn every_job_and_reason_has_words_without_a_code() {
    for (kind, what, reason, told) in [
        (
            "job",
            "backup",
            "backup_no_space",
            "A backup didn’t finish: the disk is full",
        ),
        ("job", "backup", "unexpected_error", "A backup didn’t finish"),
        (
            "job",
            "catalog_sync",
            "slow",
            "Checking your library for changes took too long",
        ),
        (
            "job",
            "backup_copy",
            "storage_key_refused",
            "Copying a backup to your storage didn’t finish: the storage refused the key",
        ),
        (
            "job",
            "backup_fetch",
            "copy_damaged",
            "Fetching a backup from your storage didn’t finish: the backup is damaged",
        ),
        (
            "job",
            "restore",
            "restore_not_started",
            "Restoring a backup didn’t finish: the server couldn’t start with it",
        ),
        ("job", "something_new", "failed", "Work in the background didn’t finish"),
        (
            "request",
            "/api/v2/me/books/{book}/data",
            "500",
            "Loading a book didn’t work",
        ),
        (
            "device_request",
            "/api/v2/display/home",
            "slow",
            "Loading Home took too long",
        ),
        (
            "device_request",
            "/api/v2/me/ai/threads",
            "failed",
            "An AI request didn’t work",
        ),
        ("request", "other", "503", "A request to your server didn’t work"),
        ("library", "read_page", "failed", "Your library didn’t answer"),
        ("library", "read_page", "slow", "Your library took too long"),
        (
            "log",
            "crates/http/src/api.rs:3",
            "timed_out",
            "Something on your server went wrong: it took too long",
        ),
        ("device_hang", "ANR", "slow", "The app stopped responding"),
        ("device_book", "", "slow", "Opening a book took too long"),
        ("device_new", "SOMETHING", "", "Something went wrong in the app"),
    ] {
        assert_eq!(
            words::told((kind, "error"), Some(what), Some(reason), Language::English),
            told
        );
    }
}
