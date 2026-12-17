//! Ebook formats the Kotlin server reads by converting them, once, to an EPUB (`content/Ebooks.kt`, #126): KEPUB
//! (`wp-kepub-1`) and `FictionBook` 2, alone or in a zip (`wp-fb2-1`). A Kindle book is refused.
//!
//! - [`format`] is `Ebooks.format`: what the first bytes and the zip directory say the file is.
//! - [`convert`] is `Ebooks.convert`: the EPUB made from the original, written to a temporary file and moved into
//!   place. [`crate::epub`] then reads it as any EPUB. The zip is this server's own (it is a cache), but every
//!   file in it is the one Kotlin writes, so the text, blocks, metadata, markup and pictures come out the same.
//!
//! The text decoding underneath is the JDK's: KEPUB chapters are UTF-8 with the JDK's replacements, and an FB2 is
//! read in any charset Xerces reads ([`crate::xml`]), single-byte and multi-byte alike.

mod fb2;
mod kepub;
mod write;

use std::fs::File;
use std::io::{Read, Write as _};
use std::path::Path;

pub use kepub::unwrap;

use crate::zip::{ZipError, ZipFile};

/// The text version of a book converted from FB2.
pub const FB2_TEXT_VERSION: &str = "wp-fb2-1";
/// The text version of a KEPUB with Kobo's spans taken out.
pub const KEPUB_TEXT_VERSION: &str = "wp-kepub-1";
/// The largest FB2 (or picture total) converted.
pub const MAX_FB2_BYTES: usize = 32 * 1024 * 1024;

/// A format to convert (`Ebooks.Format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// An EPUB a Kobo made: every sentence in a `koboSpan`, the body in two wrappers.
    Kepub,
    /// `FictionBook` 2: one XML file with its pictures inside.
    Fb2,
    /// An FB2 file alone in a zip.
    Fb2Zip,
}

impl Format {
    /// Kotlin's enum name, as the format vectors record it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Kepub => "KEPUB",
            Self::Fb2 => "FB2",
            Self::Fb2Zip => "FB2_ZIP",
        }
    }

    pub fn text_version(self) -> &'static str {
        match self {
            Self::Kepub => KEPUB_TEXT_VERSION,
            Self::Fb2 | Self::Fb2Zip => FB2_TEXT_VERSION,
        }
    }

    /// The extension an original of this format is downloaded with.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Kepub => ".kepub.epub",
            Self::Fb2 => ".fb2",
            Self::Fb2Zip => ".fb2.zip",
        }
    }

    /// The content type an original of this format is downloaded with.
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Kepub => "application/epub+zip",
            Self::Fb2 => "application/x-fictionbook+xml",
            Self::Fb2Zip => "application/zip",
        }
    }
}

/// Why a book can't be converted: Kotlin's `ReaderFailure` codes, and the I/O failures it doesn't turn into one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("unsupported_ebook_drm")]
    KindleDrm,
    #[error("unsupported_kindle_book")]
    Kindle,
    #[error("epub_size_limit")]
    SizeLimit,
    #[error("epub_text_limit")]
    TextLimit,
    #[error("invalid_fb2")]
    InvalidFb2,
    /// Kotlin throws an `IOException` (or, for a Kindle header cut short before its record offset or naming a
    /// record at the very top of the `int` range, an index exception), not a `ReaderFailure`: the original can't be read, or the converted zip can't be
    /// written (a KEPUB with two files of one name). The message is for the log.
    #[error("io: {0}")]
    Io(String),
}

impl Failure {
    /// The code the reader API answers with; `io` for a failure Kotlin gives no code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::KindleDrm => "unsupported_ebook_drm",
            Self::Kindle => "unsupported_kindle_book",
            Self::SizeLimit => "epub_size_limit",
            Self::TextLimit => "epub_text_limit",
            Self::InvalidFb2 => "invalid_fb2",
            Self::Io(_) => "io",
        }
    }
}

pub(crate) fn io(e: impl std::fmt::Display) -> Failure {
    Failure::Io(e.to_string())
}

/// `Ebooks.format(path)`: the format to convert, `None` for anything else (an EPUB, or not a book at all). A
/// Kindle book is refused.
pub fn format(path: &Path) -> Result<Option<Format>, Failure> {
    let mut head = Vec::with_capacity(4096);
    File::open(path)
        .and_then(|f| f.take(4096).read_to_end(&mut head))
        .map_err(io)?;
    if let Some(locked) = kindle(&head)? {
        return Err(if locked { Failure::KindleDrm } else { Failure::Kindle });
    }
    if fb2_head(&head) {
        return Ok(Some(Format::Fb2));
    }
    if head.len() < 4 || !head.starts_with(b"PK") {
        return Ok(None);
    }
    // Anything that goes wrong reading the zip makes it no format to convert.
    Ok(zip_format(path).unwrap_or(None))
}

fn zip_format(path: &Path) -> Result<Option<Format>, ZipError> {
    let zip = ZipFile::open(path)?;
    let names: Vec<&str> = zip.entries().iter().take(4097).map(|e| e.name.as_str()).collect();
    if zip.entry("mimetype").is_some() {
        return Ok(kobo(&zip, &names)?.then_some(Format::Kepub));
    }
    Ok((names.len() == 1 && names[0].to_ascii_lowercase().ends_with(".fb2")).then_some(Format::Fb2Zip))
}

/// A Kobo's EPUB marks its text with `koboSpan` spans; one in the first eight chapters is enough to tell.
fn kobo(zip: &ZipFile, names: &[&str]) -> Result<bool, ZipError> {
    const LIMIT: usize = 1 << 20;
    for name in names
        .iter()
        .filter(|n| n.to_ascii_lowercase().ends_with("html"))
        .take(8)
    {
        let Some(entry) = zip.entry(name) else {
            continue;
        };
        if entry.size <= LIMIT as u64 {
            let bytes = zip.read(&entry, LIMIT)?;
            if crate::java::text::decode_utf8(&bytes).contains("koboSpan") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `Ebooks.kindle(head)`: whether `head` starts a Kindle book (a Palm database of type BOOKMOBI), and whether its
/// text is encrypted; `None` when it isn't one.
pub fn kindle(head: &[u8]) -> Result<Option<bool>, Failure> {
    if head.len() < 78 || &head[60..68] != b"BOOKMOBI" {
        return Ok(None);
    }
    // The first record holds the PalmDOC header, whose bytes 12-13 say how the text is encrypted (0 for none).
    // Kotlin reads its offset without checking that the head holds it.
    let offset = head
        .get(78..82)
        .ok_or_else(|| Failure::Io("a Kindle header cut short".into()))?;
    let first = i32::from_be_bytes([offset[0], offset[1], offset[2], offset[3]]);
    let len = i32::try_from(head.len()).unwrap_or(i32::MAX);
    if first < 0 || first.wrapping_add(14) > len {
        return Ok(Some(false));
    }
    // An offset near `i32::MAX` wraps past the test above; Kotlin then indexes outside the array.
    let at = usize::try_from(first.wrapping_add(12)).map_err(io)?;
    let flag = head
        .get(at..at + 2)
        .ok_or_else(|| Failure::Io("record offset out of bounds".into()))?;
    Ok(Some(flag != [0, 0]))
}

/// `Ebooks.fb2Head`: after a byte order mark and blanks the file starts with `<`, and `<FictionBook` is in the head.
fn fb2_head(head: &[u8]) -> bool {
    let start = head
        .iter()
        .position(|b| !matches!(b, 0xEF | 0xBB | 0xBF | b' ' | b'\n' | b'\r' | b'\t'));
    start.is_some_and(|at| head[at] == b'<') && head.windows(12).any(|w| w == b"<FictionBook")
}

/// `Ebooks.convert`'s EPUB, as bytes.
pub fn converted(original: &Path, format: Format) -> Result<Vec<u8>, Failure> {
    let files = match format {
        Format::Kepub => kepub::clean(&ZipFile::open(original).map_err(io)?)?,
        Format::Fb2 => {
            let mut bytes = Vec::new();
            File::open(original)
                .and_then(|f| f.take(MAX_FB2_BYTES as u64 + 1).read_to_end(&mut bytes))
                .map_err(io)?;
            if bytes.len() > MAX_FB2_BYTES {
                return Err(Failure::SizeLimit);
            }
            fb2::epub(&bytes)?
        }
        Format::Fb2Zip => {
            let zip = ZipFile::open(original).map_err(io)?;
            let entry = zip
                .entries()
                .first()
                .cloned()
                .ok_or_else(|| Failure::Io("an empty zip".into()))?;
            if entry.size > MAX_FB2_BYTES as u64 {
                return Err(Failure::SizeLimit);
            }
            let bytes = zip.read(&entry, MAX_FB2_BYTES + 1).map_err(io)?;
            if bytes.len() > MAX_FB2_BYTES {
                return Err(Failure::SizeLimit);
            }
            fb2::epub(&bytes)?
        }
    };
    write::zip(&files)
}

/// `Ebooks.convert(original, format, target)`: the EPUB made from `original` at `target`, replacing what was there
/// in one step (a temporary file beside it, then a rename).
pub fn convert(original: &Path, format: Format, target: &Path) -> Result<(), Failure> {
    let bytes = converted(original, format)?;
    let parent = target.parent().ok_or_else(|| Failure::Io("no directory".into()))?;
    std::fs::create_dir_all(parent).map_err(io)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".converting-")
        .suffix(".epub")
        .tempfile_in(parent)
        .map_err(io)?;
    temp.write_all(&bytes).map_err(io)?;
    temp.persist(target).map_err(io)?;
    Ok(())
}
