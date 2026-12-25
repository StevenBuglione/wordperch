#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;

use common::{Home, build};
use wordperch_manager_api::{Answer, Answered, Connection, Manager as _};

fn connected(home: &Home) -> Connection {
    home.manager().connect().unwrap()
}

fn secure(home: &Home) {
    fs::write(
        home.root().join("settings.env"),
        "WORDPERCH_PUBLIC_ORIGIN=https://books.example.com\n",
    )
    .unwrap();
}

#[test]
fn a_new_server_gives_a_fresh_code_each_time_and_warns_about_it() {
    let home = Home::new();
    home.install(&build(1));
    secure(&home);
    let first = connected(&home);
    assert_eq!(first.link, "https://books.example.com/reader/#/setup?code=code-1");
    assert!(first.needs_owner && first.phone);
    assert_eq!(first.expires_at, Some(900));
    assert!(first.notes.iter().any(|note| note.message.contains("one-time code")));
    assert_eq!(
        connected(&home).link,
        "https://books.example.com/reader/#/setup?code=code-2"
    );
    let printed = serde_json::to_string(&Answer::done("connect", Answered::Connection(first.clone()))).unwrap();
    assert!(printed.contains("one-time code") && printed.contains("code-1"));
    assert_eq!(
        serde_json::from_str::<Answer>(&printed).unwrap().result,
        Some(Answered::Connection(first))
    );
}

#[test]
fn a_server_with_an_owner_gives_its_address_alone() {
    let home = Home::new();
    home.install(&build(1));
    secure(&home);
    home.has_an_owner();
    let made = connected(&home);
    assert_eq!(made.link, "https://books.example.com/reader/");
    assert!(!made.needs_owner && made.phone);
    assert!(made.notes.is_empty(), "{:?}", made.notes);
}

#[test]
fn without_a_secure_address_it_says_so_plainly() {
    let home = Home::new();
    home.install(&build(1));
    let made = connected(&home);
    assert!(!made.phone);
    assert!(made.link.starts_with("http://localhost:8785/reader/#/setup"));
    assert!(made.notes.iter().any(|note| note.message.contains("starts with https")));
}

#[test]
fn a_stopped_server_still_gives_a_link_and_says_it_is_stopped() {
    let home = Home::new();
    home.install(&build(1));
    home.manager().stop(false).unwrap();
    let made = connected(&home);
    assert!(
        made.notes
            .iter()
            .any(|note| note.fix.as_deref() == Some("wordperch start"))
    );
}

#[test]
fn debugging_output_never_holds_the_code() {
    let home = Home::new();
    home.install(&build(1));
    let made = connected(&home);
    assert!(!format!("{made:?}").contains("code-1"));
}
