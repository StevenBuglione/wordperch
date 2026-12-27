use std::collections::HashMap;
use std::collections::HashSet;
use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::java;
use wordperch_core::language::Language;

use super::{BOOK, DAY, EDITION, FIRST, NOW, OTHER, READER, SECOND_BOOK, held, place, refused, some};
use crate::account::Account;
use crate::inbox::{InboxCalls, Item};
use crate::marks::{Change, MarksCalls, Verdict};
use crate::position::Position;
use crate::stats::{GoalsChange, StatsCalls};

fn setting(name: &str, value: &str) -> Vec<(String, String)> {
    vec![(name.to_owned(), value.to_owned())]
}

fn goals(books_per_year: Option<i32>, revision: i64) -> GoalsChange {
    GoalsChange {
        books_per_year,
        minutes_per_day: None,
        revision,
    }
}

pub fn preferences_change_only_to_allowed_values<D: Db, R: Account<D> + Position<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
    D::Error: Debug,
{
    let defaults = held("defaults", R::preferences(db, READER))?;
    assert_eq!(defaults.value("notify.quiet"), "22-7");
    assert_eq!(defaults.value("ask.keepDays"), "90");
    for (step, values) in [
        ("an unknown setting", setting("ui.colour", "red")),
        ("a value not offered", setting("ask.keepDays", "5")),
        ("no values at all", Vec::new()),
    ] {
        refused(step, R::change(db, READER, &values, NOW), "invalid_preferences")?;
    }
    let quiet = held("change", R::change(db, READER, &setting("notify.quiet", "23-8"), NOW))?;
    assert_eq!(quiet.value("notify.quiet"), "23-8");
    assert_eq!(
        held("read back", R::preferences(db, READER))?.value("notify.quiet"),
        "23-8"
    );
    assert_eq!(
        held("another reader", R::preferences(db, OTHER))?.value("notify.quiet"),
        "22-7"
    );
    let before = held("data", R::data(db, READER))?;
    assert_eq!((before.books, before.asks, before.ask_keep_days), (0, 2, 90));
    let kept = held("keep a week", R::change(db, READER, &setting("ask.keepDays", "7"), NOW))?;
    assert_eq!(kept.value("ask.keepDays"), "7");
    held(
        "start a book",
        R::save(db, READER, EDITION, "operation-0000001", 0, &place(FIRST, 4, None)),
    )?;
    let after = held("data after", R::data(db, READER))?;
    assert_eq!((after.books, after.asks, after.ask_keep_days), (1, 1, 7));
    let log = held("ai log", R::ai_log(db, READER, Language::English))?;
    assert_eq!(
        log.entries.iter().map(|e| e.why.as_str()).collect::<Vec<_>>(),
        ["You asked: \u{201c}Where is Mara going?\u{201d}"]
    );
    held("prune", R::prune(db, READER, NOW + 30 * DAY))?;
    assert_eq!(held("data after pruning", R::data(db, READER))?.asks, 0);
    Ok(())
}

pub fn marks_queue_rate_and_finish_a_book<D: Db, R: MarksCalls<D> + Position<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
    D::Error: Debug,
{
    let queue = Change {
        next: Some(true),
        ..Change::default()
    };
    let queued = held("queue", R::mark(db, READER, BOOK, &queue, NOW))?;
    assert!(queued.next && !queued.finished);
    held("queue another", R::mark(db, READER, SECOND_BOOK, &queue, NOW + 1))?;
    assert_eq!(held("up next", R::marked(db, READER, "next"))?, [SECOND_BOOK, BOOK]);
    let order = [BOOK.to_owned(), SECOND_BOOK.to_owned(), "elsewhere".to_owned()];
    held("reorder", R::reorder_up_next(db, READER, &order, NOW + 10))?;
    assert_eq!(held("reordered", R::marked(db, READER, "next"))?, [BOOK, SECOND_BOOK]);
    refused(
        "rate with an unknown rating",
        R::mark(
            db,
            READER,
            BOOK,
            &Change {
                rating: Some("meh".to_owned()),
                ..Change::default()
            },
            NOW,
        ),
        "invalid_preferences",
    )?;
    held(
        "start the book",
        R::save(db, READER, EDITION, "operation-0000001", 0, &place(FIRST, 4, None)),
    )?;
    let finish = Change {
        finished: Some(true),
        rating: Some("loved".to_owned()),
        ..Change::default()
    };
    let finished = held("finish", R::mark(db, READER, BOOK, &finish, NOW + 20))?;
    assert!(finished.finished && !finished.next && !finished.hidden);
    assert_eq!(finished.rating.as_deref(), Some("loved"));
    assert_eq!(held("finished books", R::marked(db, READER, "finished"))?, [BOOK]);
    assert_eq!(
        held("up next after finishing", R::marked(db, READER, "next"))?,
        [SECOND_BOOK]
    );
    let theirs = held("another reader's marks", R::marks(db, OTHER, BOOK))?;
    assert!(!theirs.finished && !theirs.next && theirs.rating.is_none());
    held("start over", R::start_over(db, READER, BOOK))?;
    let over = held("marks after starting over", R::marks(db, READER, BOOK))?;
    assert!(!over.finished);
    assert_eq!(over.rating.as_deref(), Some("loved"));
    assert_eq!(
        held("place after starting over", R::checkpoint(db, READER, EDITION))?,
        None
    );
    Ok(())
}

pub fn verdicts_are_the_readers_own_and_carry_the_last_finish<D: Db, R: MarksCalls<D>>(
    db: &D::Conn,
) -> Result<(), String>
where
    D::Failure: Debug,
    D::Error: Debug,
{
    let finish = |on: bool, rating: Option<&str>| Change {
        finished: Some(on),
        rating: rating.map(str::to_owned),
        ..Change::default()
    };
    held("finish", R::mark(db, READER, BOOK, &finish(true, Some("loved")), NOW))?;
    held("unmark", R::mark(db, READER, BOOK, &finish(false, None), NOW + DAY))?;
    held(
        "finish again",
        R::mark(db, READER, BOOK, &finish(true, None), NOW + 2 * DAY),
    )?;
    held(
        "another reader's",
        R::mark(db, OTHER, SECOND_BOOK, &finish(true, Some("not")), NOW + 3 * DAY),
    )?;
    let asked = [BOOK, SECOND_BOOK, "elsewhere"];
    let own = held("own verdicts", R::verdicts(db, READER, &asked))?;
    let loved = Verdict {
        rating: Some("loved".to_owned()),
        finished_at: Some(NOW + 2 * DAY),
    };
    assert_eq!(own, HashMap::from([(BOOK.to_owned(), loved)]));
    let theirs = held("another reader's verdicts", R::verdicts(db, OTHER, &asked))?;
    assert_eq!(theirs.keys().collect::<Vec<_>>(), [SECOND_BOOK]);
    assert!(held("nothing asked", R::verdicts(db, READER, &[]))?.is_empty());
    Ok(())
}

pub fn goals_change_only_from_the_revision_seen<D: Db, R: StatsCalls<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    refused(
        "a goal of no books",
        R::set_goals(db, READER, &goals(Some(0), 0), NOW),
        "invalid_goals",
    )?;
    refused(
        "a goal from a revision never seen",
        R::set_goals(db, READER, &goals(Some(5), 3), NOW),
        "reading_goals_changed",
    )?;
    let set = held("set", R::set_goals(db, READER, &goals(Some(5), 0), NOW))?;
    assert_eq!((set.books_per_year, set.revision), (Some(5), 1));
    refused(
        "a goal from the old revision",
        R::set_goals(db, READER, &goals(Some(8), 0), NOW + 1),
        "reading_goals_changed",
    )?;
    let stats = held("stats", R::stats(db, READER, &java::zone(None), NOW * 1000))?;
    assert_eq!((stats.goals.books_per_year, stats.goals.revision), (Some(5), 1));
    let cleared = held("clear", R::set_goals(db, READER, &goals(None, 1), NOW + 2))?;
    assert_eq!((cleared.books_per_year, cleared.revision), (None, 2));
    let theirs = held(
        "another reader's stats",
        R::stats(db, OTHER, &java::zone(None), NOW * 1000),
    )?;
    assert_eq!((theirs.goals.books_per_year, theirs.goals.revision), (None, 0));
    Ok(())
}

pub fn the_inbox_shows_only_what_the_reader_may_see<D: Db, R: InboxCalls<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let mut asked: Vec<String> = Vec::new();
    let mut visible = |ids: &[String]| -> Result<HashSet<String>, D::Failure> {
        asked.extend(ids.iter().cloned());
        Ok(ids.iter().filter(|id| id.as_str() != SECOND_BOOK).cloned().collect())
    };
    let inbox = held(
        "inbox",
        R::inbox(db, READER, None, Language::English, NOW, &mut visible),
    )?;
    assert!(asked.iter().any(|id| id == SECOND_BOOK), "{asked:?}");
    assert_eq!(
        inbox.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        ["kept-note", "kept-waits", "kept-loan"]
    );
    let note = some("note", inbox.items.first())?;
    assert_eq!(
        (note.title.as_str(), note.body.as_str()),
        ("Bo answered", "The quay is safe.")
    );
    assert_eq!(
        (note.book_id.as_deref(), note.waits_for, note.unread),
        (Some(BOOK), None, true)
    );
    let waits = some("waiting reply", inbox.items.get(1))?;
    assert_eq!(waits.title, "A reply waits for Chapter 3");
    assert_eq!((waits.waits_for, waits.unread), (Some(3), true));
    let loan = some("loan", inbox.items.get(2))?;
    assert_eq!((loan.book_id.as_deref(), loan.unread), (None, false));
    assert_eq!(inbox.unread, 2);
    let mut everything = |ids: &[String]| -> Result<HashSet<String>, D::Failure> { Ok(ids.iter().cloned().collect()) };
    let spanish = held(
        "inbox in Spanish",
        R::inbox(db, READER, None, Language::Spanish, NOW, &mut everything),
    )?;
    let titles: Vec<&str> = spanish.items.iter().map(|item| item.title.as_str()).collect();
    assert!(titles.contains(&"Una respuesta espera al capítulo 3"), "{titles:?}");
    assert!(titles.contains(&"Bo answered"), "{titles:?}");
    let theirs = held(
        "another reader's inbox",
        R::inbox(db, OTHER, None, Language::English, NOW, &mut everything),
    )?;
    assert_eq!(theirs.items, Vec::<Item>::new());
    assert_eq!(theirs.unread, 0);
    Ok(())
}
