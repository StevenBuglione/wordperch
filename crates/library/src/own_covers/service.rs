use rusqlite::Connection;
use wordperch_library_api::own_covers::{Beneath, OwnCover, OwnCovers, Picture, Seen, Target};
use wordperch_store::Sqlite;

impl OwnCovers<Sqlite> for crate::Library {
    #[inline]
    fn shown(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Option<OwnCover>> {
        super::shown(db, seen)
    }
    #[inline]
    fn picture(db: &Connection, copy: &str) -> rusqlite::Result<Option<Vec<u8>>> {
        super::picture(db, copy)
    }
    #[inline]
    fn beneath(db: &Connection, copy: &str) -> rusqlite::Result<Option<Beneath>> {
        super::beneath(db, copy)
    }
    #[inline]
    fn target(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Target> {
        super::target(db, seen)
    }
    #[inline]
    fn choose(db: &Connection, copy: &str, picture: Picture<'_>, by: &str, now: i64) -> rusqlite::Result<()> {
        super::choose(db, copy, picture, by, now)
    }
    #[inline]
    fn take_back(db: &Connection, copy: &str) -> rusqlite::Result<()> {
        super::take_back(db, copy)
    }
    #[inline]
    fn removed(db: &Connection, entry: &str) -> rusqlite::Result<()> {
        super::removed(db, entry)
    }
    #[inline]
    fn forget(db: &Connection, principal: &str) -> rusqlite::Result<()> {
        super::forget(db, principal)
    }
}
