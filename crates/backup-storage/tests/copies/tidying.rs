use std::collections::BTreeSet;

use crate::support::shelf::Shelf;
use crate::support::{Server, set};
use wordperch_backup_storage_api::{Failure, Problem};
use wordperch_crypto::copies::RecoveryKey;
use wordperch_jobs_api::backup::{Origin, Saved, surplus};

const BOOK: &[u8] = b"A synthetic private book, only for this test";

async fn days(server: &Server, shelf: &Shelf) -> Vec<i64> {
    let found = server.found(shelf).await.expect("copies");
    assert!(found.iter().all(|copy| copy.complete));
    found.iter().map(|copy| copy.made_at / 86_400).collect()
}

fn as_locally(last: i64) -> Vec<i64> {
    let mut kept: Vec<Saved> = Vec::new();
    for day in 1..=last {
        kept.insert(
            0,
            Saved {
                name: day.to_string(),
                origin: Origin::Nightly,
                at: day * 86_400,
                bytes: 0,
            },
        );
        let going = surplus(&kept);
        kept.retain(|saved| !going.contains(&saved.name));
    }
    kept.iter().map(|saved| saved.at / 86_400).collect()
}

#[tokio::test]
async fn old_copies_go_by_the_rule_for_local_backups() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    for day in 1..=45_i64 {
        let own = format!("a book that was only there on day {day}");
        server.night(&shelf, day, &[BOOK, own.as_bytes()]).await;
        assert_eq!(days(&server, &shelf).await, as_locally(day), "day {day}");
    }
    let kept = as_locally(45).len();
    assert_eq!(shelf.named("/database").len(), kept);
    assert_eq!(
        shelf.named("/books/").len(),
        kept + 1,
        "every copy has its books and no other is left"
    );
}

fn strangers(server: &Server, shelf: &Shelf) -> BTreeSet<(String, bytes::Bytes)> {
    let ours = &server.set.id;
    let digest = "c".repeat(64);
    let copy = "d".repeat(32);
    let one_of_ours = shelf.named("/books/").first().map(|name| shelf.bytes(name));
    for name in [
        "wordperch-backups/readme.txt".to_owned(),
        "wordperch-backups/check-1".to_owned(),
        format!("wordperch-backups/{ours}/readme.txt"),
        format!("wordperch-backups/{ours}/books/holiday.jpg"),
        format!("wordperch-backups/{ours}/books/{digest}"),
        format!("wordperch-backups/{ours}/books/{digest}.bak"),
        format!("wordperch-backups/{ours}/copies/{copy}/database"),
        format!("wordperch-backups/{ours}/copies/{copy}/database.old"),
        format!("wordperch-backups/{ours}/copies/latest/database"),
        format!("wordperch-backups/{ours}{ours}/books/{digest}"),
        format!("wordperch-backups/{}/books/{digest}", "e".repeat(32)),
    ] {
        let bytes = one_of_ours.clone().unwrap_or_else(|| "a stranger's file".into());
        shelf.put(&name, bytes);
    }
    let own: Vec<String> = shelf.names();
    own.into_iter()
        .filter(|name| name.contains(&digest) || name.contains(&copy) || !is_made(name))
        .map(|name| (name.clone(), shelf.bytes(&name)))
        .collect()
}

fn is_made(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    match parts[..] {
        [_, set, "books", book] => set.len() == 32 && book.len() == 64,
        [_, set, "copies", copy, "database" | "complete"] => set.len() == 32 && copy.len() == 32,
        _ => false,
    }
}

#[tokio::test]
async fn files_that_are_not_ours_stay_whatever_they_are_called() {
    let (mut server, mut neighbour, shelf) = (Server::new('a'), Server::new('b'), Shelf::default());
    for day in 1..=3 {
        neighbour.night(&shelf, day, &[BOOK]).await;
        server.night(&shelf, day, &[BOOK]).await;
    }
    let mut twin = Server::new('a');
    twin.night(&shelf, 3, &[b"another server's book in a folder of the same name"])
        .await;
    let theirs: BTreeSet<String> = shelf
        .names()
        .into_iter()
        .filter(|name| name.contains(&neighbour.set.id) || name.contains(&twin.last.as_ref().expect("a copy").copy))
        .collect();
    let strange = strangers(&server, &shelf);
    assert!(strange.len() > 9);
    for day in 4..=60 {
        server
            .night(&shelf, day, &[BOOK, format!("day {day}").as_bytes()])
            .await;
    }
    for (name, bytes) in strange {
        assert_eq!(shelf.bytes(&name), bytes, "{name}");
    }
    let left: BTreeSet<String> = shelf.names().into_iter().collect();
    assert_eq!(theirs.difference(&left).count(), 0);
    assert_eq!(days(&neighbour, &shelf).await, [3, 2, 1]);
    assert_eq!(days(&server, &shelf).await.len(), as_locally(60).len());
    assert_eq!(
        shelf
            .asked()
            .iter()
            .filter(|asked| !asked.name.starts_with("wordperch-backups/"))
            .count(),
        0
    );
}

#[tokio::test]
async fn nothing_is_deleted_before_a_newer_copy_is_checked() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    for day in 1..=8 {
        server.night(&shelf, day, &[BOOK]).await;
    }
    let before = shelf.names();
    shelf.asked();
    for refused in ["/database", "/complete"] {
        shelf.suffers(move |asked| (asked.writes() && asked.name.ends_with(refused)).then_some(Failure::NoSpace));
        shelf.days(90);
        let backup = server.small_backup("late", b"day 90", &[BOOK]);
        assert_eq!(server.send(&shelf, &backup, 90 * 86_400).await, Err(Problem::Full));
        let now = shelf.names();
        assert!(before.iter().all(|name| now.contains(name)), "{refused}");
    }
    shelf.recovers();
    let backup = server.small_backup("later", b"day 91", &[BOOK]);
    let sent = server.send(&shelf, &backup, 91 * 86_400).await.expect("sent");
    let record = shelf.named(&format!("{}/complete", sent.last.copy)).remove(0);
    let good = shelf.take(&record);
    let now = shelf.names();
    assert_eq!(
        server.tidy(&shelf, &sent).await,
        Err(Problem::Changed),
        "the newest copy is gone again"
    );
    shelf.put(&record, "something else");
    assert_eq!(server.tidy(&shelf, &sent).await, Err(Problem::Changed));
    shelf.take(&record);
    assert_eq!(shelf.names(), now);
    shelf.put(&record, good);
    server.tidy(&shelf, &sent).await.expect("tidied");
    assert!(days(&server, &shelf).await.contains(&91));
}

#[tokio::test]
async fn a_clock_that_went_back_never_costs_the_newest_copy() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    for day in 100..=110 {
        server.night(&shelf, day, &[BOOK]).await;
    }
    for day in 1..=9 {
        server.night(&shelf, day, &[BOOK]).await;
        let kept = days(&server, &shelf).await;
        assert_eq!(kept[0], day);
    }
}

#[tokio::test]
async fn a_record_nobody_can_read_protects_every_book() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK, b"only in the first copy"]).await;
    let record = shelf.named("/complete").remove(0);
    let good = shelf.take(&record);
    shelf.put(&record, vec![0; 500]);
    for day in 2..=40 {
        server.night(&shelf, day, &[BOOK]).await;
    }
    assert_eq!(shelf.named("/books/").len(), 2);
    shelf.put(&record, good);
    let found = server.found(&shelf).await.expect("copies");
    assert!(found.last().expect("the first copy").complete);
}

#[tokio::test]
async fn leftovers_wait_two_days() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK]).await;
    shelf.suffers(|asked| (asked.writes() && asked.name.ends_with("/complete")).then_some(Failure::KeyRefused));
    let backup = server.small_backup("cut", b"cut off", &[BOOK, b"a book of the cut copy"]);
    assert!(server.send(&shelf, &backup, 86_400).await.is_err());
    shelf.recovers();
    let leftovers = |shelf: &Shelf| (shelf.named("/database").len(), shelf.named("/books/").len());
    assert_eq!(leftovers(&shelf), (2, 2));
    server.night(&shelf, 2, &[BOOK]).await;
    server.night(&shelf, 3, &[BOOK]).await;
    assert_eq!(leftovers(&shelf), (4, 2));
    server.night(&shelf, 4, &[BOOK]).await;
    assert_eq!(leftovers(&shelf), (4, 1));
}

#[tokio::test]
async fn a_copy_that_lost_a_file_goes_once_newer_ones_are_good() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK]).await;
    shelf.take(&shelf.named("/database")[0]);
    server.night(&shelf, 2, &[BOOK]).await;
    let found = server.found(&shelf).await.expect("copies");
    assert_eq!(
        found.iter().map(|copy| copy.complete).collect::<Vec<_>>(),
        [true, false]
    );
    server.night(&shelf, 4, &[BOOK]).await;
    assert_eq!(days(&server, &shelf).await, [4, 2]);
}

#[tokio::test]
async fn a_new_recovery_key_keeps_the_old_copies_until_the_usual_rule_ends_them() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    for day in 1..=5 {
        server.night(&shelf, day, &[BOOK, b"an old book"]).await;
    }
    let old = (server.recovery.clone(), server.set.id.clone());
    let recovery = RecoveryKey::generate().expect("a key");
    let new = set(&recovery, &"f".repeat(32));
    server.former.push(std::mem::replace(&mut server.set, new));
    server.recovery = recovery;
    server.last = None;
    server.night(&shelf, 6, &[BOOK]).await;
    assert_eq!(days(&server, &shelf).await, [6]);
    let mut looking = Server::new('a');
    looking.recovery = old.0;
    assert_eq!(
        days(&looking, &shelf).await,
        [5, 4, 3, 2, 1],
        "the old key still opens the old copies"
    );
    for day in 7..=50 {
        server.night(&shelf, day, &[BOOK]).await;
    }
    assert_eq!(days(&server, &shelf).await, as_locally(50));
    assert_eq!(shelf.named(&old.1), Vec::<String>::new());
    assert!(server.former.is_empty(), "nothing of the old set is left to look after");
}

#[tokio::test]
async fn a_storage_that_refuses_to_delete_changes_nothing_else() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    for day in 1..=7 {
        server.night(&shelf, day, &[BOOK]).await;
    }
    let mut refused = 0;
    shelf.suffers(|asked| (asked.what == "delete").then_some(Failure::KeyRefused));
    for day in 8..=20 {
        shelf.days(day);
        let backup = server.small_backup(&format!("night-{day}"), b"a day", &[BOOK]);
        let sent = server.send(&shelf, &backup, day * 86_400).await.expect("sent");
        refused += usize::from(server.tidy(&shelf, &sent).await == Err(Problem::KeyRefused));
    }
    assert!(refused > 3);
    assert_eq!(days(&server, &shelf).await.len(), 20);
    shelf.recovers();
    server.night(&shelf, 21, &[BOOK]).await;
    assert_eq!(days(&server, &shelf).await.len(), as_locally(21).len());
}
