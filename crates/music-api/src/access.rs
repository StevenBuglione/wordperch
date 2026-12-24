use wordperch_core::db::Db;

pub const HELD_FOR: i64 = 12 * 3600;

pub trait Access<D: Db> {
    fn allowed(db: &D::Conn, reader: &str, source: &str) -> Result<bool, D::Failure>;
    fn listeners(db: &D::Conn, source: &str) -> Result<Vec<String>, D::Failure>;
    fn allow(tx: &D::Tx<'_>, source: &str, readers: &[String], now: i64) -> Result<(), D::Failure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub lost: bool,
}

pub trait Places<D: Db> {
    fn chosen(db: &D::Conn, reader: &str, source: &str) -> Result<Option<Place>, D::Failure>;
    fn taken(db: &D::Conn, reader: &str, source: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn choose(tx: &D::Tx<'_>, reader: &str, source: &str, place: &Place, now: i64) -> Result<bool, D::Failure>;
    fn used(tx: &D::Tx<'_>, reader: &str, source: &str, now: i64) -> Result<(), D::Failure>;
    fn lost(tx: &D::Tx<'_>, reader: &str, source: &str, now: i64) -> Result<(), D::Failure>;
    fn leave(tx: &D::Tx<'_>, reader: &str, source: &str) -> Result<(), D::Failure>;
}
