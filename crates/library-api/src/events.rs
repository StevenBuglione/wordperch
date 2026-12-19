use wordperch_core::db::Db;

pub const CHAPTER_COMPLETED: &str = "chapter.completed";

pub const BOOK_FINISHED: &str = "book.finished";

pub trait Events<D: Db> {
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn emit(
        db: &D::Conn,
        principal: &str,
        kind: &str,
        subject: &str,
        book: &str,
        data: &str,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn private_book(db: &D::Conn, principal: &str, book: &str) -> Result<bool, D::Error>;
}
