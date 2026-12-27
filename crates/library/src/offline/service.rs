use super::{Candidate, Connection, Path};
use wordperch_store::Sqlite;

impl wordperch_library_api::offline::Offline<Sqlite> for crate::Library {
    #[inline]
    fn confirm(db: &Connection, principal: &str, work: &str, title: &str, now: i64) -> rusqlite::Result<()> {
        super::confirm(db, principal, work, title, now)
    }

    #[inline]
    fn forget_reader(db: &Connection, principal: &str) -> rusqlite::Result<()> {
        super::forget_reader(db, principal)
    }

    #[inline]
    fn revoke(db: &Connection, principal: &str, work: &str) -> rusqlite::Result<()> {
        super::revoke(db, principal, work)
    }

    #[inline]
    fn title(db: &Connection, principal: &str, work: &str, now: i64) -> rusqlite::Result<Option<String>> {
        super::title(db, principal, work, now)
    }

    #[inline]
    fn books(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<Vec<(String, String)>> {
        super::books(db, principal, now)
    }

    #[inline]
    fn is_digest(sha: &str) -> bool {
        super::is_digest(sha)
    }

    #[inline]
    fn original(originals: &Path, sha: &str) -> std::path::PathBuf {
        super::original(originals, sha)
    }

    #[inline]
    fn copy(db: &Connection, work: &str, originals: &Path) -> rusqlite::Result<Option<(String, String, String)>> {
        super::copy(db, work, originals)
    }

    #[inline]
    fn copy_of_reader(
        db: &Connection,
        principal: &str,
        work: &str,
        originals: &Path,
    ) -> rusqlite::Result<Option<(String, String, String)>> {
        super::copy_of_reader(db, principal, work, originals)
    }

    #[inline]
    fn kept(db: &Connection, sha: &str, bytes: i64, now: i64) -> rusqlite::Result<()> {
        super::kept(db, sha, bytes, now)
    }

    #[inline]
    fn read(db: &Connection, sha: &str, now: i64) -> rusqlite::Result<()> {
        super::read(db, sha, now)
    }

    #[inline]
    fn opened_again(db: &Connection, sha: &str, now: i64) -> rusqlite::Result<()> {
        super::opened_again(db, sha, now)
    }

    #[inline]
    fn held(db: &Connection, sha: &str) -> rusqlite::Result<bool> {
        super::held(db, sha)
    }

    #[inline]
    fn reconcile(db: &Connection, originals: &Path, now: i64) -> rusqlite::Result<()> {
        super::reconcile(db, originals, now)
    }

    #[inline]
    fn used(db: &Connection) -> rusqlite::Result<i64> {
        super::used(db)
    }

    #[inline]
    fn candidates<S: std::hash::BuildHasher>(
        db: &Connection,
        protected: &std::collections::HashSet<String, S>,
    ) -> rusqlite::Result<Vec<Candidate>> {
        super::candidates::<S>(db, protected)
    }

    #[inline]
    fn evict(db: &Connection, candidate: &Candidate, now: i64) -> rusqlite::Result<bool> {
        super::evict(db, candidate, now)
    }
}
