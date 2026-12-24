use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::Folders;
use crate::adding::Adding;

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_fresh_database_is_ready<D: Db, T: Folders<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    assert!(held("empty library", T::list(db, "unknown"))?.is_empty());
    Ok(())
}

pub fn nothing_is_added_yet<D: Db, T: Adding<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    assert_eq!(held("waiting", T::waiting(db))?, []);
    assert!(held("kept", T::kept(db))?.is_empty());
    assert!(held("shared library", T::library(db, None))?.is_none());
    assert!(held("own library", T::library(db, Some("someone")))?.is_none());
    assert_eq!(
        held("own sections", T::own_sections(db, "someone"))?,
        Vec::<String>::new()
    );
    assert!(held("nothing to forget", T::forget(db, "someone", 1))?.is_none());
    assert!(held("no metadata", T::metadata(db, "unknown"))?.is_none());
    Ok(())
}

#[macro_export]
macro_rules! folders_contract {
    ($db:ty, $folders:ty, $fresh:expr) => {
        #[test]
        fn a_fresh_database_is_ready() {
            let db = $fresh;
            $crate::contract::a_fresh_database_is_ready::<$db, $folders>(&db).unwrap();
        }

        #[test]
        fn nothing_is_added_yet() {
            let db = $fresh;
            $crate::contract::nothing_is_added_yet::<$db, $folders>(&db).unwrap();
        }
    };
}
