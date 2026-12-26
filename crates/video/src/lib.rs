mod access;
mod index;
mod links;
mod listing;
mod trailers;
mod works;

use std::collections::BTreeMap;

use rusqlite::{Connection, Transaction};
use wordperch_store::{Result, Sqlite};
use wordperch_video_api::{
    Changes, Failure, Found, Link, Saved, Shown, Source, Subject, Trailer, Viewer, Wanted, WithTrailer,
};

use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Video;

impl wordperch_video_api::Access<Sqlite> for Video {
    #[inline]
    fn viewers(db: &Connection, source: &str) -> Result<Vec<String>> {
        access::viewers(db, source)
    }
    #[inline]
    fn allow(tx: &Transaction<'_>, source: &str, readers: &[String], now: i64) -> Result<()> {
        access::allow(tx, source, readers, now)
    }
}

impl wordperch_video_api::Index<Sqlite> for Video {
    #[inline]
    fn begin(tx: &Transaction<'_>, source: &str, viewers: &[String], now: i64) -> Result<()> {
        index::begin(tx, source, viewers, now)
    }
    #[inline]
    fn known(db: &Connection, source: &str) -> Result<BTreeMap<String, String>> {
        index::known(db, source)
    }
    #[inline]
    fn gather<'a>(
        source: &'a dyn Source,
        known: &'a BTreeMap<String, String>,
    ) -> impl Future<Output = std::result::Result<Changes, Failure>> + Send + 'a {
        listing::gather(source, known)
    }
    #[inline]
    fn change(tx: &Transaction<'_>, source: &str, changes: &Changes, now: i64) -> Result<()> {
        index::change(tx, source, changes, now)
    }
    #[inline]
    fn finish(tx: &Transaction<'_>, source: &str, now: i64) -> Result<()> {
        index::finish(tx, source, now)
    }
    #[inline]
    fn keep_only(tx: &Transaction<'_>, sources: &[String]) -> Result<bool> {
        index::keep_only(tx, sources)
    }
}

impl wordperch_video_api::Links<Sqlite> for Video {
    #[inline]
    fn of(db: &Connection, subjects: &[Subject]) -> Result<Vec<Link>> {
        links::of(db, subjects)
    }
    #[inline]
    fn search(db: &Connection, words: &str, most: u32) -> Result<Found> {
        links::search(db, words, most)
    }
    #[inline]
    fn add(tx: &Transaction<'_>, id: &str, subject: &Subject, wanted: &Wanted, by: &str, now: i64) -> Result<Saved> {
        links::add(tx, id, subject, wanted, by, now)
    }
    #[inline]
    fn relink(tx: &Transaction<'_>, id: &str, wanted: &Wanted, by: &str, now: i64) -> Result<Saved> {
        links::relink(tx, id, wanted, by, now)
    }
    #[inline]
    fn remove(tx: &Transaction<'_>, id: &str) -> Result<bool> {
        links::remove(tx, id)
    }
}

impl wordperch_video_api::Trailers<Sqlite> for Video {
    #[inline]
    fn films(db: &Connection, viewer: Viewer<'_>, subjects: &[Subject]) -> Result<Vec<Shown>> {
        trailers::films(db, viewer, subjects)
    }
    #[inline]
    fn trailer(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Trailer>> {
        trailers::trailer(db, viewer, work)
    }
    #[inline]
    fn books(db: &Connection, viewer: Viewer<'_>) -> Result<Vec<WithTrailer>> {
        trailers::books(db, viewer)
    }
    #[inline]
    fn may_go_on(db: &Connection, viewer: Viewer<'_>, trailer: &Trailer) -> Result<bool> {
        trailers::may_go_on(db, viewer, trailer)
    }
}
