use std::path::Path;

use rusqlite::Connection;
use wordperch_jobs_api::backup::Ended;
use wordperch_jobs_api::{Action, Backup, Controlled, Queue, Registered, Run, ServerJob, Share, Submission};
use wordperch_store::snapshot::Manifest;
use wordperch_store::{Sqlite, Store};

#[derive(Debug, Clone, Copy, Default)]
pub struct Jobs;

impl Queue<Sqlite> for Jobs {
    #[inline]
    fn waiting(db: &Connection, share: Share<'_>) -> rusqlite::Result<bool> {
        crate::waiting(db, share)
    }

    #[inline]
    fn claim(db: &Connection, share: Share<'_>, token: &str, now: i64) -> rusqlite::Result<Option<Run>> {
        crate::claim(db, share, token, now)
    }

    #[inline]
    fn report(
        db: &Connection,
        run: &Run,
        done: i64,
        total: Option<i64>,
        checkpoint: Option<&str>,
    ) -> rusqlite::Result<bool> {
        crate::report(db, run, done, total, checkpoint)
    }

    #[inline]
    fn finish(db: &Connection, run: &Run, state: &str, failure: Option<&str>, now: i64) -> rusqlite::Result<()> {
        crate::finish(db, run, state, failure, now)
    }

    #[inline]
    fn release(db: &Connection, run: &Run) -> rusqlite::Result<()> {
        crate::release(db, run)
    }

    #[inline]
    fn recover(db: &Connection, now: i64) -> rusqlite::Result<usize> {
        crate::recover(db, now)
    }

    #[inline]
    fn open_state(db: &Connection, kind: &str, subject: &str) -> rusqlite::Result<Option<String>> {
        crate::open_state(db, kind, subject)
    }

    #[inline]
    fn submit(db: &Connection, job: Submission<'_>, now: i64) -> rusqlite::Result<String> {
        crate::submit(db, job.id, job.kind, job.subject, job.title, job.principal, now)
    }

    #[inline]
    fn wants(db: &Connection, kind: &str, subject: &str, within: i64, now: i64) -> rusqlite::Result<bool> {
        crate::wants(db, kind, subject, within, now)
    }

    #[inline]
    fn submit_unless_finished(
        db: &Connection,
        job: Submission<'_>,
        within: i64,
        now: i64,
    ) -> rusqlite::Result<Option<String>> {
        crate::submit_unless_finished(db, job.id, job.kind, job.subject, job.title, job.principal, within, now)
    }

    #[inline]
    fn control(
        db: &Connection,
        id: &str,
        action: Action,
        registered: Registered,
        now: i64,
    ) -> rusqlite::Result<Controlled> {
        crate::control(db, id, action, registered, now)
    }

    #[inline]
    fn prune(db: &Connection, now: i64) -> rusqlite::Result<usize> {
        crate::prune(db, now)
    }

    #[inline]
    fn list(db: &Connection, registered: Registered, now: i64) -> rusqlite::Result<Vec<ServerJob>> {
        crate::list(db, registered, now)
    }

    #[inline]
    fn for_reader(
        db: &Connection,
        principal: &str,
        registered: Registered,
        now: i64,
    ) -> rusqlite::Result<Vec<ServerJob>> {
        crate::for_reader(db, principal, registered, now)
    }
}

impl Backup<Sqlite> for Jobs {
    type Manifest = Manifest;

    #[inline]
    fn run(
        store: &Store,
        directory: &Path,
        assets: &Path,
        progress: &mut dyn FnMut(i64, i64) -> bool,
    ) -> Result<Manifest, Ended> {
        crate::backup::run(store, directory, assets, progress)
    }
}
