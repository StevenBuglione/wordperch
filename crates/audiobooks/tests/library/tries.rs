use std::fs;

use wordperch_audiobooks_api::State;

use crate::home::{Home, chapter, read};

#[test]
fn a_file_the_helper_failed_on_is_tried_again_later() {
    let home = Home::new();
    home.put("Tide.mp3", &chapter(1));
    home.scan_at(1_000, |_| None, 100);
    assert_eq!(home.only().listed.state, State::Unreadable);
    home.scan_at(1_059, |_| panic!("it is too soon"), 100);
    let report = home.scan_at(1_060, read, 100);
    assert_eq!((report.read, report.remaining, report.changed), (1, 0, true));
    assert_eq!(home.only().listed.state, State::Ready);
    home.scan_at(900_000, |_| panic!("it was read"), 100);
}

#[test]
fn a_file_the_helper_always_fails_on_is_left_alone_until_it_changes() {
    let home = Home::new();
    home.put("Tide.mp3", &chapter(1));
    let mut now = 1_000;
    for wait in [0, 60, 600, 3_600, 86_400] {
        now += wait;
        assert_eq!(home.scan_at(now, |_| None, 100).read, 1);
    }
    home.scan_at(now * 100, |_| panic!("it had its chances"), 100);
    home.put("Tide.mp3", &chapter(12));
    assert_eq!(home.scan_at(now * 100, read, 100).read, 1);
    assert_eq!(home.only().listed.state, State::Ready);
}

#[test]
fn a_file_the_helper_finds_unreadable_is_not_read_again() {
    let home = Home::new();
    fs::write(home.path("Tide.mp3"), "noise").unwrap();
    home.scan_at(1_000, read, 100);
    assert_eq!(home.only().listed.state, State::Unreadable);
    home.scan_at(900_000, |_| panic!("nothing is new"), 100);
}

#[test]
fn a_book_stays_as_it_was_while_the_helper_fails_on_its_changed_file() {
    let home = Home::new();
    home.put("Tide.mp3", &chapter(1));
    home.scan_at(1_000, read, 100);
    let before = home.only();
    home.put("Tide.mp3", &chapter(12));
    home.scan_at(2_000, |_| None, 100);
    assert_eq!(home.only(), before);
    assert_eq!(home.scan_at(2_060, read, 100).read, 1);
    assert_ne!(home.only(), before);
    assert_eq!(home.only().listed.id, before.listed.id);
}
