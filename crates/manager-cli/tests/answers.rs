#![cfg(test)]

use workspace_hack as _;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn asks(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wordperch-manager"))
            .args(args)
            .env_clear()
            .env("HOME", self.0.path())
            .env("PATH", self.0.path().join("no-programs"))
            .output()
            .unwrap()
    }

    fn answer(&self, args: &[&str]) -> (i32, Value) {
        let output = self.asks(args);
        let text = String::from_utf8(output.stdout).unwrap();
        assert_eq!(text.lines().count(), 1, "one document: {text}");
        (output.status.code().unwrap(), serde_json::from_str(&text).unwrap())
    }

    fn is_empty(&self) -> bool {
        fs::read_dir(self.0.path()).unwrap().next().is_none()
    }
}

fn published() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/manager/v1.schema.json")
}

#[test]
fn the_published_schema_is_the_one_the_program_prints() {
    let output = Home::new().asks(&["schema"]);
    assert!(output.status.success());
    if std::env::var_os("UPDATE_PUBLIC_API").is_some() {
        fs::write(published(), &output.stdout).unwrap();
    }
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(
        fs::read_to_string(published()).unwrap() == printed,
        "run this test again with UPDATE_PUBLIC_API=1 after changing an answer"
    );
}

#[test]
fn every_failure_has_a_code_and_its_own_exit_status() {
    let home = Home::new();
    for (args, status, code) in [
        (["--json", "update", "--unsigned"].as_slice(), 2, "bad_arguments"),
        (&["--json", "update"], 4, "not_installed"),
        (&["--json", "install"], 4, "no_user_services"),
        (
            &["--json", "install", "--file", "x", "--port", "80"],
            2,
            "bad_arguments",
        ),
        (&["--json", "start"], 4, "not_installed"),
        (&["--json", "rollback"], 4, "not_installed"),
        (&["--json", "doctor", "--fix"], 4, "not_installed"),
        (&["--json", "updates"], 4, "not_installed"),
        (&["--json", "answer-request"], 4, "not_installed"),
        (&["--json", "logs", "3"], 4, "not_installed"),
        (&["--json", "logs", "all"], 2, "bad_arguments"),
        (&["--json", "update", "--file", "missing.tar"], 4, "not_installed"),
        (&["--json", "admin", "password"], 4, "not_installed"),
    ] {
        let (left, answer) = home.answer(args);
        let problem = answer.get("problem").unwrap();
        assert_eq!(
            (left, problem.get("code").unwrap().as_str().unwrap()),
            (status, code),
            "{args:?}"
        );
        for field in ["message", "cause", "safeToRetry", "needsPerson"] {
            assert!(problem.get(field).is_some(), "{args:?} has no {field}: {answer}");
        }
    }
    assert!(home.is_empty(), "a refused command leaves nothing behind");
}

#[test]
fn looking_works_with_nothing_installed() {
    let home = Home::new();
    let (status, answer) = home.answer(&["status", "--json"]);
    assert_eq!(status, 0);
    assert_eq!(
        answer.pointer("/result/installed"),
        Some(&Value::Bool(false)),
        "{answer}"
    );
    let (status, _) = home.answer(&["uninstall", "--json"]);
    assert_eq!(status, 0);
    assert!(home.is_empty());
}

#[test]
fn people_get_words_and_errors_go_to_standard_error() {
    let output = Home::new().asks(&["start"]);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("isn't installed"), "{text}");
    assert!(!text.contains('{'), "{text}");
}

#[test]
fn the_page_of_problems_is_the_catalogue() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/v2.0/platform/server-errors.md");
    if std::env::var_os("UPDATE_PUBLIC_API").is_some() {
        fs::write(&page, wordperch_manager_api::catalogue()).unwrap();
    }
    assert!(
        fs::read_to_string(&page).unwrap() == wordperch_manager_api::catalogue(),
        "run this test again with UPDATE_PUBLIC_API=1 after changing the catalogue"
    );
}

#[test]
fn the_skill_in_the_repository_is_the_one_the_program_prints() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/skill/SKILL.md");
    let printed = Home::new().asks(&["skill"]).stdout;
    if std::env::var_os("UPDATE_PUBLIC_API").is_some() {
        fs::create_dir_all(kept.parent().unwrap()).unwrap();
        fs::write(&kept, &printed).unwrap();
    }
    assert!(
        fs::read(&kept).unwrap() == printed,
        "run this test again with UPDATE_PUBLIC_API=1 after changing a command or skill.md"
    );
}

#[test]
fn setup_without_a_server_or_a_bundle_says_what_to_give_it() {
    let home = Home::new();
    let (status, answer) = home.answer(&["--json", "setup", "--no-wait"]);
    let problem = answer.get("problem").unwrap();
    assert_eq!(
        (status, problem.get("code").unwrap()),
        (4, &Value::from("not_installed"))
    );
    assert_eq!(problem.get("fix").unwrap(), "wordperch setup --file <bundle>");
    assert!(home.is_empty());
}
