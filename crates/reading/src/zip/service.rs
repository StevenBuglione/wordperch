use super::TooLarge;
use wordperch_store::Sqlite;

impl wordperch_reading_api::zip::Zip<Sqlite> for crate::Reading {
    #[inline]
    fn write(entries: &[(String, Vec<u8>)], seconds: i64) -> Result<Vec<u8>, TooLarge> {
        super::write(entries, seconds)
    }
}
