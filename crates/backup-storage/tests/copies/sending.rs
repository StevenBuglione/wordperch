use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::support::shelf::{Asked, Shelf};
use crate::support::{AT_ONCE, Progress, Server};
use bytes::Bytes;
use wordperch_backup_storage::{check, find};
use wordperch_backup_storage_api::{Failure, Problem, contract};
use wordperch_crypto::copies::RecoveryKey;
use wordperch_store::{DATABASE_FILE, snapshot};

const BOOK: &[u8] = b"A synthetic private book, only for this test";

fn big() -> Vec<u8> {
    (0..=250_u8).cycle().take(9 * 1024 * 1024 + 123).collect()
}

fn same(one: &Path, other: &Path) {
    let manifest = snapshot::verify(one).expect("a good backup");
    assert_eq!(manifest, snapshot::verify(other).expect("a good backup"));
    let read = |folder: &Path| fs::read(folder.join(DATABASE_FILE)).expect("a database");
    assert!(read(one) == read(other), "another database");
}

#[tokio::test]
async fn the_storage_in_memory_keeps_the_same_rules() {
    contract::every_rule(&Shelf::default(), 100).await;
}

#[tokio::test]
async fn a_copy_comes_back_with_only_the_recovery_key() {
    let (mut server, shelf, watch) = (Server::new('a'), Shelf::default(), Progress::default());
    let big = big();
    let backup = server.real_backup("one", &[BOOK, &big]);
    let sent = server.watched(&shelf, &backup, 1_000, &watch).await.expect("sent");
    assert!(!sent.earlier_gone);
    let moved = watch.0.into_inner().expect("moves");
    let (done, total) = *moved.last().expect("progress");
    assert_eq!(done, total);
    assert!(moved.windows(2).all(|pair| pair[0].0 <= pair[1].0));

    let typed = RecoveryKey::typed(&server.recovery.written().to_lowercase()).expect("the key as typed");
    let found = find(&shelf, &typed, AT_ONCE).await.expect("copies");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].number, found[0].made_at, found[0].books), (1, 1_000, 2));
    assert!(found[0].complete);
    let fetched = server.fetched(&shelf, &found[0].copy).await.expect("fetched");
    assert_eq!(fetched.made_at, 1_000);
    assert_eq!(fetched.keyset.to_bytes(), server.keyset.to_bytes());
    same(&backup, &fetched.folder);
}

#[tokio::test]
async fn the_storage_learns_nothing_but_sizes_and_times() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let backup = server.real_backup("one", &[BOOK]);
    server.send(&shelf, &backup, 1_000).await.expect("sent");
    let manifest = snapshot::read_manifest(&backup).expect("a manifest");
    let digest = manifest.originals[0].sha256.clone();
    let hidden = [BOOK, b"SQLite format 3", digest.as_bytes(), b"reading_edition", b"epub"];
    for asked in shelf.asked() {
        for secret in hidden {
            let shows = |bytes: &[u8]| bytes.windows(secret.len()).any(|part| part == secret);
            assert!(!shows(&asked.bytes) && !shows(asked.name.as_bytes()), "{}", asked.name);
        }
    }
}

#[tokio::test]
async fn a_book_is_sent_once_and_shared() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let first = server.small_backup("one", b"first", &[BOOK]);
    server.send(&shelf, &first, 1).await.expect("sent");
    let books = shelf.named("/books/");
    let kept = shelf.bytes(&books[0]);
    shelf.asked();
    let second = server.small_backup("two", b"second", &[BOOK, b"a new book"]);
    server.send(&shelf, &second, 2).await.expect("sent");
    let written: Vec<_> = shelf.asked().into_iter().filter(Asked::writes).collect();
    assert_eq!(written.len(), 3, "the new book, the database and the record");
    assert!(written.last().expect("a write").name.ends_with("/complete"));
    assert_eq!(shelf.bytes(&books[0]), kept);
    assert_eq!(server.found(&shelf).await.expect("copies").len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
async fn a_cut_off_upload_never_looks_like_a_copy() {
    let every = (0..6).map(|first| tokio::spawn(cut_off_at_every_sixth_request(first)));
    for cuts in every.collect::<Vec<_>>() {
        cuts.await.expect("no copy where there is none");
    }
}

async fn cut_off_at_every_sixth_request(first: usize) {
    let mut finished = false;
    let mut server = Server::new('a');
    let backup = server.real_backup("one", &[BOOK, &big()]);
    for cut in (first..200).step_by(6) {
        let shelf = Shelf::default();
        server.last = None;
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&asked);
        shelf.suffers(move |_| (counted.fetch_add(1, Ordering::Relaxed) >= cut).then_some(Failure::KeyRefused));
        let sent = server.send(&shelf, &backup, 1).await;
        shelf.recovers();
        if sent.is_ok() {
            assert!(cut > 15, "it only took {cut} requests");
            finished = true;
            break;
        }
        let records = shelf.named("/complete").len();
        match server.found(&shelf).await {
            Err(Problem::NoCopies) => assert_eq!(records, 0, "cut at {cut}"),
            found => {
                let found = found.expect("copies");
                assert_eq!((records, found.len(), found[0].complete), (1, 1, true), "cut at {cut}");
                server.fetched(&shelf, &found[0].copy).await.expect("a whole copy");
            }
        }
        shelf.asked();
        server.send(&shelf, &backup, 2).await.expect("sent the next time");
        assert_eq!(shelf.uploads(), 0, "cut at {cut}");
        let found = server.found(&shelf).await.expect("copies");
        assert!(found[0].complete && found[0].number == server.number);
        let fetched = server.fetched(&shelf, &found[0].copy).await.expect("fetched");
        same(&backup, &fetched.folder);
    }
    assert!(finished, "a copy never finished");
}

#[tokio::test]
async fn a_book_that_arrived_before_a_restart_is_looked_over_before_it_counts() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let backup = server.small_backup("one", b"first", &[BOOK]);
    shelf.suffers(|asked| asked.name.ends_with("/database").then_some(Failure::KeyRefused));
    assert_eq!(server.send(&shelf, &backup, 1).await, Err(Problem::KeyRefused));
    shelf.recovers();
    let book = shelf.named("/books/").remove(0);
    let arrived = shelf.bytes(&book);
    shelf.asked();
    server.send(&shelf, &backup, 2).await.expect("sent");
    let again = |asked: &Asked| asked.what == "store" && asked.name.contains("/books/");
    assert!(!shelf.asked().iter().any(again), "the book is still there");
    assert_eq!(shelf.bytes(&book), arrived);

    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let backup = server.real_backup("one", &[BOOK]);
    shelf.suffers(|asked| asked.name.ends_with("/database").then_some(Failure::KeyRefused));
    assert!(server.send(&shelf, &backup, 1).await.is_err());
    shelf.recovers();
    let book = shelf.named("/books/").remove(0);
    let length = shelf.bytes(&book).len();
    shelf.put(&book, vec![7; length]);
    server.send(&shelf, &backup, 2).await.expect("sent");
    let found = server.found(&shelf).await.expect("copies");
    let folder = server.fetched(&shelf, &found[0].copy).await.expect("fetched").folder;
    let originals = fs::read_dir(folder.join("originals")).expect("a folder").count();
    assert_eq!(originals, 1);
}

fn flipped(bytes: &Bytes, at: usize) -> Bytes {
    let mut changed = bytes.to_vec();
    changed[at] ^= 1;
    changed.into()
}

#[tokio::test]
async fn a_changed_shortened_or_swapped_file_is_refused() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let other: Vec<u8> = BOOK.iter().rev().copied().collect();
    let older = server.small_backup("older", b"the database, day 1", &[BOOK, &other]);
    server.send(&shelf, &older, 1).await.expect("sent");
    let old_database = shelf.named("/database").remove(0);
    let backup = server.real_backup("one", &[BOOK, &other, &big()[..200_000]]);
    server.send(&shelf, &backup, 2).await.expect("sent");
    let found = server.found(&shelf).await.expect("copies");
    let copy = found[0].copy.clone();
    let id = copy.split_once('/').expect("an id").1;
    let in_copy = |file: &str| format!("wordperch-backups/{}/copies/{id}/{file}", server.set.id);
    let books = shelf.named("/books/");

    for name in books.iter().cloned().chain([in_copy("database"), in_copy("complete")]) {
        let good = shelf.bytes(&name);
        let end = good.len() - 1;
        let mut wrong: Vec<Bytes> = [0, 5, 40, 44, 60, end / 2, end].map(|at| flipped(&good, at)).into();
        wrong.push(good.slice(..end));
        wrong.push(
            good.slice(..good.len().min(44 + 65_552))
                .slice(..good.len().min(44 + 65_552) - 1),
        );
        wrong.push([good.clone(), Bytes::from_static(b"x")].concat().into());
        wrong.push(Bytes::new());
        if good.len() > 44 + 2 * 65_552 {
            let (first, second) = (good.slice(44..44 + 65_552), good.slice(44 + 65_552..44 + 2 * 65_552));
            wrong.push(
                [good.slice(..44), second, first, good.slice(44 + 2 * 65_552..)]
                    .concat()
                    .into(),
            );
            wrong.push(good.slice(..44 + 65_552));
        }
        for changed in wrong {
            shelf.put(&name, changed);
            assert!(server.fetched(&shelf, &copy).await.is_err(), "{name}");
        }
        shelf.put(&name, good);
    }

    let small: Vec<&String> = books.iter().filter(|name| shelf.bytes(name).len() < 1000).collect();
    let (one, two) = (shelf.bytes(small[0]), shelf.bytes(small[1]));
    assert_eq!(one.len(), two.len());
    shelf.put(small[0], two);
    shelf.put(small[1], one.clone());
    assert_eq!(server.fetched(&shelf, &copy).await.err(), Some(Problem::Changed));
    shelf.put(small[1], shelf.bytes(small[0]));
    shelf.put(small[0], one);

    let good = shelf.bytes(&in_copy("database"));
    shelf.put(&in_copy("database"), shelf.bytes(&old_database));
    assert!(server.fetched(&shelf, &copy).await.is_err());
    shelf.put(&in_copy("database"), good);
    let old_record = old_database.replace("/database", "/complete");
    let record = shelf.bytes(&in_copy("complete"));
    shelf.put(&in_copy("complete"), shelf.bytes(&old_record));
    assert_eq!(
        server.found(&shelf).await.expect("copies").len(),
        1,
        "a record only counts in its place"
    );
    shelf.put(&in_copy("complete"), record);
    let fetched = server.fetched(&shelf, &copy).await.expect("the real one still opens");
    same(&backup, &fetched.folder);
}

#[tokio::test]
async fn hidden_newer_copies_are_noticed_and_an_older_one_shows_its_age() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK]).await;
    let newer = server.night(&shelf, 2, &[BOOK]).await;
    let names = [shelf.named(&newer.last.copy)].concat();
    for name in &names {
        shelf.take(name);
    }
    let found = server.found(&shelf).await.expect("copies");
    assert_eq!((found.len(), found[0].number, found[0].made_at), (1, 1, 86_400));
    shelf.days(3);
    let backup = server.small_backup("three", b"day 3", &[BOOK]);
    let sent = server.send(&shelf, &backup, 3 * 86_400).await.expect("sent");
    assert!(sent.earlier_gone);
    let backup = server.small_backup("four", b"day 4", &[BOOK]);
    assert!(
        !server
            .send(&shelf, &backup, 4 * 86_400)
            .await
            .expect("sent")
            .earlier_gone
    );
}

#[tokio::test]
async fn a_storage_that_changes_what_it_keeps_never_gets_a_record() {
    let (mut server, shelf) = (Server::new('a'), Arc::new(Shelf::default()));
    let backup = server.small_backup("one", b"first", &[BOOK]);
    for spoiled in ["/books/", "/database"] {
        let (kept, once) = (Arc::downgrade(&shelf), AtomicBool::new(false));
        shelf.suffers(move |asked| {
            let first = asked.what == "read" && asked.name.contains(spoiled) && !once.swap(true, Ordering::Relaxed);
            let kept = kept.upgrade().filter(|_| first)?;
            kept.put(&asked.name, flipped(&kept.bytes(&asked.name), 50));
            None
        });
        assert_eq!(
            server.send(&*shelf, &backup, 1).await,
            Err(Problem::Changed),
            "{spoiled}"
        );
        assert_eq!(shelf.named("/complete"), Vec::<String>::new());
        assert_eq!(
            shelf.named("/database"),
            Vec::<String>::new(),
            "it takes its own leftover away"
        );
        shelf.recovers();
    }
    server.send(&*shelf, &backup, 2).await.expect("sent");
    let found = server.found(&*shelf).await.expect("copies");
    assert!(found[0].complete);
}

#[tokio::test]
async fn what_fails_for_a_moment_is_sent_again_byte_for_byte() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    let backup = server.real_backup("one", &[BOOK, &big()]);
    let asked = AtomicUsize::new(0);
    shelf.suffers(move |_| match asked.fetch_add(1, Ordering::Relaxed) % 4 {
        0 => Some(Failure::Unreachable),
        1 => Some(Failure::Busy(Some(0))),
        2 => Some(Failure::Failed("a gateway's page".to_owned())),
        _ => None,
    });
    server.send(&shelf, &backup, 1).await.expect("sent");
    let written: Vec<_> = shelf.asked().into_iter().filter(Asked::writes).collect();
    for tries in written.chunks(4) {
        assert!(tries.iter().all(|one| *one == tries[0]), "{}", tries[0].name);
    }
    shelf.recovers();
    let found = server.found(&shelf).await.expect("copies");
    let fetched = server.fetched(&shelf, &found[0].copy).await.expect("fetched");
    same(&backup, &fetched.folder);
}

#[tokio::test]
async fn a_backup_that_changed_on_the_server_is_not_sent_as_good() {
    for spoiled in ["database", "book"] {
        let (mut server, shelf) = (Server::new('a'), Shelf::default());
        let backup = server.small_backup(spoiled, b"first", &[BOOK]);
        let file = if spoiled == "database" {
            backup.join(DATABASE_FILE)
        } else {
            let mut books = fs::read_dir(backup.join("originals")).expect("a folder");
            books.next().expect("a book").expect("a book").path()
        };
        let length = fs::read(&file).expect("a file").len();
        fs::write(&file, vec![1; length]).expect("changed");
        assert_eq!(server.send(&shelf, &backup, 1).await, Err(Problem::Unreadable));
        fs::write(&file, b"").expect("emptied");
        assert_eq!(server.send(&shelf, &backup, 1).await, Err(Problem::Unreadable));
        assert_eq!(shelf.named("/complete"), Vec::<String>::new());
    }
}

#[tokio::test]
async fn another_recovery_key_opens_nothing() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK]).await;
    let copy = server.found(&shelf).await.expect("copies").remove(0).copy;
    let stranger = Server::new('a');
    assert_eq!(stranger.found(&shelf).await, Err(Problem::NoCopies));
    assert!(stranger.fetched(&shelf, &copy).await.is_err());
    for wrong in ["", "a/b", "../..", &format!("{copy}/database"), &copy.replace('a', "A")] {
        assert_eq!(
            server.fetched(&shelf, wrong).await.err(),
            Some(Problem::NoCopies),
            "{wrong}"
        );
    }
    let left = fs::read_dir(server.dir.path().join("backups")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_failed_fetch_leaves_nothing_behind() {
    let (mut server, shelf) = (Server::new('a'), Shelf::default());
    server.night(&shelf, 1, &[BOOK]).await;
    let copy = server.found(&shelf).await.expect("copies").remove(0).copy;
    assert_eq!(
        server.fetched(&shelf, &copy).await.err(),
        Some(Problem::Changed),
        "not a real database"
    );
    shelf.suffers(|asked| asked.name.contains("/books/").then_some(Failure::Unreachable));
    assert_eq!(server.fetched(&shelf, &copy).await.err(), Some(Problem::Unreachable));
    let left = fs::read_dir(server.dir.path().join("backups"))
        .expect("a folder")
        .count();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn setting_up_tries_writing_reading_and_deleting() {
    let shelf = Shelf::default();
    shelf.put("wordperch-backups/check-mine", "someone's");
    check(&shelf).await.expect("it works");
    assert_eq!(shelf.names(), ["wordperch-backups/check-mine"]);
    for refused in ["store", "read", "list", "delete"] {
        shelf.suffers(move |asked| (asked.what == refused).then_some(Failure::KeyRefused));
        assert_eq!(check(&shelf).await, Err(Problem::KeyRefused), "{refused}");
    }
}
