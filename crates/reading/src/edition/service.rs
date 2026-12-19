use super::{Connection, Manifest, Metadata, Result, Section, TextBlock};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::edition::Edition<Sqlite>
    for crate::Reading<L>
{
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
