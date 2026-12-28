mod chapter;
mod outline;
mod package;

use std::path::Path;

use serde::Serialize;
use wordperch_core::utf16;

use crate::contents::Contents;
use crate::zip::{Entry, ZipFile};

pub use package::Metadata;

pub const TEXT_VERSION: &str = "wp-epub-text-1";
pub const MAX_TEXT_ENTRY: usize = 1024 * 1024;
pub const MAX_TEXT_TOTAL: usize = 8 * MAX_TEXT_ENTRY;
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("invalid_epub: {0}")]
    Invalid(String),
    #[error("epub_text_limit")]
    TextLimit,
    #[error("epub_text_limit")]
    ChapterLimit,
    #[error("unsupported_epub")]
    Unsupported,
    #[error("unsupported_epub_encryption")]
    Encrypted,
}

impl Failure {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_epub",
            Self::TextLimit | Self::ChapterLimit => "epub_text_limit",
            Self::Unsupported => "unsupported_epub",
            Self::Encrypted => "unsupported_epub_encryption",
        }
    }
}

pub(crate) fn invalid(why: impl Into<String>) -> Failure {
    Failure::Invalid(why.into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub href: String,
    pub text: String,
    pub utf16_length: usize,
    pub text_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publication {
    pub resources: Vec<Resource>,
    pub metadata: Metadata,
}

impl Publication {
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.resources.iter().map(|r| (r.href.as_str(), r.text.as_str()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Markup {
    pub start: usize,
    pub end: usize,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterMarkup<'a> {
    pub href: &'a str,
    pub marks: &'a [Markup],
}

impl ChapterMarkup<'_> {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

pub fn extract(path: &Path) -> Result<Publication, Failure> {
    let archive = ZipFile::open(path).map_err(|e| invalid(format!("unreadable: {e}")))?;
    Book::new(archive).publication()
}

pub fn markup(path: &Path, href: &str) -> Vec<Markup> {
    let Ok(archive) = ZipFile::open(path) else {
        return Vec::new();
    };
    package::markup(&mut Book::new(archive), href).unwrap_or_default()
}

pub fn pictured(path: &Path, hrefs: Vec<String>) -> Vec<String> {
    let Ok(archive) = ZipFile::open(path) else {
        return Vec::new();
    };
    let book = &mut Book::new(archive);
    let shows = |mark: &Markup| mark.kind == "figure" && mark.image.is_some();
    let mut found = hrefs;
    found.retain(|href| package::markup(book, href).is_ok_and(|marks| marks.iter().any(shows)));
    found
}

pub fn contents(path: &Path) -> Result<Contents, Failure> {
    let archive = ZipFile::open(path).map_err(|e| invalid(format!("unreadable: {e}")))?;
    outline::contents(&mut Book::new(archive))
}

pub fn headings(path: &Path) -> Result<Contents, Failure> {
    let archive = ZipFile::open(path).map_err(|e| invalid(format!("unreadable: {e}")))?;
    outline::headings(&mut Book::new(archive))
}

pub fn image(path: &Path, entry: &str) -> Option<(Vec<u8>, String)> {
    let archive = ZipFile::open(path).ok()?;
    package::image(&mut Book::new(archive), entry).ok().flatten()
}

pub(crate) struct Book {
    archive: ZipFile,
    spent: usize,
}

impl Book {
    pub(crate) fn new(archive: ZipFile) -> Self {
        Self { archive, spent: 0 }
    }

    pub(crate) fn missing(&self) -> Option<std::ops::Range<u64>> {
        self.archive.missing()
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        self.archive.entries()
    }

    pub(crate) fn has_entry(&self, name: &str) -> bool {
        self.archive.entry(name).is_some()
    }

    pub(crate) fn text(&mut self, path: &str) -> Result<Vec<u8>, Failure> {
        let entry = self
            .archive
            .entry(path)
            .ok_or_else(|| invalid(format!("missing entry {path}")))?;
        if entry.is_directory() || usize::try_from(entry.size).map_or(true, |size| size > MAX_TEXT_ENTRY) {
            return Err(Failure::ChapterLimit);
        }
        let bytes = self
            .archive
            .read(&entry, MAX_TEXT_ENTRY + 1)
            .map_err(|e| invalid(format!("unreadable: {e}")))?;
        self.spent += bytes.len();
        if bytes.len() > MAX_TEXT_ENTRY {
            return Err(Failure::ChapterLimit);
        }
        if self.spent > MAX_TEXT_TOTAL {
            return Err(Failure::TextLimit);
        }
        Ok(bytes)
    }

    pub(crate) fn holds(&self, path: &str) -> bool {
        self.archive.entry(path).is_some_and(|entry| !entry.is_directory())
    }

    pub(crate) fn picture(&self, path: &str) -> Option<Vec<u8>> {
        let entry = self.archive.entry(path)?;
        if !(1..=MAX_IMAGE_BYTES).contains(&entry.size) {
            return None;
        }
        let limit = usize::try_from(MAX_IMAGE_BYTES).ok()? + 1;
        let bytes = self.archive.read(&entry, limit).ok()?;
        u64::try_from(bytes.len())
            .is_ok_and(|len| len <= MAX_IMAGE_BYTES)
            .then_some(bytes)
    }
}

pub(crate) fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':', '\0'])
        && path
            .trim_end_matches('/')
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

pub(crate) fn stored(units: &[u16]) -> String {
    utf16::from_units(units)
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct CatalogFields {
    pub cover: Option<String>,
    pub series: Option<String>,
    pub number: Option<f64>,
    pub isbn: Option<String>,
    pub description: Option<String>,
    pub date: Option<String>,
    pub identifiers: Vec<(String, String)>,
    pub filed_as: Vec<(String, String)>,
}

pub fn position(text: &str) -> Option<f64> {
    package::position(text)
}

pub(crate) fn cover(book: &mut Book) -> Option<Vec<u8>> {
    let entry = package::catalog(book).ok()?.cover?;
    package::image(book, &entry).ok().flatten().map(|(bytes, _)| bytes)
}

pub fn catalog(path: &Path) -> Result<CatalogFields, Failure> {
    let archive = ZipFile::open(path).map_err(|e| invalid(format!("unreadable: {e}")))?;
    package::catalog(&mut Book::new(archive))
}
