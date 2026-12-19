use super::{AdminJobs, Batch, Batches, Connection, Deleted, Error, Job, Result, Schedule, Update, Zoned};
use wordperch_store::Sqlite;

impl wordperch_study_api::metadata::Metadata<Sqlite> for crate::Study {
    #[inline]
    fn batch(db: &Connection, principal: &str, id: &str) -> Result<Batch> {
        super::batch(db, principal, id)
    }

    #[inline]
    fn batches(db: &Connection, principal: &str) -> Result<Batches> {
        super::batches(db, principal)
    }

    #[inline]
    fn job(db: &Connection, principal: &str, id: &str) -> Result<Job> {
        super::job(db, principal, id)
    }

    #[inline]
    fn job_owner(db: &Connection, id: &str) -> Result<String> {
        super::job_owner(db, id)
    }

    #[inline]
    fn cancel(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Job> {
        super::cancel(db, principal, id, now)
    }

    #[inline]
    fn retry(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Job> {
        super::retry(db, principal, id, now)
    }

    #[inline]
    fn admin_jobs(db: &Connection) -> Result<AdminJobs> {
        super::admin_jobs(db)
    }

    #[inline]
    fn schedule(db: &Connection, principal: &str, id: &str) -> Result<Zoned<Schedule>> {
        super::schedule(db, principal, id)
    }

    #[inline]
    fn schedules(db: &Connection, principal: &str) -> Result<Zoned<Vec<Schedule>>> {
        super::schedules(db, principal)
    }

    #[inline]
    fn update(db: &Connection, principal: &str, id: &str, change: &Update, now: i64) -> Result<Zoned<Schedule>> {
        super::update(db, principal, id, change, now)
    }

    #[inline]
    fn delete(db: &Connection, principal: &str, id: &str) -> Result<Zoned<Deleted>> {
        super::delete(db, principal, id)
    }

    #[inline]
    fn no_provider(provider_id: Option<&str>) -> Error {
        super::no_provider(provider_id)
    }
}
