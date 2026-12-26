use std::fmt::Debug;

use wordperch_content::cover::{Checked, Verdict};
use wordperch_core::db::Db;

use super::{BOOK, DAY, NOW, OTHER, READER, SOURCE, empty, held, some, strings};
use crate::catalog::query::{Scope, View};
use crate::cover_checks::{CoverChecks, CoverState, Due, Judged, Seen};
use crate::first_published::{ADMIN, FirstPublished, LIBRARY, Learned};

const SEEDED: &str = "90";

fn view(section: &str) -> View {
    View {
        sources: vec![Scope {
            connection: SOURCE.to_owned(),
            sections: strings(&[section]),
            age: None,
            listed: None,
        }],
        by_key: false,
    }
}

fn seen(verdict: Verdict, digest: &[u8]) -> Seen {
    Seen {
        digest: digest.to_vec(),
        checked: Some(Checked {
            verdict,
            print: digest.to_vec(),
        }),
    }
}

fn waiting<D: Db, C: CoverChecks<D>>(db: &D::Conn, now: i64) -> Result<Option<Due>, String>
where
    D::Error: Debug,
{
    let due = held("due", C::due(db, &view(SEEDED), None, 10, now))?;
    assert_eq!(
        due.len(),
        held("count", C::due_count(db, &view(SEEDED), now))?,
        "{due:?}"
    );
    Ok(due.into_iter().next())
}

fn state<D: Db, C: CoverChecks<D>>(db: &D::Conn, principal: &str) -> Result<Option<CoverState>, String>
where
    D::Error: Debug,
{
    Ok(held("states", C::cover_states(db, principal, &[BOOK, "unknown"]))?.remove(BOOK))
}

pub fn a_cover_is_checked_once_until_its_file_changes<D: Db, C: CoverChecks<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    assert_eq!(held("hidden", C::due_count(db, &view("91"), NOW))?, 0);
    let book = some("due", waiting::<D, C>(db, NOW)?)?;
    assert_eq!(book.copy, BOOK);
    let after = held("after", C::due(db, &view(SEEDED), Some(BOOK), 10, NOW))?;
    assert!(after.is_empty(), "{after:?}");
    assert_eq!(state::<D, C>(db, READER)?, None);

    assert!(!held("never seen", C::ever_seen(db, &view(SEEDED)))?);
    held("keep", C::keep(db, &book, Some(&seen(Verdict::Cover, b"one")), NOW))?;
    assert!(held("seen", C::ever_seen(db, &view(SEEDED)))?);
    assert_eq!(waiting::<D, C>(db, NOW + 30 * DAY)?, None);
    assert_eq!(state::<D, C>(db, READER)?, None);
    assert_eq!(held("same", C::replaced_file(db, BOOK, b"one"))?, None);
    assert_eq!(held("changed", C::replaced_file(db, BOOK, b"two"))?, Some(book.clone()));
    assert_eq!(held("unchecked", C::replaced_file(db, "unknown", b"two"))?, None);

    held("none", C::keep(db, &book, None, NOW))?;
    assert_eq!(state::<D, C>(db, READER)?, Some(CoverState::None));
    assert_eq!(waiting::<D, C>(db, NOW + DAY)?, None);
    assert_eq!(waiting::<D, C>(db, NOW + 8 * DAY)?, Some(book));
    Ok(())
}

pub fn a_work_keeps_the_year_the_best_place_gives<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    L: FirstPublished<D>,
{
    let keep = |origin, year| {
        let learned = Learned {
            book: BOOK,
            origin,
            year,
        };
        held(
            "keep a year",
            <L as FirstPublished<D>>::keep_first_published(db, learned, NOW),
        )
    };
    let known = || {
        held(
            "the year",
            <L as FirstPublished<D>>::first_published(db, &[BOOK, "missing"]),
        )
    };
    empty("nothing known", &known()?.into_keys().collect::<Vec<_>>());
    for (origin, year, expected) in [
        ("some-source", Some(-380), Some(-380)),
        ("another-source", Some(1912), Some(1912)),
        (LIBRARY, Some(1911), Some(1911)),
        (ADMIN, Some(1910), Some(1910)),
        ("some-source", Some(1950), Some(1910)),
        (ADMIN, None, Some(1911)),
        (LIBRARY, Some(0), Some(1912)),
        ("another-source", None, Some(1950)),
        ("some-source", None, None),
    ] {
        keep(origin, year)?;
        assert_eq!(known()?.get(BOOK).copied(), expected, "after {origin} said {year:?}");
    }
    Ok(())
}

pub fn a_replaced_cover_is_brought_back_for_one_reader<D: Db, C: CoverChecks<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    let book = some("due", waiting::<D, C>(db, NOW)?)?;
    held("early", C::choose_cover(db, READER, BOOK, true, NOW))?;
    assert_eq!(state::<D, C>(db, READER)?, None);
    held("keep", C::keep(db, &book, Some(&seen(Verdict::Blank, b"one")), NOW))?;
    assert_eq!(state::<D, C>(db, READER)?, Some(CoverState::Original));
    assert_eq!(state::<D, C>(db, OTHER)?, Some(CoverState::Replaced));
    held("again", C::choose_cover(db, READER, BOOK, true, NOW + 1))?;
    held("back", C::choose_cover(db, READER, BOOK, false, NOW + 2))?;
    assert_eq!(state::<D, C>(db, READER)?, Some(CoverState::Replaced));
    held("plain", C::keep(db, &book, Some(&seen(Verdict::Plain, b"two")), NOW))?;
    assert_eq!(state::<D, C>(db, READER)?, None);
    let printed = held("printed", C::printed(db))?;
    let digests: Vec<&[u8]> = printed.iter().map(|book| book.digest.as_slice()).collect();
    assert_eq!(digests, [b"two"]);
    let mut judged = Judged {
        copy: book.copy.clone(),
        digest: b"one".to_vec(),
        borrowed: true,
    };
    let keep = |judged: &Judged| held("borrowed", C::keep_borrowed(db, std::slice::from_ref(judged)));
    assert_eq!(keep(&judged)?, 0, "the cover was replaced since");
    assert_eq!(state::<D, C>(db, READER)?, None);
    judged.digest = b"two".to_vec();
    assert_eq!(keep(&judged)?, 1);
    assert_eq!(state::<D, C>(db, READER)?, Some(CoverState::Replaced));
    Ok(())
}
