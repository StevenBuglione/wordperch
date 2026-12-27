use wordperch_core::db::Db;

pub const CHAPTER_COMPLETED: &str = "chapter.completed";

pub const BOOK_ADDED: &str = "book.added";

pub const BOOK_FINISHED: &str = "book.finished";

#[derive(Debug, Clone, Copy)]
pub struct Event<'a> {
    pub principal: &'a str,
    pub kind: &'a str,
    pub subject: &'a str,
    pub book: &'a str,
    pub data: &'a str,
}

pub trait Events<D: Db> {
    fn emit(db: &D::Conn, event: Event<'_>, now: i64) -> Result<(), D::Failure>;
    fn private_book(db: &D::Conn, principal: &str, book: &str) -> Result<bool, D::Error>;
    fn ids_of_book(db: &D::Conn, book: &str) -> Result<Vec<String>, D::Error>;
    fn private_books(db: &D::Conn, principal: &str) -> Result<Vec<String>, D::Error>;
}
