use super::query::Author;
use super::query::View;
use wordperch_core::db::Db;

pub trait Search<D: Db> {
    fn view_authors_matching(this: &View, db: &D::Conn, text: &str) -> Result<Vec<Author>, D::Error>;
    fn view_names(this: &View, db: &D::Conn) -> Result<Vec<String>, D::Error>;
    fn nearest_spelling(query: &str, names: &[String]) -> Option<String>;
}
