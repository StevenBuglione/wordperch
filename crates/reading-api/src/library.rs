use wordperch_core::db::Db;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::{LibraryProgress, LivePlace};
use wordperch_library_api::events::Event;
use wordperch_library_api::inbox::Post;
use wordperch_library_api::notes::{self, Draft, Note};
use wordperch_library_api::shelves::{self, BooksChange, Listed, Shelf};

pub trait Library<D: Db> {
    fn book_title(db: &D::Conn, book: &str) -> Result<String, D::Error>;
    fn catalog_ready(db: &D::Conn, principal: &str, connection: &str) -> Result<bool, D::Error>;
    fn library_progress(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        live: Option<LivePlace<'_>>,
        within: Option<&View>,
    ) -> Result<Option<LibraryProgress>, D::Error>;
    fn emit_event(db: &D::Conn, event: Event<'_>, now: i64) -> Result<(), D::Failure>;
    fn post_to_inbox(db: &D::Conn, item: &Post<'_>, now: i64) -> Result<(), D::Failure>;
    fn note_chapter(db: &D::Conn, edition: &str, href: &str) -> Result<Option<i32>, D::Error>;
    fn remember_note_place(db: &D::Conn, note: &str) -> Result<(), D::Failure>;
    fn note_drafts(db: &D::Conn, principal: &str) -> Result<Vec<Draft>, D::Error>;
    fn insert_note_quietly(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        input: &notes::Input,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn validate_note(input: &notes::Input) -> Result<(), D::Failure>;
    fn shelf_books(db: &D::Conn, id: &str) -> Result<Vec<String>, D::Error>;
    fn change_shelf_books(
        db: &D::Conn,
        principal: &str,
        id: &str,
        change: &BooksChange,
        now: i64,
    ) -> Result<Shelf, D::Failure>;
    fn create_shelf(db: &D::Conn, principal: &str, input: &shelves::Input, now: i64) -> Result<Shelf, D::Failure>;
    fn shelf_input_valid(input: &shelves::Input) -> bool;
    fn shelves(db: &D::Conn, principal: &str, connection: &str, book: Option<&str>) -> Result<Listed, D::Error>;
    fn forget_book_results(db: &D::Conn, principal: &str, book: &str) -> Result<(), D::Failure>;
}
