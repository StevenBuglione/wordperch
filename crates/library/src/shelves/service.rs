use super::{BooksChange, Connection, Input, Listed, Order, Result, Rules, Shelf};
use wordperch_store::Sqlite;

impl wordperch_library_api::shelves::Shelves<Sqlite> for crate::Library {
    #[inline]
    fn rules_valid(this: &Rules) -> bool {
        super::rules_valid(this)
    }

    #[inline]
    fn input_valid(this: &Input) -> bool {
        super::input_valid(this)
    }

    #[inline]
    fn list(db: &Connection, principal: &str, connection: &str, book: Option<&str>) -> rusqlite::Result<Listed> {
        super::list(db, principal, connection, book)
    }

    #[inline]
    fn get(db: &Connection, principal: &str, connection: &str, id: &str) -> Result<Shelf> {
        super::get(db, principal, connection, id)
    }

    #[inline]
    fn create(db: &Connection, principal: &str, input: &Input, now: i64) -> Result<Shelf> {
        super::create(db, principal, input, now)
    }

    #[inline]
    fn update(db: &Connection, principal: &str, id: &str, input: &Input, now: i64) -> Result<Shelf> {
        super::update(db, principal, id, input, now)
    }

    #[inline]
    fn remove(db: &Connection, principal: &str, id: &str) -> Result<()> {
        super::remove(db, principal, id)
    }

    #[inline]
    fn order(db: &Connection, principal: &str, order: &Order) -> Result<()> {
        super::order(db, principal, order)
    }

    #[inline]
    fn change_books(db: &Connection, principal: &str, id: &str, change: &BooksChange, now: i64) -> Result<Shelf> {
        super::change_books(db, principal, id, change, now)
    }

    #[inline]
    fn order_books(db: &Connection, principal: &str, id: &str, order: &Order, now: i64) -> Result<()> {
        super::order_books(db, principal, id, order, now)
    }

    #[inline]
    fn books(db: &Connection, id: &str) -> rusqlite::Result<Vec<String>> {
        super::books(db, id)
    }
}
