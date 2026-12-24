use wordperch_core::db::Db;

pub trait Forget<D: Db> {
    fn forget_book(db: &D::Conn, principal: &str, book: &str) -> Result<(), D::Failure>;
    fn forget_text(db: &D::Conn, book: &str) -> Result<(), D::Failure>;
    fn let_text_go(db: &D::Conn, digest: &str) -> Result<(), D::Failure>;
    fn delete_profile(db: &D::Conn, principal: &str) -> Result<(), D::Failure>;
}
