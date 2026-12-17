//! EPUB books as the Kotlin server reads them (`content/Epub.kt`, text version `wp-epub-text-1`): the stored
//! reading text of every spine chapter, the book's metadata, a chapter's markup and the book's pictures.
//!
//! - [`extract`] is `Epub.readPublication`: the package checks, in Kotlin's order and with its failure codes, and
//!   every chapter's text. [`crate::blocks::reading_blocks`] cuts the result into stored blocks.
//! - [`markup`] is `Epub.markup`: headings, epigraphs, emphasis, note references with their notes' words, and
//!   pictures, for one chapter; anything wrong gives no marks.
//! - [`image`] is `Epub.image`: a picture the package lists, with its media type.
//!
//! KEPUB and FB2 books are converted to an EPUB file first and read here (slice 3).

mod chapter;
mod package;

use std::path::Path;

use serde::Serialize;
use wordperch_domain::kotlin;

use crate::zip::{Entry, ZipFile};

pub use package::Metadata;

/// The text version an EPUB's text is stored under.
pub const TEXT_VERSION: &str = "wp-epub-text-1";
/// The most one text entry (a chapter, the container or the package) may hold.
pub const MAX_TEXT_ENTRY: usize = 1024 * 1024;
/// The most all text entries read for one book (or one markup request) may hold together.
pub const MAX_TEXT_TOTAL: usize = 8 * MAX_TEXT_ENTRY;
/// The largest picture [`image`] serves.
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

/// Why a book can't be read: Kotlin's `ReaderFailure` codes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// `invalid_epub`, with why (for the log only: structure, never the book's text).
    #[error("invalid_epub: {0}")]
    Invalid(String),
    #[error("epub_text_limit")]
    TextLimit,
    #[error("unsupported_epub")]
    Unsupported,
    #[error("unsupported_epub_encryption")]
    Encrypted,
}

impl Failure {
    /// The code the reader API answers with.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_epub",
            Self::TextLimit => "epub_text_limit",
            Self::Unsupported => "unsupported_epub",
            Self::Encrypted => "unsupported_epub_encryption",
        }
    }
}

pub(crate) fn invalid(why: impl Into<String>) -> Failure {
    Failure::Invalid(why.into())
}

/// One spine chapter as stored (`ReadingResource`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// The chapter's path relative to the package file, decoded.
    pub href: String,
    /// The reading text; an unpaired surrogate is `?`, as the JVM writes it to the database.
    pub text: String,
    /// The text's length in UTF-16 units, as Kotlin counts it.
    pub utf16_length: usize,
    /// Lower-case hex SHA-256 of the text's UTF-8 bytes.
    pub text_sha256: String,
}

/// A book's chapters and metadata (`EpubPublication`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publication {
    pub resources: Vec<Resource>,
    pub metadata: Metadata,
}

impl Publication {
    /// `(href, text)` pairs for [`crate::blocks::reading_blocks`].
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.resources.iter().map(|r| (r.href.as_str(), r.text.as_str()))
    }
}

/// One mark of a chapter's markup (`Markup`), as the reader is sent it.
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

/// A chapter's markup as the route answers it (`ChapterMarkup`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterMarkup<'a> {
    pub href: &'a str,
    pub marks: &'a [Markup],
}

impl ChapterMarkup<'_> {
    /// The JSON body, as kotlinx.serialization writes it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// `Epub.readPublication(path)`.
pub fn extract(path: &Path) -> Result<Publication, Failure> {
    let archive = ZipFile::open(path).map_err(|e| invalid(format!("unreadable: {e}")))?;
    Book::new(archive).publication()
}

/// `Epub.markup(path, href)`: the chapter at `href` (as the package gives it) with its marks; none when anything
/// about it can't be read.
pub fn markup(path: &Path, href: &str) -> Vec<Markup> {
    let Ok(archive) = ZipFile::open(path) else {
        return Vec::new();
    };
    package::markup(&mut Book::new(archive), href).unwrap_or_default()
}

/// `Epub.image(path, entry)`: the bytes and media type of a picture the package lists.
pub fn image(path: &Path, entry: &str) -> Option<(Vec<u8>, String)> {
    let archive = ZipFile::open(path).ok()?;
    package::image(&mut Book::new(archive), entry).ok().flatten()
}

/// An open book and how much of its text allowance it has read (Kotlin's `Epub` instance).
pub(crate) struct Book {
    archive: ZipFile,
    spent: usize,
}

impl Book {
    fn new(archive: ZipFile) -> Self {
        Self { archive, spent: 0 }
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        self.archive.entries()
    }

    pub(crate) fn has_entry(&self, name: &str) -> bool {
        self.archive.entry(name).is_some()
    }

    /// `text(path)`: a text entry's bytes, within the limits.
    pub(crate) fn text(&mut self, path: &str) -> Result<Vec<u8>, Failure> {
        let entry = self
            .archive
            .entry(path)
            .ok_or_else(|| invalid(format!("missing entry {path}")))?;
        if entry.is_directory() || entry.size > MAX_TEXT_ENTRY as u64 {
            return Err(Failure::TextLimit);
        }
        let bytes = self
            .archive
            .read(&entry, MAX_TEXT_ENTRY + 1)
            .map_err(|e| invalid(format!("unreadable: {e}")))?;
        // Spent even when it fails, as Kotlin counts it.
        self.spent += bytes.len();
        if bytes.len() > MAX_TEXT_ENTRY || self.spent > MAX_TEXT_TOTAL {
            return Err(Failure::TextLimit);
        }
        Ok(bytes)
    }

    /// A picture's bytes, when the entry holds 1 byte to [`MAX_IMAGE_BYTES`].
    pub(crate) fn picture(&self, path: &str) -> Option<Vec<u8>> {
        let entry = self.archive.entry(path)?;
        if !(1..=MAX_IMAGE_BYTES).contains(&entry.size) {
            return None;
        }
        let limit = usize::try_from(MAX_IMAGE_BYTES).ok()? + 1;
        let bytes = self.archive.read(&entry, limit).ok()?;
        (bytes.len() as u64 <= MAX_IMAGE_BYTES).then_some(bytes)
    }
}

/// `safePath`: a relative path without empty, `.` or `..` segments, backslashes, colons or NULs.
pub(crate) fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':', '\0'])
        && path
            .trim_end_matches('/')
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// Kotlin's text as stored: UTF-16 units written out, an unpaired surrogate as `?`.
pub(crate) fn stored(units: &[u16]) -> String {
    kotlin::from_units(units)
}
