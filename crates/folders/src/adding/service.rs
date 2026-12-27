use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;
use serde_json::Value;
use wordperch_folders_api::Metadata;
use wordperch_folders_api::adding::{
    Added, Adding, Announcement, At, Audience, Check, Clear, Details, Edit, Forgotten, Library, Listed, LookedUp, Part,
    Places, Reason, Shared, Sought, There,
};
use wordperch_library_provider_api::LibrarySection;
use wordperch_store::{Result, Sqlite, Store};

use super::{check, details, files, items, library, tidy};
use crate::Folders;

impl Adding<Sqlite> for Folders {
    #[inline]
    fn announce(
        db: &Connection,
        at: At<'_>,
        file: Announcement<'_>,
        there: Option<&There>,
        free: u64,
    ) -> Result<Added> {
        items::announce(db, at, file, there, free)
    }
    #[inline]
    fn items(db: &Connection, at: At<'_>) -> Result<Vec<Added>> {
        items::items(db, at)
    }
    #[inline]
    fn item(db: &Connection, at: At<'_>, id: &str) -> Result<Added> {
        items::item(db, at, id)
    }
    #[inline]
    fn receive(store: &Store, at: At<'_>, id: &str, part: Part<'_>, free: u64) -> Result<Added> {
        items::receive(store, at, id, part, free)
    }
    #[inline]
    fn waiting(db: &Connection) -> Result<Vec<(String, String)>> {
        items::waiting(db)
    }
    #[inline]
    fn check(store: &Store, at: At<'_>, id: &str, how: &Check<'_, Sqlite>) -> Result<Added> {
        check::run(store, at, id, how)
    }
    #[inline]
    fn give_up(db: &Connection, at: At<'_>, id: &str, reason: Reason) -> Result<()> {
        items::fail(db, at, id, reason)
    }
    #[inline]
    fn there(db: &Connection, sections: &[String], digest: &str) -> Result<Option<String>> {
        library::there(db, sections, digest)
    }
    #[inline]
    fn show_to(db: &Connection, at: At<'_>, id: &str, audience: Audience, how: &Library<'_, Sqlite>) -> Result<()> {
        library::show_to(db, at, id, audience, how)
    }
    #[inline]
    fn remove(db: &Connection, at: At<'_>, id: &str) -> Result<()> {
        tidy::remove(db, at, id)
    }
    #[inline]
    fn library(db: &Connection, owner: Option<&str>) -> Result<Option<String>> {
        library::library(db, owner)
    }
    #[inline]
    fn open_library(db: &Connection, connection: &str, owner: Option<&str>) -> Result<()> {
        library::open_library(db, connection, owner)
    }
    #[inline]
    fn own_sections(db: &Connection, reader: &str) -> Result<Vec<LibrarySection>> {
        library::own_sections(db, reader)
    }
    #[inline]
    fn forget(db: &Connection, reader: &str, now: i64) -> Result<Option<Forgotten>> {
        tidy::forget(db, reader, now)
    }
    #[inline]
    fn kept(db: &Connection) -> Result<HashSet<String>> {
        tidy::kept(db)
    }
    #[inline]
    fn tidy(store: &Store, places: &Places, now: i64, clear: &Clear<'_, Sqlite>) -> Result<usize> {
        tidy::run(store, places, now, clear)
    }
    #[inline]
    fn details(db: &Connection, entry: &str) -> Result<Details> {
        details::details(db, entry)
    }
    #[inline]
    fn metadata(db: &Connection, entry: &str) -> Result<Option<Metadata>> {
        details::metadata(db, entry)
    }
    #[inline]
    fn edit(db: &Connection, edit: Edit<'_>) -> Result<()> {
        details::edit(db, edit)
    }
    #[inline]
    fn unfitted(db: &Connection, entry: &str) -> Result<Option<Metadata>> {
        details::unfitted(db, entry)
    }
    #[inline]
    fn fitted(db: &Connection, entry: &str, fields: &[(&str, Value)], now: i64) -> Result<bool> {
        details::fitted(db, entry, fields, now)
    }
    #[inline]
    fn sought(db: &Connection, entry: &str) -> Result<Option<Sought>> {
        details::sought(db, entry)
    }
    #[inline]
    fn looked_up(db: &Connection, entry: &str, found: &[LookedUp], now: i64) -> Result<bool> {
        details::looked_up(db, entry, found, now)
    }
    #[inline]
    fn listed(db: &Connection) -> Result<Vec<Listed>> {
        library::listed_since(db, i64::MIN)
    }
    #[inline]
    fn listed_since(db: &Connection, since: i64) -> Result<Vec<Listed>> {
        library::listed_since(db, since)
    }
    #[inline]
    fn shared(db: &Connection, entry: &str) -> Result<Option<Shared>> {
        library::shared(db, entry)
    }
    #[inline]
    fn take_down(db: &Connection, entry: &str, now: i64) -> Result<()> {
        tidy::take_down(db, entry, now)
    }
    #[inline]
    fn take_back(db: &Connection, entry: &str, field: &str, now: i64) -> Result<()> {
        details::take_back(db, entry, field, now)
    }
    #[inline]
    fn free(folder: &Path) -> Result<u64> {
        files::free(folder)
    }
    #[inline]
    fn writer(name: &str) -> String {
        crate::provider::stable(name)
    }
}
