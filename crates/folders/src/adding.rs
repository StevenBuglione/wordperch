mod check;
mod details;
mod files;
mod items;
mod library;
mod service;
mod tidy;

pub(crate) use details::correct;
pub(crate) use library::is_added;

pub(crate) fn open(originals: &std::path::Path, digest: &str) -> wordperch_store::Result<std::fs::File> {
    files::open(&files::kept(originals, digest)).map_err(|_| crate::files::OFFLINE)
}
