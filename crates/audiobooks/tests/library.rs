#![expect(
    clippy::unwrap_used,
    reason = "a folder or database that cannot be made fails the test"
)]

use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_audiobooks::Audiobooks;
use wordperch_audiobooks_api::{
    Asked, Audiobook, Audiobooks as _, Corrected, Correction, Edit, Guard, Listed, NewMusic, NewPlace, Page, Report,
    Saved, State, Told,
};
use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::{Mark, Recording};
use wordperch_folders_api::audio::{Audio, AudioFile};
use wordperch_folders_api::{Files, Job};
use wordperch_reading_api::music::{Choice, Kind};
use wordperch_store::{Result, Sqlite, Store, migrations};

const PAGE: Page = Page { offset: 0, limit: 50 };

struct Disk;

fn stamp(file: &File) -> String {
    let meta = file.metadata().unwrap();
    format!("{}:{}:{}", meta.ino(), meta.len(), meta.mtime_nsec())
}

fn walk(folder: &Path, prefix: &str, found: &mut Vec<AudioFile>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.path().is_dir() {
            walk(&entry.path(), &format!("{path}/"), found);
        } else {
            let stamp = stamp(&File::open(entry.path()).unwrap());
            found.push(AudioFile { path, stamp });
        }
    }
}

fn place_of(folder: &File) -> PathBuf {
    use std::os::fd::AsRawFd as _;
    fs::read_link(format!("/proc/self/fd/{}", folder.as_raw_fd())).unwrap()
}

impl Audio<Sqlite> for Disk {
    fn audio_folder(_: &Connection, job: Job<'_>) -> Result<File> {
        Ok(File::open(job.root.join(job.connection)).unwrap())
    }

    fn audio_files(folder: &File) -> Result<Vec<AudioFile>> {
        let mut found = Vec::new();
        walk(&place_of(folder), "", &mut found);
        found.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(found)
    }

    fn audio_file(folder: &File, path: &str) -> Result<(File, String)> {
        let file = File::open(place_of(folder).join(path)).unwrap();
        let stamp = stamp(&file);
        Ok((file, stamp))
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands in for a helper that may answer nothing"
)]
fn read(files: Vec<PathBuf>) -> Told {
    let told = |path: PathBuf| {
        let text = fs::read_to_string(path).unwrap();
        serde_json::from_str::<Recording>(&text).ok()
    };
    Some(files.into_iter().map(told).collect())
}

struct Home {
    dir: tempfile::TempDir,
    store: Store,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let db = Connection::open(&path).unwrap();
        for migration in migrations() {
            db.execute_batch(migration.sql).unwrap();
        }
        for (name, position) in [("books", 1), ("others", 2)] {
            fs::create_dir(dir.path().join(name)).unwrap();
            db.execute_batch(&format!(
                "INSERT INTO library_connection(id,base_url) VALUES('{name}','folder:{name}');
                 INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
                    VALUES('{name}','{name}','{name}','folder',{position},X'',0);
                 INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('{name}','{name}',0,'1');
                 INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                    VALUES('reader-{position}','{name}',{position},'Bea',X'',1);"
            ))
            .unwrap();
        }
        drop(db);
        Self {
            store: Store::open(path).unwrap(),
            dir,
        }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join("books").join(path)
    }

    fn put(&self, path: &str, told: &Recording) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, serde_json::to_vec(told).unwrap()).unwrap();
    }

    fn scan_with(&self, read: impl Fn(Vec<PathBuf>) -> Told, budget: usize) -> Report {
        let files = Files {
            root: self.dir.path().to_owned(),
            originals: self.dir.path().to_owned(),
        };
        Audiobooks::scan::<Disk>(&self.store, files.job("books"), read, budget, 100).unwrap()
    }

    fn scan(&self) -> Report {
        self.scan_with(read, 100)
    }

    fn listed(&self) -> Vec<Listed> {
        self.listed_in(&["books"])
    }

    fn listed_in(&self, libraries: &[&str]) -> Vec<Listed> {
        let libraries: Vec<String> = libraries.iter().map(|name| (*name).to_owned()).collect();
        let found = self
            .store
            .read(|db| Audiobooks::list(db, asked(&libraries), PAGE))
            .unwrap();
        assert_eq!(usize::try_from(found.1).unwrap(), found.0.len());
        found.0
    }

    fn only(&self) -> Audiobook {
        let listed = self.listed();
        assert_eq!(listed.len(), 1);
        let books = ["books".to_owned()];
        self.store
            .read(|db| Audiobooks::audiobook(db, asked(&books), &listed.first().unwrap().id))
            .unwrap()
            .unwrap()
    }

    fn save(&self, book: &Audiobook, part: u32, at_ms: i64, guard: Guard<'_>) -> Saved {
        let place = NewPlace {
            version: &book.version,
            part,
            at_ms,
            device: Some("Kitchen phone"),
            guard,
        };
        let books = ["books".to_owned()];
        self.store
            .write(|tx| Audiobooks::save(tx, asked(&books), &book.listed.id, place, 200))
            .unwrap()
    }

    fn correct(&self, revision: u32, correction: Correction<'_>) -> Corrected {
        let book = self.only();
        let edit = Edit {
            version: &book.version,
            revision,
            correction,
        };
        self.store
            .write(|tx| Audiobooks::correct(tx, &book.listed.id, edit, 200))
            .unwrap()
    }

    fn shown(&self) -> Vec<(String, u32, i64, Option<i64>)> {
        let told = |chapter: wordperch_audiobooks_api::Chapter| {
            (
                chapter.title.unwrap_or_default(),
                chapter.part,
                chapter.start_ms,
                chapter.end_ms,
            )
        };
        self.only().chapters.into_iter().map(told).collect()
    }
}

fn asked(libraries: &[String]) -> Asked<'_> {
    Asked {
        reader: "reader-1",
        libraries,
    }
}

fn chapter(number: u32) -> Recording {
    Recording {
        format: Some(AudioFormat::Mp3),
        length_ms: Some(60_000),
        album: Some("The Tide".to_owned()),
        title: Some(format!("Chapter {number}")),
        number: Some(number),
        author: Some("A. Writer".to_owned()),
        ..Recording::default()
    }
}

fn first(operation: &str) -> Guard<'_> {
    Guard::Revision { expected: 0, operation }
}

#[test]
fn files_are_read_once_and_listed_to_those_who_may_open_the_library() {
    let home = Home::new();
    for number in 1..=3 {
        home.put(&format!("Tide/{number}.mp3"), &chapter(number));
    }
    let partly = home.scan_with(read, 2);
    assert_eq!((partly.found, partly.read, partly.remaining), (3, 2, 1));
    assert_eq!(home.listed(), []);
    let report = home.scan();
    assert_eq!((report.read, report.remaining, report.changed), (1, 0, true));
    let book = home.only();
    assert_eq!(book.listed.title, "The Tide");
    assert_eq!(book.listed.authors, ["A. Writer"]);
    assert_eq!(book.listed.length_ms, Some(180_000));
    assert_eq!((book.parts.len(), book.chapters.len()), (3, 3));
    let again = home.scan_with(|_| panic!("nothing is new"), 100);
    assert_eq!((again.read, again.changed), (0, false));
    assert_eq!(home.only(), book);
    assert_eq!(home.listed_in(&["others"]), []);
    assert_eq!(home.listed_in(&[]), []);
    let others = ["others".to_owned()];
    let hidden = |db: &Connection| -> Result<()> {
        assert!(Audiobooks::audiobook(db, asked(&others), &book.listed.id)?.is_none());
        assert!(Audiobooks::part(db, asked(&others), &book.listed.id, 0)?.is_none());
        assert!(Audiobooks::cover(db, asked(&others), &book.listed.id)?.is_none());
        Ok(())
    };
    home.store.read(hidden).unwrap();
}

#[test]
fn one_file_that_stops_the_reading_does_not_take_the_others_with_it() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.put("Tide/2.mp3", &chapter(2));
    let bad = home.path("Tide/bad.mp3");
    fs::write(&bad, "stop").unwrap();
    let stopped = |files: Vec<PathBuf>| {
        let bad = files.iter().any(|path| fs::read(path).unwrap() == b"stop");
        (!bad).then(|| read(files)).flatten()
    };
    home.scan_with(stopped, 100);
    let book = home.only();
    assert_eq!((book.parts.len(), book.left_out), (2, 1));
}

#[test]
fn a_place_is_kept_with_the_same_check_as_a_place_in_a_text() {
    let home = Home::new();
    for number in 1..=3 {
        home.put(&format!("Tide/{number}.mp3"), &chapter(number));
    }
    home.scan();
    let book = home.only();
    let Saved::Saved(place) = home.save(&book, 1, 5_000, first("operation-0000001")) else {
        panic!("the first place is saved")
    };
    assert_eq!((place.part, place.at_ms, place.revision), (1, 5_000, 1));
    assert_eq!(place.heard_ms, Some(65_000));
    assert_eq!(place.saved_by.as_deref(), Some("Kitchen phone"));
    let same = home.save(&book, 1, 5_000, first("operation-0000001"));
    assert_eq!(same, Saved::Saved(place.clone()));
    let reused = home.save(&book, 2, 0, first("operation-0000001"));
    assert_eq!(reused, Saved::Reused);
    let stale = home.save(&book, 2, 0, first("operation-0000002"));
    assert_eq!(stale, Saved::Stale(Some(place.clone())));
    let next = Guard::Revision {
        expected: 1,
        operation: "operation-0000003",
    };
    assert!(matches!(home.save(&book, 2, 90_000, next), Saved::Saved(place) if place.at_ms == 60_000));
    let shown = Guard::Shown { expected: Some(1) };
    assert!(matches!(home.save(&book, 0, 0, shown), Saved::Stale(Some(place)) if place.revision == 2));
    let shown = Guard::Shown { expected: Some(2) };
    assert!(matches!(home.save(&book, 0, 7, shown), Saved::Saved(place) if place.revision == 3));
    assert_eq!(home.save(&book, 9, 0, shown), Saved::OtherParts);
    assert_eq!(home.listed()[0].place.as_ref().map(|place| place.at_ms), Some(7));
}

#[test]
fn only_the_newest_saves_are_remembered() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.scan();
    let book = home.only();
    for expected in 0..80 {
        let operation = format!("operation-{expected:07}");
        let guard = Guard::Revision {
            expected,
            operation: &operation,
        };
        assert!(matches!(home.save(&book, 0, 0, guard), Saved::Saved(_)));
    }
    let kept: i64 = home
        .store
        .read(|db| {
            let count = "SELECT count(*) FROM audiobook_place_receipt";
            Ok::<_, wordperch_store::Error>(db.query_row(count, [], |r| r.get(0))?)
        })
        .unwrap();
    assert_eq!(kept, 64);
    assert!(matches!(
        home.save(&book, 0, 0, first("operation-0000000")),
        Saved::Stale(Some(_))
    ));
}

#[test]
fn a_place_follows_its_file_when_the_book_changes() {
    let home = Home::new();
    home.put("Tide/2.mp3", &chapter(2));
    home.put("Tide/3.mp3", &chapter(3));
    home.scan();
    let old = home.only();
    home.save(&old, 1, 5_000, first("operation-0000001"));
    home.put("Tide/1.mp3", &chapter(1));
    fs::rename(home.path("Tide/3.mp3"), home.path("Tide/last.mp3")).unwrap();
    assert!(home.scan().changed);
    let new = home.only();
    assert_eq!(new.listed.id, old.listed.id);
    let place = new.listed.place.clone().unwrap();
    assert_eq!((place.part, place.at_ms, place.revision), (2, 5_000, 2));
    assert_eq!(
        home.save(&old, 0, 0, Guard::Shown { expected: None }),
        Saved::OtherParts
    );
    fs::remove_file(home.path("Tide/last.mp3")).unwrap();
    home.scan();
    let place = home.only().listed.place.unwrap();
    assert_eq!((place.part, place.at_ms), (1, 0));
}

#[test]
fn a_book_that_went_away_and_came_back_elsewhere_keeps_its_place() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.put("Shore.m4b", &chapter(1));
    home.scan();
    let tide = home.listed().into_iter().find(|book| book.title == "The Tide").unwrap();
    let books = ["books".to_owned()];
    let tide = home
        .store
        .read(|db| Audiobooks::audiobook(db, asked(&books), &tide.id))
        .unwrap()
        .unwrap();
    home.save(&tide, 0, 5_000, first("operation-0000001"));
    let away = home.dir.path().join("away.mp3");
    fs::rename(home.path("Tide/1.mp3"), &away).unwrap();
    fs::remove_file(home.path("Shore.m4b")).unwrap();
    home.scan();
    assert_eq!(home.listed(), []);
    assert_eq!(home.save(&tide, 0, 0, Guard::Shown { expected: None }), Saved::NotFound);
    fs::create_dir(home.path("New")).unwrap();
    fs::rename(&away, home.path("New/one.mp3")).unwrap();
    home.scan();
    let back = home.only();
    assert_eq!(back.listed.id, tide.listed.id);
    assert_eq!(back.listed.place.map(|place| place.at_ms), Some(5_000));
}

#[test]
fn a_protected_book_is_listed_and_takes_no_place() {
    let home = Home::new();
    home.put("Bought.aax", &chapter(1));
    home.scan();
    let book = home.only();
    assert_eq!(book.listed.state, State::Protected);
    assert_eq!(book.parts, []);
    assert_eq!(home.save(&book, 0, 0, first("operation-0000001")), Saved::NotFound);
}

fn marked() -> Recording {
    let mark = |title: &str, start_ms, end_ms| Mark {
        title: Some(title.to_owned()),
        start_ms,
        end_ms: Some(end_ms),
    };
    Recording {
        marks: vec![
            mark("Dawn", 0, 20_000),
            mark("Noon", 20_000, 40_000),
            mark("Dusk", 40_000, 60_000),
        ],
        ..chapter(1)
    }
}

fn row(title: &str, part: u32, start: i64, end: i64) -> (String, u32, i64, Option<i64>) {
    (title.to_owned(), part, start, Some(end))
}

fn done(home: &Home, revision: u32, correction: Correction<'_>) -> Option<u32> {
    let Corrected::Done(now) = home.correct(revision, correction) else {
        return None;
    };
    Some(now.revision)
}

fn with_marks() -> Home {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    home
}

const MIDDAY: Correction<'_> = Correction::Title {
    chapter: 1,
    title: " Midday ",
};

const LATER: Correction<'_> = Correction::Start {
    chapter: 1,
    start_ms: 25_000,
};

#[test]
fn a_correction_is_made_once_and_only_where_it_fits() {
    let home = with_marks();
    assert_eq!(done(&home, 0, MIDDAY), Some(1));
    assert_eq!(home.correct(0, MIDDAY), Corrected::Changed);
    for start_ms in [0, 40_000, -5] {
        let odd = Correction::Start { chapter: 1, start_ms };
        assert_eq!(home.correct(1, odd), Corrected::Refused, "{start_ms}");
    }
    assert_eq!(done(&home, 1, LATER), Some(2));
    let moved = [
        row("Dawn", 0, 0, 25_000),
        row("Midday", 0, 25_000, 40_000),
        row("Dusk", 0, 40_000, 60_000),
    ];
    assert_eq!(home.shown(), moved);
}

#[test]
fn removed_chapters_leave_their_time_to_the_ones_beside_them() {
    let home = with_marks();
    let remove = |chapter| Correction::Remove { chapter };
    assert_eq!(done(&home, 0, remove(0)), Some(1));
    assert_eq!(done(&home, 1, remove(1)), Some(2));
    assert_eq!(home.shown(), [row("Noon", 0, 0, 60_000)]);
    assert_eq!(home.correct(2, remove(0)), Corrected::Refused);
    assert_eq!(home.correct(2, remove(7)), Corrected::Refused);
}

#[test]
fn corrections_are_taken_back_one_by_one() {
    let home = with_marks();
    let mut seen = vec![home.shown()];
    let removed = [0, 1].map(|chapter| Correction::Remove { chapter });
    for (revision, correction) in (0..).zip([MIDDAY, LATER].into_iter().chain(removed)) {
        assert_eq!(done(&home, revision, correction), Some(revision + 1));
        seen.push(home.shown());
    }
    seen.pop();
    for (revision, before) in (1..=4).rev().zip(seen.into_iter().rev()) {
        assert_eq!(done(&home, revision, Correction::Undo), Some(revision - 1));
        assert_eq!(home.shown(), before);
    }
    assert_eq!(done(&home, 0, Correction::Undo), Some(0));
}

#[test]
fn a_chapter_title_is_a_line_of_text() {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    let long = "a".repeat(301);
    for title in ["", "  ", "two\nlines", long.as_str()] {
        let odd = Correction::Title { chapter: 0, title };
        assert_eq!(home.correct(0, odd), Corrected::Refused, "{title:?}");
    }
}

#[test]
fn corrected_chapters_follow_their_file() {
    let home = Home::new();
    home.put("Tide/2.mp3", &chapter(2));
    home.put("Tide/3.mp3", &chapter(3));
    home.scan();
    let second = Correction::Title {
        chapter: 1,
        title: "The Storm",
    };
    assert!(matches!(home.correct(0, second), Corrected::Done(_)));
    assert_eq!(
        home.correct(1, Correction::Remove { chapter: 1 }),
        Corrected::Refused,
        "a file always has a chapter"
    );
    home.put("Tide/1.mp3", &chapter(1));
    fs::rename(home.path("Tide/3.mp3"), home.path("Tide/last.mp3")).unwrap();
    home.scan();
    assert_eq!(home.shown()[2], row("The Storm", 2, 0, 60_000));
    let away = home.dir.path().join("away");
    fs::rename(home.path("Tide"), &away).unwrap();
    home.scan();
    assert_eq!(home.listed(), []);
    fs::rename(&away, home.path("Back")).unwrap();
    home.scan();
    assert_eq!(home.shown()[2], row("The Storm", 2, 0, 60_000));
}

#[test]
fn music_stays_with_its_chapter_when_another_is_removed() {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    let book = home.only();
    let quiet = Choice {
        kind: Kind::None,
        source: String::new(),
        item: String::new(),
        title: String::new(),
    };
    let chapters = ["heard:2".to_owned()];
    let change = NewMusic {
        on: None,
        chapters: Some(&chapters),
        choice: Some(Some(&quiet)),
    };
    let books = ["books".to_owned()];
    let music = || {
        let read = |db: &Connection| Audiobooks::music(db, asked(&books), &book.listed.id);
        let chosen = home.store.read(read).unwrap().unwrap();
        chosen
            .chapters
            .into_iter()
            .map(|(chapter, _)| chapter)
            .collect::<Vec<_>>()
    };
    home.store
        .write(|tx| Audiobooks::choose_music(tx, asked(&books), &book.listed.id, change, 200))
        .unwrap();
    assert_eq!(music(), ["heard:2"]);
    home.correct(0, Correction::Remove { chapter: 0 });
    assert_eq!(music(), ["heard:1"]);
    home.correct(1, Correction::Remove { chapter: 1 });
    assert_eq!(music(), [""; 0]);
    home.correct(2, Correction::Undo);
    home.correct(1, Correction::Undo);
    assert_eq!(music(), ["heard:2"]);
}

#[test]
fn numbers_that_only_count_the_chapters_are_not_shown() {
    let home = Home::new();
    let mut told = marked();
    for (number, mark) in (1..).zip(&mut told.marks) {
        mark.title = mark.title.take().map(|title| format!("{number:02} {title}"));
    }
    home.put("Tide.m4b", &told);
    home.scan();
    let titles = || home.shown().into_iter().map(|chapter| chapter.0).collect::<Vec<_>>();
    assert_eq!(titles(), ["Dawn", "Noon", "Dusk"]);
    let title = Correction::Title {
        chapter: 0,
        title: "01 First light",
    };
    assert!(matches!(home.correct(0, title), Corrected::Done(_)));
    assert_eq!(titles(), ["01 First light", "Noon", "Dusk"]);
}
