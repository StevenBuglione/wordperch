use super::{Change, Connection, Note, Result, Revision};
use wordperch_store::Sqlite;

impl wordperch_study_api::notes::Notes<Sqlite> for crate::Study {
    #[inline]
    fn recent_saved(db: &Connection, reader: &str, edition: &str) -> Result<Vec<wordperch_study_api::notes::Saved>> {
        super::recent_saved(db, reader, edition)
    }

    #[inline]
    fn saved_counts(db: &Connection, reader: &str, edition: &str) -> Result<Vec<(String, i32)>> {
        super::saved_counts(db, reader, edition)
    }

    #[inline]
    fn list(db: &Connection, reader: &str, edition: &str) -> Result<Vec<Note>> {
        super::list(db, reader, edition)
    }

    #[inline]
    fn read(db: &Connection, reader: &str, edition: &str, id: &str) -> Result<Note> {
        super::read(db, reader, edition, id)
    }

    #[inline]
    fn save(db: &Connection, reader: &str, edition: &str, job: &str, now: i64) -> Result<Note> {
        super::save(db, reader, edition, job, now)
    }

    #[inline]
    fn history(db: &Connection, reader: &str, edition: &str, id: &str) -> Result<Vec<Revision>> {
        super::history(db, reader, edition, id)
    }

    #[inline]
    fn change(db: &Connection, reader: &str, edition: &str, id: &str, change: &Change, now: i64) -> Result<Note> {
        super::change(db, reader, edition, id, change, now)
    }

    #[inline]
    fn markdown(note: &Note) -> String {
        super::markdown(note)
    }
}
