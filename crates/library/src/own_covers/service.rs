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
    fn choose(
        db: &Connection,
        target: &Target,
        picture: Option<Picture<'_>>,
        by: &str,
        now: i64,
    ) -> rusqlite::Result<()> {
        super::choose(db, target, picture, by, now)
    }
    #[inline]
    fn take_back(db: &Connection, target: &Target) -> rusqlite::Result<()> {
        super::take_back(db, target)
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
