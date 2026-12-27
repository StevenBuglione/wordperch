use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::reading::checkpoint::Reading;

use crate::{Asked, Audiobooks, Guard, Kept, NewMusic, NewPlace, Page, Saved};

const NOBODY: Asked<'_> = Asked {
    reader: "someone",
    libraries: &[],
};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_fresh_database_has_no_audiobooks<D: Db, T: Audiobooks<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let page = Page { offset: 0, limit: 50 };
    assert_eq!(held("list", T::list(db, NOBODY, page))?, (Vec::new(), 0));
    assert!(held("one", T::audiobook(db, NOBODY, "unknown"))?.is_none());
    assert!(held("part", T::part(db, NOBODY, "unknown", 0))?.is_none());
    assert!(held("cover", T::cover(db, NOBODY, "unknown"))?.is_none());
    assert!(held("music", T::music(db, NOBODY, "unknown"))?.is_none());
    assert_eq!(held("exported", T::exported(db, "someone"))?, Vec::new());
    assert!(T::forget_library(db, "unknown").is_ok());
    Ok(())
}

pub fn an_unknown_audiobook_keeps_nothing<D: Db, T: Audiobooks<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let guards = [
        Guard::Shown { expected: None },
        Guard::Revision {
            expected: 0,
            operation: "0123456789abcdef",
        },
    ];
    for guard in guards {
        let place = NewPlace {
            version: "",
            part: 0,
            at_ms: 0,
            device: None,
            guard,
            reading: Reading::default(),
        };
        assert_eq!(held("save", T::save(tx, NOBODY, "unknown", place, 1))?, Saved::NotFound);
    }
    let on = NewMusic {
        choice: None,
        chapters: None,
        on: Some(true),
    };
    assert!(held("music", T::choose_music(tx, NOBODY, "unknown", on, 1))?.is_none());
    let kept = Kept {
        book_id: String::new(),
        title: "The Tide".to_owned(),
        audiobook_id: "unknown".to_owned(),
        version: String::new(),
        narrator: None,
        place: None,
        music: Vec::new(),
    };
    let restored = held("restore", T::restore(tx, NOBODY, &[kept], 1))?;
    assert_eq!(restored.missing, ["The Tide"]);
    Ok(())
}

#[macro_export]
macro_rules! audiobooks_contract {
    ($db:ty, $audiobooks:ty, $fresh:expr) => {
        #[test]
        fn a_fresh_database_has_no_audiobooks() {
            let db = $fresh;
            $crate::contract::a_fresh_database_has_no_audiobooks::<$db, $audiobooks>(&db).unwrap();
        }

        #[test]
        fn an_unknown_audiobook_keeps_nothing() {
            let mut db = $fresh;
            let tx = db.transaction().unwrap();
            $crate::contract::an_unknown_audiobook_keeps_nothing::<$db, $audiobooks>(&tx).unwrap();
        }
    };
}
