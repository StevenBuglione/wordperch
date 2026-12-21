use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::Folders;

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

#[macro_export]
macro_rules! folders_contract {
    ($db:ty, $folders:ty, $fresh:expr) => {
        #[test]
        fn a_fresh_database_is_ready() {
            let db = $fresh;
            $crate::contract::a_fresh_database_is_ready::<$db, $folders>(&db).unwrap();
        }
    };
}
