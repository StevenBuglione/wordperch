use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::{Chosen, Door, Helpers, New, Refused};

const SMALL: &str = r#"{
  "format": 1,
  "name": "On my shelf",
  "icon": "books",
  "shows": [{
    "at": "home",
    "look": [{ "as": "all", "from": "books" }],
    "parts": [{ "covers": { "books": "all" } }]
  }]
}"#;

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn new<'a>(principal: &'a str, file: &'a str, chosen: &'a Chosen) -> New<'a> {
    New {
        principal,
        example: None,
        file,
        chosen,
        on_tv: false,
        operation: "first",
        now: 1_800_000_000,
    }
}

pub fn a_reader_starts_with_nothing<D: Db, T: Helpers<D>>(db: &D::Conn, reader: &str) -> Result<(), String>
where
    D::Failure: Debug,
{
    assert!(!held("server", T::server_off(db))?);
    assert!(!held("off", T::off(db, reader))?);
    assert_eq!(held("reader", T::reader(db, reader))?, crate::Reader::default());
    assert_eq!(held("door", T::door(db, reader))?, Door::MayOffer);
    assert_eq!(held("list", T::list(db, reader))?.len(), 0);
    assert_eq!(held("due", T::due(db, i64::MAX, 10))?.len(), 0);
    assert_eq!(held("happened", T::happened(db, i64::MAX, 10))?.len(), 0);
    Ok(())
}

pub fn helpers_are_off_for_one_reader_or_for_everyone<D: Db, T: Helpers<D>>(
    db: &D::Conn,
    reader: &str,
    other: &str,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    held("turn one off", T::turn_reader(db, reader, true))?;
    assert!(held("off", T::off(db, reader))?);
    assert!(!held("off for the other", T::off(db, other))?);
    held("turn one on", T::turn_reader(db, reader, false))?;
    assert!(!held("off again", T::off(db, reader))?);
    held("turn all off", T::turn_server(db, true))?;
    assert!(held("off", T::off(db, reader))? && held("off for the other", T::off(db, other))?);
    held("turn all on", T::turn_server(db, false))?;
    assert!(!held("off at last", T::off(db, reader))?);
    Ok(())
}

pub fn a_kept_helper_is_its_readers_alone<D: Db, T: Helpers<D>>(
    db: &D::Conn,
    reader: &str,
    other: &str,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let chosen = Chosen::new();
    let kept = held("keep", held("keep", T::keep(db, &new(reader, SMALL, &chosen)))?)?;
    let again = held("again", held("again", T::keep(db, &new(reader, SMALL, &chosen)))?)?;
    assert_eq!(kept, again);
    assert!(!kept.on_tv);
    assert_eq!(held("one", T::one(db, reader, &kept.id))?, Some(kept.clone()));
    assert_eq!(held("other", T::one(db, other, &kept.id))?, None);
    assert!(!held("remove", T::remove(db, other, &kept.id))?);
    assert!(held("remove", T::remove(db, reader, &kept.id))?);
    assert_eq!(held("door", T::door(db, reader))?, Door::MayOffer);
    Ok(())
}

pub fn what_cannot_be_read_is_not_kept<D: Db, T: Helpers<D>>(db: &D::Conn, reader: &str) -> Result<(), String>
where
    D::Failure: Debug,
{
    let refused = held("keep", T::keep(db, &new(reader, "{}", &Chosen::new())))?;
    assert_eq!(refused, Err(Refused::Unreadable));
    Ok(())
}

#[macro_export]
macro_rules! helpers_contract {
    ($db:ty, $helpers:ty, $fresh:expr, $reader:expr, $other:expr) => {
        #[test]
        fn a_reader_starts_with_nothing() {
            $crate::contract::a_reader_starts_with_nothing::<$db, $helpers>(&$fresh, $reader).unwrap();
        }

        #[test]
        fn helpers_are_off_for_one_reader_or_for_everyone() {
            $crate::contract::helpers_are_off_for_one_reader_or_for_everyone::<$db, $helpers>(&$fresh, $reader, $other)
                .unwrap();
        }

        #[test]
        fn a_kept_helper_is_its_readers_alone() {
            $crate::contract::a_kept_helper_is_its_readers_alone::<$db, $helpers>(&$fresh, $reader, $other).unwrap();
        }

        #[test]
        fn what_cannot_be_read_is_not_kept() {
            $crate::contract::what_cannot_be_read_is_not_kept::<$db, $helpers>(&$fresh, $reader).unwrap();
        }
    };
}
