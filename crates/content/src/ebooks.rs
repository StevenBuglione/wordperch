mod fb2;
mod kepub;
pub(crate) mod write;

use std::fs::File;
use std::io::{Read, Write as _};
use std::path::Path;

pub use kepub::unwrap;

use crate::zip::{ZipError, ZipFile};

pub const FB2_TEXT_VERSION: &str = "wp-fb2-1";
pub const KEPUB_TEXT_VERSION: &str = "wp-kepub-1";
pub const MAX_FB2_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Kepub,
    Fb2,
    Fb2Zip,
}

impl Format {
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

    pub fn extension(self) -> &'static str {
        match self {
            Self::Kepub => ".kepub.epub",
            Self::Fb2 => ".fb2",
            Self::Fb2Zip => ".fb2.zip",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Kepub => "application/epub+zip",
            Self::Fb2 => "application/x-fictionbook+xml",
            Self::Fb2Zip => "application/zip",
        }
    }
}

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
    #[error("io: {0}")]
    Io(String),
}

impl Failure {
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
    Ok(zip_format(path).unwrap_or(None))
}

fn zip_format(path: &Path) -> Result<Option<Format>, ZipError> {
    let zip = ZipFile::open(path)?;
    let names: Vec<&str> = zip.entries().iter().take(4097).map(|e| e.name.as_str()).collect();
    if zip.entry("mimetype").is_some() {
        return Ok(kobo(&zip, &names)?.then_some(Format::Kepub));
    }
    Ok(matches!(names.as_slice(), [only] if only.to_ascii_lowercase().ends_with(".fb2")).then_some(Format::Fb2Zip))
}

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
        if usize::try_from(entry.size).is_ok_and(|size| size <= LIMIT) {
            let bytes = zip.read(&entry, LIMIT)?;
            if crate::java::text::decode_utf8(&bytes).contains("koboSpan") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub fn kindle(head: &[u8]) -> Result<Option<bool>, Failure> {
    if head.len() < 78 || head.get(60..68) != Some(b"BOOKMOBI".as_slice()) {
        return Ok(None);
    }
    let offset: [u8; 4] = head
        .get(78..82)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| Failure::Io("a Kindle header cut short".into()))?;
    let first = i32::from_be_bytes(offset);
    let len = i32::try_from(head.len()).unwrap_or(i32::MAX);
    if first < 0 || first.wrapping_add(14) > len {
        return Ok(Some(false));
    }
    let at = usize::try_from(first.wrapping_add(12)).map_err(io)?;
    let flag = head
        .get(at..at + 2)
        .ok_or_else(|| Failure::Io("record offset out of bounds".into()))?;
    Ok(Some(flag != [0, 0]))
}

fn fb2_head(head: &[u8]) -> bool {
    let start = head
        .iter()
        .find(|b| !matches!(b, 0xEF | 0xBB | 0xBF | b' ' | b'\n' | b'\r' | b'\t'));
    start == Some(&b'<') && head.windows(12).any(|w| w == b"<FictionBook")
}

pub fn converted(original: &Path, format: Format) -> Result<Vec<u8>, Failure> {
    let files = match format {
        Format::Kepub => kepub::clean(&ZipFile::open(original).map_err(io)?)?,
        Format::Fb2 => {
            let mut bytes = Vec::new();
            File::open(original)
                .and_then(|f| {
                    f.take(u64::try_from(MAX_FB2_BYTES + 1).unwrap_or(u64::MAX))
                        .read_to_end(&mut bytes)
                })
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
            if usize::try_from(entry.size).map_or(true, |size| size > MAX_FB2_BYTES) {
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
