mod archive;
mod diary;
mod events;
mod examples;
mod keeping;
mod lists;
mod naming;
mod running;
mod schedule;
mod shelving;
mod stored;
mod wording;

use std::marker::PhantomData;

use rusqlite::Connection;
use wordperch_creations_api::run::{Kept, Language};
use wordperch_creations_api::{Creation, Creations};
use wordperch_helpers_api::{
    Allowed, Archived, Chosen, Clock, Diary, Door, Due, Edit, Fate, First, Happened, Helper, New, Reader, Run, Settle,
    Settled, Undone, Usage, Version,
};
use wordperch_store::{Result, Sqlite};
use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Helpers<C>(PhantomData<fn() -> C>);

impl<C: Creations> wordperch_helpers_api::Helpers<Sqlite> for Helpers<C> {
    #[inline]
    fn examples(language: Language) -> &'static [(&'static str, &'static str)] {
        match language {
            Language::English => &examples::ENGLISH,
            Language::Spanish => &examples::SPANISH,
        }
    }

    #[inline]
    fn named(example: &str, file: &str, chosen: &Chosen, language: Language) -> Option<String> {
        naming::named::<C>(example, file, chosen, language)
    }

    #[inline]
    fn first(creation: &Creation, chosen: &Chosen, zone: Option<&str>, now: i64) -> Option<First> {
        schedule::first(creation, chosen, &schedule::clock(zone), now)
    }

    #[inline]
    fn server_off(db: &Connection) -> Result<bool> {
        keeping::server_off(db)
    }

    #[inline]
    fn off(db: &Connection, principal: &str) -> Result<bool> {
        keeping::off(db, principal)
    }

    #[inline]
    fn turn_server(db: &Connection, off: bool) -> Result<()> {
        keeping::turn_server(db, off)
    }

    #[inline]
    fn reader(db: &Connection, principal: &str) -> Result<Reader> {
        keeping::reader(db, principal)
    }

    #[inline]
    fn turn_reader(db: &Connection, principal: &str, off: bool) -> Result<()> {
        keeping::turn_reader(db, principal, off)
    }

    #[inline]
    fn close_offer(db: &Connection, principal: &str, now: i64) -> Result<()> {
        keeping::close_offer(db, principal, now)
    }

    #[inline]
    fn set_clock(db: &Connection, principal: &str, clock: &Clock<'_>, now: i64) -> Result<bool> {
        keeping::set_clock::<C>(db, principal, clock, now)
    }

    #[inline]
    fn door(db: &Connection, principal: &str) -> Result<Door> {
        keeping::door(db, principal)
    }

    #[inline]
    fn list(db: &Connection, principal: &str) -> Result<Vec<Helper>> {
        keeping::list(db, principal)
    }

    #[inline]
    fn one(db: &Connection, principal: &str, id: &str) -> Result<Option<Helper>> {
        keeping::one(db, principal, id)
    }

    #[inline]
    fn keep(db: &Connection, new: &New<'_>) -> Result<Allowed<Helper>> {
        keeping::keep::<C>(db, new)
    }

    #[inline]
    fn edit(db: &Connection, principal: &str, id: &str, edit: Edit<'_>, now: i64) -> Result<Allowed<Helper>> {
        keeping::edit::<C>(db, principal, id, edit, now)
    }

    #[inline]
    fn remove(db: &Connection, principal: &str, id: &str) -> Result<bool> {
        keeping::remove(db, principal, id)
    }

    #[inline]
    fn kept(db: &Connection, id: &str) -> Result<Kept> {
        lists::kept(db, id)
    }

    #[inline]
    fn diary(kept: &Kept) -> Diary {
        diary::diary(kept)
    }

    #[inline]
    fn leave_page(db: &Connection, principal: &str, id: &str) -> Result<()> {
        diary::leave_page(db, principal, id)
    }

    #[inline]
    fn due(db: &Connection, now: i64, most: usize) -> Result<Vec<Due>> {
        running::due(db, now, most)
    }

    #[inline]
    fn happened(db: &Connection, now: i64, most: usize) -> Result<Vec<Happened>> {
        events::happened(db, now, most)
    }

    #[inline]
    fn heard(db: &Connection, happened: &Happened) -> Result<()> {
        events::heard(db, happened)
    }

    #[inline]
    fn fate(db: &Connection, due: &Due, now: i64) -> Result<Fate> {
        running::fate(db, due, now)
    }

    #[inline]
    fn later(db: &Connection, principal: &str, look_at: i64) -> Result<()> {
        running::later(db, principal, look_at)
    }

    #[inline]
    fn today(db: &Connection, principal: &str, now: i64) -> Result<i64> {
        running::today(db, principal, now)
    }

    #[inline]
    fn next(db: &Connection, id: &str) -> Result<Option<Due>> {
        running::next(db, id)
    }

    #[inline]
    fn settle(db: &Connection, settle: &Settle<'_>) -> Result<Allowed<Settled>> {
        running::settle::<C>(db, settle)
    }

    #[inline]
    fn runs(db: &Connection, principal: &str, id: &str) -> Result<Vec<Run>> {
        running::runs(db, principal, id)
    }

    #[inline]
    fn versions(db: &Connection, principal: &str, id: &str) -> Result<Vec<Version>> {
        keeping::versions(db, principal, id)
    }

    #[inline]
    fn undo(db: &Connection, principal: &str, id: &str, run: &str, now: i64) -> Result<Allowed<Undone>> {
        running::undo::<C>(db, principal, id, run, now)
    }

    #[inline]
    fn usage(db: &Connection, since: i64) -> Result<Usage> {
        running::usage(db, since)
    }

    #[inline]
    fn archive(db: &Connection, principal: &str) -> Result<Vec<Archived>> {
        archive::archive(db, principal)
    }

    #[inline]
    fn restore(db: &Connection, principal: &str, archived: &[Archived], now: i64) -> Result<usize> {
        archive::restore::<C>(db, principal, archived, now)
    }
}
