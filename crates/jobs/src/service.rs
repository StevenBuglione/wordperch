use std::path::Path;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_jobs_api::alerts::{AlertKind, Alerts, Finding, KnownRelease, Round};
use wordperch_jobs_api::backup::{Clock, Ended, Plan, Saved};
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
    fn under_way(db: &Connection) -> rusqlite::Result<bool> {
        crate::under_way(db)
    }

    #[inline]
    fn queued(db: &Connection) -> rusqlite::Result<u32> {
        crate::queued(db)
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
        crate::submit(db, job, now)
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
        crate::submit_unless_finished(db, job, within, now)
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
    fn list(db: &Connection, registered: Registered, language: Language, now: i64) -> rusqlite::Result<Vec<ServerJob>> {
        crate::list(db, registered, language, now)
    }

    #[inline]
    fn for_reader(
        db: &Connection,
        principal: &str,
        registered: Registered,
        language: Language,
        now: i64,
    ) -> rusqlite::Result<Vec<ServerJob>> {
        crate::for_reader(db, principal, registered, language, now)
    }
}

impl Backup<Sqlite> for Jobs {
    type Manifest = Manifest;

    #[inline]
    fn run(store: &Store, plan: Plan<'_>, progress: &mut dyn FnMut(i64, i64) -> bool) -> Result<Manifest, Ended> {
        crate::backup::run(store, plan, progress)
    }

    #[inline]
    fn list_saved(directory: &Path) -> Vec<Saved> {
        crate::backup::list(directory)
    }

    #[inline]
    fn remove(directory: &Path, name: &str) -> std::io::Result<bool> {
        crate::backup::remove(directory, name)
    }

    #[inline]
    fn adopt(directory: &Path, folder: &Path, made_at: i64) -> std::io::Result<String> {
        crate::backup::adopt(directory, folder, made_at)
    }

    #[inline]
    fn due(saved: &[Saved], clock: Clock) -> bool {
        crate::backup::due(saved, clock)
    }

    #[inline]
    fn next_due(saved: &[Saved], from: Clock, offset: &dyn Fn(i64) -> i64) -> i64 {
        crate::backup::next_due(saved, from, offset)
    }

    #[inline]
    fn missed_nights(last: i64, now: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
        crate::backup::missed_nights(last, now, offset)
    }
}

impl Alerts<Sqlite> for Jobs {
    #[inline]
    fn settle(db: &Connection, round: &Round) -> rusqlite::Result<Vec<Finding>> {
        crate::alerts::settle(db, round)
    }

    #[inline]
    fn standing(db: &Connection, now: i64) -> rusqlite::Result<Vec<Finding>> {
        crate::alerts::standing(db, now)
    }

    #[inline]
    fn set_aside(db: &Connection, now: i64) -> rusqlite::Result<Vec<Finding>> {
        crate::alerts::set_aside(db, now)
    }

    #[inline]
    fn snooze(db: &Connection, kind: AlertKind, subject: &str, until: i64) -> rusqlite::Result<bool> {
        crate::alerts::snooze(db, kind, subject, until)
    }

    #[inline]
    fn failed_backup(db: &Connection) -> rusqlite::Result<Option<i64>> {
        crate::alerts::failed_backup(db)
    }

    #[inline]
    fn finished_backup(db: &Connection) -> rusqlite::Result<Option<i64>> {
        crate::alerts::finished_backup(db)
    }

    #[inline]
    fn tried_nightly(db: &Connection) -> rusqlite::Result<Option<i64>> {
        crate::alerts::tried_nightly(db)
    }

    #[inline]
    fn release(db: &Connection) -> rusqlite::Result<Option<KnownRelease>> {
        crate::alerts::release(db)
    }

    #[inline]
    fn keep_release(db: &Connection, release: &KnownRelease) -> rusqlite::Result<()> {
        crate::alerts::keep_release(db, release)
    }
}
