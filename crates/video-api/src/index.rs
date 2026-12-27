use std::collections::BTreeMap;

use wordperch_core::db::Db;

use crate::{Description, Failure, File, Item, Picture, Section, Source, Subtitles};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub item: Item,
    pub files: Vec<File>,
    pub description: Option<Description>,
    pub pictures: Vec<Picture>,
    pub subtitles: Vec<Subtitles>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub sections: Vec<Section>,
    pub changed: Vec<Entry>,
    pub gone: Vec<String>,
}

pub trait Index<D: Db> {
    fn begin(tx: &D::Tx<'_>, source: &str, viewers: &[String], now: i64) -> Result<(), D::Failure>;
    fn known(db: &D::Conn, source: &str) -> Result<BTreeMap<String, String>, D::Failure>;
    fn gather<'a>(
        source: &'a dyn Source,
        known: &'a BTreeMap<String, String>,
    ) -> impl Future<Output = Result<Changes, Failure>> + Send + 'a;
    fn change(tx: &D::Tx<'_>, source: &str, changes: &Changes, now: i64) -> Result<(), D::Failure>;
    fn finish(tx: &D::Tx<'_>, source: &str, now: i64) -> Result<(), D::Failure>;
    fn keep_only(tx: &D::Tx<'_>, sources: &[String]) -> Result<bool, D::Failure>;
}
