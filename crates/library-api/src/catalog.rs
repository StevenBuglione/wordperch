pub mod query;
pub mod search;
pub mod states;
pub mod sync;
pub mod text;

use wordperch_core::db::Db;

pub trait Catalog<D: Db> {
    fn title(db: &D::Conn, book: &str) -> Result<String, D::Error>;
    fn writers(db: &D::Conn, book: &str) -> Result<Vec<String>, D::Error>;
}
