use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begins {
    pub href: String,
    pub offset: i32,
    pub number: Option<i32>,
}

pub trait Printed<D: Db> {
    fn looked(db: &D::Conn, edition: &str, rule: i64) -> Result<Option<bool>, D::Failure>;
    fn keep(db: &D::Conn, edition: &str, rule: i64, chapters: Option<&[Begins]>) -> Result<(), D::Failure>;
    fn noted_without(db: &D::Conn, rule: i64) -> Result<Option<String>, D::Failure>;
    fn chapters(db: &D::Conn, edition: &str) -> Result<Vec<Begins>, D::Failure>;
    fn chapter_at(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<Option<i32>, D::Failure>;
}
