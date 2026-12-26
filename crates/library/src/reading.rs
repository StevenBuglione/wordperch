use rusqlite::Connection;
use wordperch_library_api::catalog::Catalog;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::{LibraryProgress, LivePlace, States};
use wordperch_library_api::catalog::sync::Sync;
use wordperch_library_api::events::{Event, Events};
use wordperch_library_api::inbox::{Inbox, Post};
use wordperch_library_api::notes::{self, Draft, Note, Notes};
use wordperch_library_api::shelves::{self, BooksChange, Listed, Shelf, Shelves};
use wordperch_library_api::suggestions::Suggestions;
use wordperch_store::{Result, Sqlite};

impl wordperch_reading_api::library::Library<Sqlite> for crate::Library {
    #[inline]
    fn book_title(db: &Connection, book: &str) -> rusqlite::Result<String> {
        <Self as Catalog<Sqlite>>::title(db, book)
    }

    #[inline]
    fn catalog_ready(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<bool> {
        <Self as Sync<Sqlite>>::ready(db, principal, connection)
    }

    #[inline]
    fn library_progress(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: &str,
        live: Option<LivePlace<'_>>,
        within: Option<&View>,
    ) -> rusqlite::Result<Option<LibraryProgress>> {
        <Self as States<Sqlite>>::library_progress(db, principal, book, Some(edition), live, within)
    }

    #[inline]
    fn emit_event(db: &Connection, event: Event<'_>, now: i64) -> Result<()> {
        <Self as Events<Sqlite>>::emit(db, event, now)
    }

    #[inline]
    fn post_to_inbox(db: &Connection, item: &Post<'_>, now: i64) -> Result<()> {
        <Self as Inbox<Sqlite>>::post(db, item, now)
    }

    #[inline]
    fn note_chapter(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<i32>> {
        <Self as Notes<Sqlite>>::chapter(db, edition, href)
    }

    #[inline]
    fn remember_note_place(db: &Connection, note: &str) -> Result<()> {
        crate::notes::remember(db, note)
    }

    #[inline]
    fn note_drafts(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Draft>> {
        <Self as Notes<Sqlite>>::drafts(db, principal)
    }

    #[inline]
    fn insert_note_quietly(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: &str,
        input: &notes::Input,
        now: i64,
    ) -> Result<Note> {
        <Self as Notes<Sqlite>>::insert_quietly(db, principal, book, edition, input, now)
    }

    #[inline]
    fn validate_note(input: &notes::Input) -> Result<()> {
        <Self as Notes<Sqlite>>::validate(input)
    }

    #[inline]
    fn shelf_books(db: &Connection, id: &str) -> rusqlite::Result<Vec<String>> {
        <Self as Shelves<Sqlite>>::books(db, id)
    }

    #[inline]
    fn change_shelf_books(db: &Connection, principal: &str, id: &str, change: &BooksChange, now: i64) -> Result<Shelf> {
        <Self as Shelves<Sqlite>>::change_books(db, principal, id, change, now)
    }

    #[inline]
    fn create_shelf(db: &Connection, principal: &str, input: &shelves::Input, now: i64) -> Result<Shelf> {
        <Self as Shelves<Sqlite>>::create(db, principal, input, now)
    }

    #[inline]
    fn shelf_input_valid(input: &shelves::Input) -> bool {
        <Self as Shelves<Sqlite>>::input_valid(input)
    }

    #[inline]
    fn shelves(db: &Connection, principal: &str, connection: &str, book: Option<&str>) -> rusqlite::Result<Listed> {
        <Self as Shelves<Sqlite>>::list(db, principal, connection, book)
    }

    #[inline]
    fn forget_book_results(db: &Connection, principal: &str, book: &str) -> Result<()> {
        <Self as Suggestions<Sqlite>>::forget_book_results(db, principal, book)
    }
}
