use rusqlite::{Connection, Result};
use wordperch_sources_api::records::{KnownWork, PersonRecord};
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_sources_api::{
    Ask, Fetched, Finding, Installed, Portrait, Progress, SamePerson, SourceFacts, Subject, Who, Writer,
};
use wordperch_store::Sqlite;

use crate::{Sources, agreement, asking, languages, order, portraits};

impl wordperch_sources_api::Sources<Sqlite> for Sources {
    #[inline]
    fn installed(db: &Connection, installed: &[Installed]) -> Result<bool> {
        order::installed(db, installed)
    }

    #[inline]
    fn agree(db: &Connection, source: &str, asks: &[String]) -> Result<()> {
        agreement::agree(db, source, asks)
    }

    #[inline]
    fn agree_at_first(db: &Connection, source: &str, asks: &[String]) -> Result<()> {
        agreement::agree_at_first(db, source, asks)
    }

    #[inline]
    fn withdraw(db: &Connection, source: &str) -> Result<()> {
        agreement::withdraw(db, source)
    }

    #[inline]
    fn allowed(db: &Connection, sources: &[&Introduction]) -> Result<Vec<String>> {
        agreement::allowed(db, sources)
    }

    #[inline]
    fn ordered(db: &Connection, subject: Subject, ids: &[String]) -> Result<Vec<String>> {
        order::ordered(db, subject, ids)
    }

    #[inline]
    fn set_order(db: &Connection, subject: Subject, ids: &[String]) -> Result<()> {
        order::set_order(db, subject, ids)
    }

    #[inline]
    fn read_in(db: &Connection, read_in: &[&str], now: i64) -> Result<()> {
        languages::read_in(db, read_in, now)
    }

    #[inline]
    fn due<'a>(db: &Connection, writers: &'a [Writer], sources: &[&Introduction], now: i64) -> Result<Vec<&'a Writer>> {
        asking::due(db, writers, sources, now)
    }

    #[inline]
    fn next(
        db: &Connection,
        writer: &Writer,
        works: &[KnownWork],
        sources: &[&Introduction],
        now: i64,
    ) -> Result<Option<Ask>> {
        asking::next(db, writer, works, sources, now)
    }

    #[inline]
    fn answered(
        db: &Connection,
        writer: &Writer,
        works: &[KnownWork],
        ask: &Ask,
        answer: Answer<Vec<PersonRecord>>,
        now: i64,
    ) -> Result<()> {
        asking::answered(db, writer, works, ask, answer, now)
    }

    #[inline]
    fn spent(db: &Connection, source: &str, requests: u32, now: i64) -> Result<()> {
        order::spent(db, source, requests, now)
    }

    #[inline]
    fn findings(db: &Connection, who: Who<'_>) -> Result<Vec<Finding>> {
        asking::findings(db, who)
    }

    #[inline]
    fn same_people(db: &Connection) -> Result<Vec<SamePerson>> {
        asking::same_people(db)
    }

    #[inline]
    fn known(db: &Connection) -> Result<Vec<(String, String)>> {
        asking::known(db)
    }

    #[inline]
    fn portrait(db: &Connection, who: Who<'_>, sources: &[&Introduction], now: i64) -> Result<Option<Portrait>> {
        portraits::portrait(db, who, sources, now)
    }

    #[inline]
    fn portrait_fetched(db: &Connection, who: Who<'_>, source: &str, fetched: Fetched, now: i64) -> Result<()> {
        portraits::fetched(db, who, source, fetched, now)
    }

    #[inline]
    fn portrait_lost(db: &Connection, who: Who<'_>, source: &str) -> Result<()> {
        portraits::lost(db, who, source)
    }

    #[inline]
    fn facts(db: &Connection, who: Who<'_>) -> Result<Vec<SourceFacts>> {
        asking::facts(db, who)
    }

    #[inline]
    fn progress(db: &Connection, writers: &[Writer], sources: &[&Introduction], now: i64) -> Result<Progress> {
        asking::progress(db, writers, sources, now)
    }
}
