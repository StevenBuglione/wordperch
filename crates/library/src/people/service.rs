use std::collections::HashMap;

use rusqlite::{Connection, Result};
use wordperch_library_api::people::{Choice, Details, Field, Kept, People, Person, Picture, Size};
use wordperch_library_provider_api::PersonDetail;
use wordperch_store::Sqlite;

impl People<Sqlite> for crate::Library {
    #[inline]
    fn details(db: &Connection, person: Person<'_>) -> Result<Details> {
        super::details(db, person)
    }

    #[inline]
    fn library_said(db: &Connection, connection: &str, people: &[PersonDetail], now: i64) -> Result<()> {
        super::library_said(db, connection, people, now)
    }

    #[inline]
    fn library_silent(db: &Connection, connection: &str) -> Result<()> {
        super::library_silent(db, connection)
    }

    #[inline]
    fn library_portraits(db: &Connection, connection: &str) -> Result<HashMap<String, Kept>> {
        super::library_portraits(db, connection)
    }

    #[inline]
    fn keep_library_portrait(db: &Connection, person: Person<'_>, picture: Option<&Picture>, now: i64) -> Result<()> {
        super::keep_library_portrait(db, person, picture, now)
    }

    #[inline]
    fn library_portrait_checked(db: &Connection, person: Person<'_>, now: i64) -> Result<()> {
        super::library_portrait_checked(db, person, now)
    }

    #[inline]
    fn writes_something(db: &Connection, person: Person<'_>) -> Result<bool> {
        super::writes_something(db, person)
    }

    #[inline]
    fn portrait_files(db: &Connection) -> Result<Vec<String>> {
        super::portrait_files(db)
    }

    #[inline]
    fn uploaded(db: &Connection, version: &str, size: Size) -> Result<Option<Vec<u8>>> {
        super::uploaded(db, version, size)
    }

    #[inline]
    fn choice(db: &Connection, person: Person<'_>, field: Field) -> Result<Choice> {
        super::choice(db, person, field)
    }

    #[inline]
    fn biography_text(text: &str) -> Option<String> {
        super::plain(text)
    }

    #[inline]
    fn choose_biography(
        db: &Connection,
        person: Person<'_>,
        text: &str,
        language: Option<&str>,
        now: i64,
    ) -> Result<()> {
        super::choose_biography(db, person, text, language, now)
    }

    #[inline]
    fn choose_portrait(db: &Connection, person: Person<'_>, picture: &Picture, now: i64) -> Result<()> {
        super::choose_portrait(db, person, picture, now)
    }

    #[inline]
    fn show_nothing(db: &Connection, person: Person<'_>, field: Field, now: i64) -> Result<()> {
        super::show_nothing(db, person, field, now)
    }

    #[inline]
    fn show_found(db: &Connection, person: Person<'_>, field: Field) -> Result<()> {
        super::show_found(db, person, field)
    }
}
