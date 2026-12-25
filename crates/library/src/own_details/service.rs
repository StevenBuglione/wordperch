use rusqlite::Connection;
use wordperch_library_api::own_covers::Seen;
use wordperch_library_api::own_details::{Details, Edit, OwnDetails, Place};
use wordperch_store::{Result, Sqlite};

impl OwnDetails<Sqlite> for crate::Library {
    #[inline]
    fn copies(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Vec<Place>> {
        super::copies(db, seen)
    }
    #[inline]
    fn details(db: &Connection, copy: &str) -> Result<Details> {
        super::details(db, copy)
    }
    #[inline]
    fn edit(db: &Connection, edit: Edit<'_>) -> Result<()> {
        super::edit(db, edit)
    }
    #[inline]
    fn take_back(db: &Connection, copy: &str, field: &str) -> Result<()> {
        super::take_back(db, copy, field)
    }
    #[inline]
    fn forget(db: &Connection, principal: &str) -> rusqlite::Result<()> {
        super::forget(db, principal)
    }
}
