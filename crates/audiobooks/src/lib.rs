use workspace_hack as _;

mod archive;
mod chapters;
mod counted;
mod entries;
mod grouping;
mod music;
mod places;
mod scan;
mod settle;
mod shelf;

use std::path::PathBuf;

use rusqlite::{Connection, Transaction};
use wordperch_audiobooks_api::{
    Asked, Audiobook, Chapters, Corrected, Edit, Listed, NewMusic, NewPlace, Page, Report, Saved, Stored, StoredPart,
    Told,
};
use wordperch_folders_api::audio::Audio;
use wordperch_folders_api::{Job, Shelved};
use wordperch_reading_api::music::Chosen;
use wordperch_reading_api::recorded::{Recording, Restored};
use wordperch_store::{Result, Sqlite, Store};

#[derive(Debug, Clone, Copy, Default)]
pub struct Audiobooks;

impl wordperch_audiobooks_api::Audiobooks<Sqlite> for Audiobooks {
    #[inline]
    fn scan<F: Audio<Sqlite>>(
        store: &Store,
        job: Job<'_>,
        read: impl Fn(Vec<PathBuf>) -> Told,
        budget: usize,
        now: i64,
    ) -> Result<Report> {
        scan::run::<F>(store, job, &read, budget, now)
    }

    #[inline]
    fn list(db: &Connection, asked: Asked<'_>, page: Page) -> Result<(Vec<Listed>, u32)> {
        shelf::list(db, asked, page)
    }

    #[inline]
    fn shelved(db: &Connection, libraries: &[String]) -> Result<Vec<Shelved>> {
        entries::shelved(db, libraries)
    }

    #[inline]
    fn start_over(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<()> {
        places::start_over(db, reader, audiobooks)
    }

    #[inline]
    fn began(db: &Connection, asked: Asked<'_>, id: &str) -> Result<i32> {
        places::began_in(db, asked, id)
    }

    #[inline]
    fn begun_at(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<Option<i64>> {
        places::begun_at(db, reader, audiobooks)
    }

    #[inline]
    fn forget(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<()> {
        places::forget(db, reader, audiobooks)
    }

    #[inline]
    fn forget_library(db: &Connection, library: &str) -> rusqlite::Result<()> {
        places::forget_library(db, library)
    }

    #[inline]
    fn exported(db: &Connection, reader: &str) -> Result<Vec<Recording>> {
        archive::exported(db, reader)
    }

    #[inline]
    fn restore(tx: &Transaction<'_>, asked: Asked<'_>, kept: &[Recording], now: i64) -> Result<Restored> {
        archive::restore(tx, asked, kept, now)
    }

    #[inline]
    fn is_one(db: &Connection, id: &str) -> rusqlite::Result<bool> {
        entries::is_one(db, id)
    }

    #[inline]
    fn audiobook(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Audiobook>> {
        shelf::audiobook(db, asked, id)
    }

    #[inline]
    fn chapters(db: &Connection, id: &str) -> Result<Option<Chapters>> {
        chapters::shown(db, id)
    }

    #[inline]
    fn correct(tx: &Transaction<'_>, id: &str, edit: Edit<'_>, now: i64) -> Result<Corrected> {
        chapters::correct(tx, id, edit, now)
    }

    #[inline]
    fn part(db: &Connection, asked: Asked<'_>, id: &str, part: u32) -> Result<Option<StoredPart>> {
        shelf::part(db, asked, id, part)
    }

    #[inline]
    fn cover(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Stored>> {
        shelf::cover(db, asked, id)
    }

    #[inline]
    fn music(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Chosen>> {
        music::chosen(db, asked, id)
    }

    #[inline]
    fn choose_music(
        tx: &Transaction<'_>,
        asked: Asked<'_>,
        id: &str,
        new: NewMusic<'_>,
        now: i64,
    ) -> Result<Option<Chosen>> {
        music::choose(tx, asked, id, new, now)
    }

    #[inline]
    fn save(tx: &Transaction<'_>, asked: Asked<'_>, id: &str, place: NewPlace<'_>, now: i64) -> Result<Saved> {
        places::save(tx, asked, id, place, now)
    }
}
