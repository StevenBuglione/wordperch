use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::language::Language;

use crate::Hosts;
use crate::consents::{Change, ConsentsCalls};
use crate::preferences::PreferencesCalls;
use crate::tasks::store::StoreCalls;

const READER: &str = "reader";
const METERED: &str = "openrouter";
const UNMETERED: &str = "openai";

const fn limits(per_task: i64, daily: i64, revision: Option<i64>) -> Change {
    Change {
        per_task: Some(per_task),
        daily: Some(daily),
        revision,
    }
}

const NO_LIMITS: Change = Change {
    per_task: None,
    daily: None,
    revision: None,
};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_metered_consent_is_accepted_revised_and_withdrawn<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + ConsentsCalls<D, I>,
    D::Failure: Debug,
{
    let first = held("accept", I::accept(db, READER, METERED, &limits(100, 1_000, None), 10))?;
    assert_eq!(
        (first.per_task, first.daily, first.revision),
        (Some(100), Some(1_000), 1)
    );
    let revised = held(
        "revise",
        I::accept(db, READER, METERED, &limits(200, 2_000, Some(first.revision)), 20),
    )?;
    assert_eq!(
        (revised.per_task, revised.revision, revised.accepted_at),
        (Some(200), 2, 20)
    );
    let terms = held("terms", I::terms(db, READER, METERED, Language::English))?;
    assert!(terms.metered);
    assert_eq!(terms.consent, Some(revised));
    held("withdraw", I::withdraw(db, READER, METERED))?;
    assert_eq!(
        held("terms again", I::terms(db, READER, METERED, Language::English))?.consent,
        None
    );
    Ok(())
}

pub fn a_stale_consent_revision_is_refused<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + ConsentsCalls<D, I>,
    D::Failure: Debug,
{
    held("accept", I::accept(db, READER, METERED, &limits(100, 1_000, None), 10))?;
    assert!(I::accept(db, READER, METERED, &limits(100, 1_000, None), 11).is_err());
    assert!(I::accept(db, READER, METERED, &limits(100, 1_000, Some(9)), 12).is_err());
    Ok(())
}

pub fn spend_limits_follow_whether_the_provider_is_metered<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + ConsentsCalls<D, I>,
    D::Failure: Debug,
{
    assert!(I::accept(db, READER, METERED, &NO_LIMITS, 10).is_err());
    assert!(I::accept(db, READER, METERED, &limits(2_000, 1_000, None), 10).is_err());
    assert!(I::accept(db, READER, UNMETERED, &limits(100, 1_000, None), 10).is_err());
    let unmetered = held("accept", I::accept(db, READER, UNMETERED, &NO_LIMITS, 10))?;
    assert_eq!((unmetered.per_task, unmetered.daily), (None, None));
    Ok(())
}

pub fn an_unknown_provider_is_refused<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + ConsentsCalls<D, I>,
    D::Failure: Debug,
{
    assert!(I::terms(db, READER, "nowhere", Language::English).is_err());
    assert!(I::accept(db, READER, "nowhere", &NO_LIMITS, 10).is_err());
    assert!(I::withdraw(db, READER, "nowhere").is_err());
    Ok(())
}

pub fn a_reader_without_preferences_reads_the_defaults<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + PreferencesCalls<D, I>,
    D::Failure: Debug,
{
    let stored = held("read", I::read(db, READER))?;
    assert_eq!(stored.revision, 0);
    assert_eq!(stored.settings, crate::preferences::Preferences::default());
    Ok(())
}

pub fn a_sweep_with_nothing_running_marks_nothing<D, I>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    I: Hosts<D> + StoreCalls<D, I>,
    D::Failure: Debug,
{
    assert_eq!(held("sweep", I::sweep(db, 10))?, 0);
    Ok(())
}

#[macro_export]
macro_rules! intelligence_contract {
    ($db:ty, $intelligence:ty, $fresh:expr) => {
        #[test]
        fn a_metered_consent_is_accepted_revised_and_withdrawn() {
            let db = $fresh;
            $crate::contract::a_metered_consent_is_accepted_revised_and_withdrawn::<$db, $intelligence>(&db).unwrap();
        }

        #[test]
        fn a_stale_consent_revision_is_refused() {
            let db = $fresh;
            $crate::contract::a_stale_consent_revision_is_refused::<$db, $intelligence>(&db).unwrap();
        }

        #[test]
        fn spend_limits_follow_whether_the_provider_is_metered() {
            let db = $fresh;
            $crate::contract::spend_limits_follow_whether_the_provider_is_metered::<$db, $intelligence>(&db).unwrap();
        }

        #[test]
        fn an_unknown_provider_is_refused() {
            let db = $fresh;
            $crate::contract::an_unknown_provider_is_refused::<$db, $intelligence>(&db).unwrap();
        }

        #[test]
        fn a_reader_without_preferences_reads_the_defaults() {
            let db = $fresh;
            $crate::contract::a_reader_without_preferences_reads_the_defaults::<$db, $intelligence>(&db).unwrap();
        }

        #[test]
        fn a_sweep_with_nothing_running_marks_nothing() {
            let db = $fresh;
            $crate::contract::a_sweep_with_nothing_running_marks_nothing::<$db, $intelligence>(&db).unwrap();
        }
    };
}
