use wordperch_library_api::highlights::{Newest, Older};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::notebook::Within;

use super::{Connection, ExportRequest, Filter, Page, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::highlights::Highlights<Sqlite> for crate::Library {
    #[inline]
    fn filter_checked(this: &Filter) -> Result<Filter> {
        super::filter_checked(this)
    }

    #[inline]
    fn export_request_checked(this: &ExportRequest) -> Result<ExportRequest> {
        super::export_request_checked(this)
    }

    #[inline]
    fn page(
        db: &Connection,
        principal: &str,
        filter: &Filter,
        after: Option<&str>,
        within: Within<'_>,
    ) -> Result<Page> {
        super::page(db, principal, filter, after, within)
    }

    #[inline]
    fn newest(db: &Connection, principal: &str, most: usize) -> rusqlite::Result<Vec<Newest>> {
        super::newest(db, principal, most)
    }

    #[inline]
    fn older(db: &Connection, principal: &str, now: i64, day: Date) -> rusqlite::Result<Vec<Older>> {
        super::older(db, principal, now, day)
    }

    #[inline]
    fn brought_back(db: &Connection, principal: &str, day: Date) -> rusqlite::Result<Option<Option<Older>>> {
        super::brought_back(db, principal, day)
    }

    #[inline]
    fn bring_back(db: &Connection, principal: &str, day: Date, note: Option<&str>) -> rusqlite::Result<()> {
        super::bring_back(db, principal, day, note)
    }

    #[inline]
    fn file(
        db: &Connection,
        principal: &str,
        request: &ExportRequest,
        now: i64,
        within: Within<'_>,
    ) -> Result<(Vec<u8>, String)> {
        super::file(db, principal, request, now, within)
    }
}
