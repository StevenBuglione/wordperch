use rusqlite::Connection;
use wordperch_intelligence_api::projects::{Moved, Project, ProjectsCalls, Shape};
use wordperch_intelligence_api::spaces::Shut;
use wordperch_store::{Result, Sqlite};

use crate::projects;

impl ProjectsCalls<Sqlite, crate::Intelligence> for crate::Intelligence {
    #[inline]
    fn list(db: &Connection, reader: &str) -> Result<Vec<Project>> {
        projects::list(db, reader)
    }
    #[inline]
    fn one(db: &Connection, reader: &str, id: &str) -> Result<Project> {
        projects::one(db, reader, id)
    }
    #[inline]
    fn create(db: &Connection, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<()> {
        projects::create(db, reader, id, shape, now)
    }
    #[inline]
    fn change(db: &Connection, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<()> {
        projects::change(db, reader, id, shape, now)
    }
    #[inline]
    fn chats(db: &Connection, reader: &str, id: &str) -> Result<Vec<String>> {
        projects::chats(db, reader, id)
    }
    #[inline]
    fn delete(db: &Connection, reader: &str, id: &str, now: i64) -> Result<()> {
        projects::delete(db, reader, id, now)
    }
    #[inline]
    fn shut(db: &Connection, reader: &str, id: &str, closed: &[String], now: i64) -> Result<Vec<Shut>> {
        projects::shut(db, reader, id, closed, now)
    }
    #[inline]
    fn moved(db: &Connection, reader: &str, book: &str) -> Result<Vec<Moved>> {
        projects::moved(db, reader, book)
    }
}
