//! The launcher's limits against stand-in programs: one that never ends, one that writes without end, one that
//! crashes and one that isn't there. The real helper is tested in `wordperch-content-helper`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use wordperch_content::helper::{Helper, HelperError, Job, Limits};

/// A shell script that ignores its arguments; it uses only built-ins, since the helper's environment is empty.
fn stand_in(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("stand-in");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn quick(timeout: Duration) -> Limits {
    Limits {
        timeout,
        output_bytes: 4096,
        ..Limits::default()
    }
}

#[test]
fn a_helper_that_never_answers_is_killed_at_the_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let result = Helper::new(stand_in(&dir, "while :; do :; done"), quick(Duration::from_millis(300))).run(Job::Limits);
    assert!(matches!(result, Err(HelperError::TimedOut(_))), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_helper_that_writes_too_much_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let script = stand_in(&dir, "while :; do echo 0123456789abcdef0123456789abcdef; done");
    let started = Instant::now();
    let result = Helper::new(script, quick(Duration::from_secs(30))).run(Job::Limits);
    assert!(matches!(result, Err(HelperError::OutputTooLarge(4096))), "{result:?}");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "stopped at the limit, not the timeout"
    );
}

#[test]
fn a_helper_that_fails_reports_its_status_and_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let result = Helper::new(
        stand_in(&dir, "echo 'pdfium: bad xref' >&2; exit 3"),
        quick(Duration::from_secs(30)),
    )
    .run(Job::Limits);
    match result {
        Err(HelperError::Crashed { status, stderr }) => {
            assert!(status.contains('3'), "{status}");
            assert_eq!(stderr, "pdfium: bad xref");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_answer_that_is_not_a_reply_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let result = Helper::new(
        stand_in(&dir, "echo '{\"status\":\"maybe\"}'"),
        quick(Duration::from_secs(30)),
    )
    .run(Job::Limits);
    assert!(matches!(result, Err(HelperError::Unreadable(_))), "{result:?}");
}

#[test]
fn a_helper_that_does_not_read_its_request_does_not_block_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let script = stand_in(&dir, "echo '{\"status\":\"failed\",\"code\":\"invalid_pdf\"}'");
    let big = vec![b' '; 4 << 20];
    let output = Helper::new(script, quick(Duration::from_secs(30)))
        .exchange(&big)
        .unwrap();
    assert!(String::from_utf8_lossy(&output).contains("invalid_pdf"));
}

#[test]
fn a_missing_helper_cannot_start() {
    let result = Helper::new("/nonexistent/wordperch-content-helper", Limits::default()).run(Job::Limits);
    assert!(matches!(result, Err(HelperError::Start(_))), "{result:?}");
}

#[test]
fn the_helper_is_found_next_to_the_server() {
    let helper = Helper::locate(Limits::default()).unwrap();
    let expected = std::env::var_os("WORDPERCH_CONTENT_HELPER").map_or_else(
        || {
            std::env::current_exe()
                .unwrap()
                .with_file_name("wordperch-content-helper")
        },
        PathBuf::from,
    );
    assert_eq!(helper.program(), expected);
}
