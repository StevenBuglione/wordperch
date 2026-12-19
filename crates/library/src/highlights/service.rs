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
    fn page(db: &Connection, principal: &str, filter: &Filter, after: Option<&str>) -> Result<Page> {
        super::page(db, principal, filter, after)
    }

    #[inline]
    fn file(db: &Connection, principal: &str, request: &ExportRequest, now: i64) -> Result<(Vec<u8>, String)> {
        super::file(db, principal, request, now)
    }
}
