use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::{Collector, DEVELOPMENT_LASTS, Settings};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn development_mode_ends_by_itself<D: Db, T: Settings<D>>(db: &D::Conn, reader: &str) -> Result<(), String>
where
    D::Error: Debug,
{
    assert_eq!(held("mode", T::mode(db, reader, 1))?, None);
    let mode = held("turn on", T::turn_on(db, reader, 1000))?;
    assert_eq!((mode.since, mode.until), (1000, 1000 + DEVELOPMENT_LASTS));
    assert_eq!(held("mode", T::mode(db, reader, mode.until - 1))?, Some(mode));
    assert_eq!(held("mode", T::mode(db, reader, mode.until))?, None);
    assert_eq!(held("modes", T::modes(db, mode.until))?, []);
    let renewed = held("renew", T::turn_on(db, reader, 5000))?;
    assert_eq!((renewed.since, renewed.until), (1000, 5000 + DEVELOPMENT_LASTS));
    assert!(held("turn off", T::turn_off(db, reader))?);
    assert!(!held("turn off again", T::turn_off(db, reader))?);
    assert_eq!(held("mode", T::mode(db, reader, 1001))?, None);
    Ok(())
}

pub fn nothing_is_sent_until_a_collector_is_entered<D: Db, T: Settings<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    assert_eq!(held("collector", T::collector(db))?, None);
    let entered = Collector {
        address: "https://collector.example.com".to_owned(),
        sealed_key: Some(vec![1, 2, 3]),
        since: 5,
    };
    held("keep", T::keep_collector(db, &entered))?;
    assert_eq!(held("collector", T::collector(db))?, Some(entered));
    assert!(held("drop", T::drop_collector(db))?);
    assert_eq!(held("collector", T::collector(db))?, None);
    Ok(())
}

#[macro_export]
macro_rules! settings_contract {
    ($db:ty, $settings:ty, $fresh:expr, $reader:expr) => {
        #[test]
        fn development_mode_ends_by_itself() {
            let db = $fresh;
            $crate::contract::development_mode_ends_by_itself::<$db, $settings>(&db, $reader).unwrap();
        }

        #[test]
        fn nothing_is_sent_until_a_collector_is_entered() {
            let db = $fresh;
            $crate::contract::nothing_is_sent_until_a_collector_is_entered::<$db, $settings>(&db).unwrap();
        }
    };
}
