use std::fmt::Debug;
use wordperch_core::language::Language;

use wordperch_core::db::Db;

use crate::{Action, Controlled, Queue, Registered, Share, Submission};

const SHARE: Share<'static> = Share {
    kind: "backup",
    prefix: "server",
};

const EVERYTHING: Registered = Registered {
    library: true,
    catalog_syncs: true,
};

fn job(id: &str) -> Submission<'_> {
    Submission {
        id,
        kind: "backup",
        subject: "server",
        title: "Back up the server",
        principal: None,
    }
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_second_submission_joins_the_open_job<D: Db, Q: Queue<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    let first = held("submit", Q::submit(db, job("j1"), 100))?;
    let second = held("submit again", Q::submit(db, job("j2"), 101))?;
    assert_eq!(first, second);
    assert_eq!(
        held("open state", Q::open_state(db, "backup", "server"))?.as_deref(),
        Some("queued")
    );
    Ok(())
}

pub fn a_claimed_job_runs_once_and_finishes<D: Db, Q: Queue<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    held("submit", Q::submit(db, job("j1"), 100))?;
    assert!(held("waiting", Q::waiting(db, SHARE))?);
    let run = held("claim", Q::claim(db, SHARE, "token", 110))?;
    let Some(run) = run else {
        return Err("a queued job is claimed".to_owned());
    };
    assert_eq!(run.id, "j1");
    assert!(held("claim again", Q::claim(db, SHARE, "other", 111))?.is_none());
    held("finish", Q::finish(db, &run, "done", None, 120))?;
    assert!(held("open state", Q::open_state(db, "backup", "server"))?.is_none());
    assert!(!held("waiting", Q::waiting(db, SHARE))?);
    Ok(())
}

pub fn a_released_job_waits_again<D: Db, Q: Queue<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    held("submit", Q::submit(db, job("j1"), 100))?;
    let Some(run) = held("claim", Q::claim(db, SHARE, "token", 110))? else {
        return Err("a queued job is claimed".to_owned());
    };
    held("release", Q::release(db, &run))?;
    assert!(held("waiting", Q::waiting(db, SHARE))?);
    Ok(())
}

pub fn a_recent_finish_is_not_wanted_again<D: Db, Q: Queue<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    held("submit", Q::submit(db, job("j1"), 100))?;
    let Some(run) = held("claim", Q::claim(db, SHARE, "token", 110))? else {
        return Err("a queued job is claimed".to_owned());
    };
    held("finish", Q::finish(db, &run, "done", None, 120))?;
    assert!(!held("wants", Q::wants(db, "backup", "server", 50, 130))?);
    assert!(held("wants later", Q::wants(db, "backup", "server", 10, 200))?);
    assert!(held("skip", Q::submit_unless_finished(db, job("j2"), 50, 130))?.is_none());
    Ok(())
}

pub fn a_cancelled_job_leaves_the_queue<D: Db, Q: Queue<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Error: Debug,
{
    held("submit", Q::submit(db, job("j1"), 100))?;
    let controlled = held("cancel", Q::control(db, "j1", Action::Cancel, EVERYTHING, 110))?;
    assert!(matches!(controlled, Controlled::Done { .. }));
    assert!(held("open state", Q::open_state(db, "backup", "server"))?.is_none());
    assert_eq!(held("list", Q::list(db, EVERYTHING, Language::English, 120))?.len(), 1);
    assert_eq!(held("prune", Q::prune(db, 120 + 8 * 86_400))?, 1);
    Ok(())
}

#[macro_export]
macro_rules! queue_contract {
    ($db:ty, $queue:ty, $fresh:expr) => {
        #[test]
        fn a_second_submission_joins_the_open_job() {
            let db = $fresh;
            $crate::contract::a_second_submission_joins_the_open_job::<$db, $queue>(&db).unwrap();
        }

        #[test]
        fn a_claimed_job_runs_once_and_finishes() {
            let db = $fresh;
            $crate::contract::a_claimed_job_runs_once_and_finishes::<$db, $queue>(&db).unwrap();
        }

        #[test]
        fn a_released_job_waits_again() {
            let db = $fresh;
            $crate::contract::a_released_job_waits_again::<$db, $queue>(&db).unwrap();
        }

        #[test]
        fn a_recent_finish_is_not_wanted_again() {
            let db = $fresh;
            $crate::contract::a_recent_finish_is_not_wanted_again::<$db, $queue>(&db).unwrap();
        }

        #[test]
        fn a_cancelled_job_leaves_the_queue() {
            let db = $fresh;
            $crate::contract::a_cancelled_job_leaves_the_queue::<$db, $queue>(&db).unwrap();
        }
    };
}
