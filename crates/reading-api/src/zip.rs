use wordperch_core::db::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge;

pub trait Zip<D: Db> {
    fn write(entries: &[(String, Vec<u8>)], seconds: i64) -> Result<Vec<u8>, TooLarge>;
}
