use super::{Connection, Manifest, Metadata, Result, Section, TextBlock};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::edition::Edition<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn source(db: &Connection, edition: &str) -> Result<Option<(String, String)>> {
        super::source(db, edition)
    }

    #[inline]
    fn series(db: &Connection, edition: &str) -> Result<Option<String>> {
        super::series(db, edition)
    }

    #[inline]
    fn series_with(db: &Connection, digest: &str) -> Result<Vec<String>> {
        super::series_with(db, digest)
    }

    #[inline]
    fn series_digests(db: &Connection, series: &str) -> Result<Vec<String>> {
        super::series_digests(db, series)
    }

    #[inline]
    fn fields(db: &Connection, edition: &str) -> Result<Option<String>> {
        super::fields(db, edition)
    }

    #[inline]
    fn resource_lengths(db: &Connection, edition: &str) -> Result<Vec<(String, i32)>> {
        super::resource_lengths(db, edition)
    }

    #[inline]
    fn resource_beginnings(db: &Connection, edition: &str) -> Result<Vec<(String, String)>> {
        super::resource_beginnings(db, edition)
    }

    #[inline]
    fn resource(db: &Connection, edition: &str, href: &str) -> Result<Option<(String, String)>> {
        super::resource(db, edition, href)
    }

    #[inline]
    fn manifest(db: &Connection, edition: &str) -> Result<Manifest> {
        super::manifest(db, edition)
    }

    #[inline]
    fn block(db: &Connection, edition: &str, id: &str) -> Result<TextBlock> {
        super::block(db, edition, id)
    }

    #[inline]
    fn publication(db: &Connection, edition: &str) -> Result<Metadata> {
        super::publication(db, edition)
    }

    #[inline]
    fn section(db: &Connection, edition: &str, href: &str) -> Result<Section> {
        super::section(db, edition, href)
    }
}
