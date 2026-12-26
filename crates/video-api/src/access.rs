use wordperch_core::db::Db;

pub trait Access<D: Db> {
    fn viewers(db: &D::Conn, source: &str) -> Result<Vec<String>, D::Failure>;
    fn allow(tx: &D::Tx<'_>, source: &str, readers: &[String], now: i64) -> Result<(), D::Failure>;
}
