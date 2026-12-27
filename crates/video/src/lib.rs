mod access;
mod contents;
mod episodes;
mod films;
mod index;
mod links;
mod listing;
mod shown;
mod subtitles;
mod trailers;
mod watching;
mod works;

use std::collections::BTreeMap;

use rusqlite::{Connection, Transaction};
use wordperch_store::{Result, Sqlite};
use wordperch_video_api::{
    About, Admitted, Card, Changes, Contents, Failure, File, FilePlace, Found, Kind, Link, Page, PictureKind, Playable,
    Report, Saved, Shelf, Shown, Source, Subject, Subtitles, Trailer, Viewer, Wanted, Watched, WithTrailer,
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
    #[inline]
    fn admitted(db: &Connection, source: &str) -> Result<Vec<Admitted>> {
        access::admitted(db, source)
    }
    #[inline]
    fn admit(tx: &Transaction<'_>, source: &str, section: &str, readers: &[String], now: i64) -> Result<bool> {
        access::admit(tx, source, section, readers, now)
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

impl wordperch_video_api::Films<Sqlite> for Video {
    #[inline]
    fn there_are(db: &Connection, viewer: Viewer<'_>, kind: Kind) -> Result<bool> {
        films::there_are(db, viewer, kind)
    }
    #[inline]
    fn shelf(db: &Connection, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Shelf> {
        films::shelf(db, viewer, page)
    }
    #[inline]
    fn card(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Card>> {
        films::card(db, viewer, work)
    }
    #[inline]
    fn about(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<About>> {
        films::about(db, viewer, work)
    }
    #[inline]
    fn playable(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Playable>> {
        films::playable(db, viewer, work)
    }
    #[inline]
    fn subtitles(db: &Connection, source: &str, item: &str, version: &str) -> Result<Vec<Subtitles>> {
        subtitles::of(db, source, item, version)
    }
    #[inline]
    fn picture(
        db: &Connection,
        viewer: Viewer<'_>,
        work: &str,
        kind: PictureKind,
    ) -> Result<Option<(String, FilePlace)>> {
        films::picture(db, viewer, work, kind)
    }
    #[inline]
    fn unread(db: &Connection, source: &str, most: u32) -> Result<Vec<(String, File)>> {
        contents::unread(db, source, most)
    }
    #[inline]
    fn read(tx: &Transaction<'_>, source: &str, item: &str, file: &File, contents: &Contents) -> Result<()> {
        contents::read(tx, source, item, file, contents)
    }
}

impl wordperch_video_api::Watching<Sqlite> for Video {
    #[inline]
    fn going(db: &Connection, viewer: Viewer<'_>, most: usize) -> Result<Vec<Card>> {
        watching::going(db, viewer, most)
    }
    #[inline]
    fn last_watched(db: &Connection, viewer: Viewer<'_>, first: &Card) -> Result<Option<i64>> {
        watching::last_watched(db, viewer.reader, &first.work)
    }
    #[inline]
    fn after(db: &Connection, viewer: Viewer<'_>, episode: &str) -> Result<Option<Card>> {
        watching::after(db, viewer, episode)
    }
    #[inline]
    fn report(tx: &Transaction<'_>, reader: &str, work: &str, report: &Report<'_>) -> Result<()> {
        watching::report(tx, reader, work, report)
    }
    #[inline]
    fn mark(tx: &Transaction<'_>, reader: &str, work: &str, watched: bool, now: i64) -> Result<()> {
        watching::mark(tx, reader, work, watched, now)
    }
    #[inline]
    fn keep_off_tv(tx: &Transaction<'_>, reader: &str, work: &str, off: bool) -> Result<()> {
        watching::keep_off_tv(tx, reader, work, off)
    }
    #[inline]
    fn history(db: &Connection, viewer: Viewer<'_>, before: Option<i64>, most: usize) -> Result<Vec<Watched>> {
        watching::history(db, viewer, before, most)
    }
    #[inline]
    fn forget_history(tx: &Transaction<'_>, reader: &str) -> Result<()> {
        watching::forget_history(tx, reader)
    }
}
