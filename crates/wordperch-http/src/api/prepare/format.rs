//! What a downloaded original is and how it is read (Kotlin `prepareForGrant`'s middle): every format the server
//! reads goes through [`Format`]. [`detect`] tells the format from the file itself, [`read`] makes the reading text,
//! its blocks, the book's metadata and, for a book read page by page, its layout, and [`Format::reusable`] says
//! whether an edition prepared from the same file may stand for it without reading it again.
//!
//! Every format the Kotlin server reads is read here: EPUB, PDF, a comic (CBZ, CB7, CBR, #125), and a KEPUB or FB2
//! read through the EPUB made from it, kept in `converted/` (#126). A file that is none of them is read as an EPUB,
//! as Kotlin reads it, and refused as one.

use std::path::Path;

use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::{self, Block, hex};
use wordperch_content::helper::Helper;
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_reading::prepared::{REUSABLE_TEXT_VERSIONS, Section};

/// The largest original read as text (`MAX_EPUB_BYTES`); only a comic may be larger.
pub(super) const MAX_EPUB_BYTES: u64 = 32 * 1024 * 1024;

/// A format the server reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    /// An EPUB: its spine chapters' text (`wp-epub-text-1`).
    Epub,
    /// A PDF, read through the content helper: text by outline chapter or page groups, or a scan's pages
    /// (`wp-pdf-text-2`).
    Pdf,
    /// A comic: a run of pages, sized from their pictures and drawn by the content helper (`wp-comic-1`).
    Comic(comic::Kind),
    /// A KEPUB or an FB2, read through the EPUB made from it (`wp-kepub-1`, `wp-fb2-1`).
    Ebook(ebooks::Format),
    /// A book `Ebooks.format` refuses when it is prepared: a Kindle book's code, or `io` for a file Kotlin fails on
    /// with an unexpected exception.
    Refused(&'static str),
}

impl Format {
    /// The text version an edition read this way has.
    pub(super) fn text_version(self) -> &'static str {
        match self {
            Self::Epub | Self::Refused(_) => epub::TEXT_VERSION,
            Self::Pdf => pdf::TEXT_VERSION,
            Self::Comic(_) => comic::TEXT_VERSION,
            Self::Ebook(format) => format.text_version(),
        }
    }

    /// Whether an edition prepared from the same file stands for it as it is (`REUSABLE_TEXT_VERSIONS`): a format
    /// read without pages. A PDF is read again each time, as Kotlin's is.
    pub(super) fn reusable(self) -> bool {
        REUSABLE_TEXT_VERSIONS.contains(&self.text_version())
    }

    /// Whether a file of this format may be larger than [`MAX_EPUB_BYTES`]: only a comic.
    pub(super) fn large(self) -> bool {
        matches!(self, Self::Comic(_))
    }
}

/// Why a book can't be read: a reader failure's code, or a failure of the server's own (an I/O error, the content
/// helper missing its library), which is a 500.
#[derive(Debug)]
pub(super) enum Unread {
    Reader(&'static str),
    Internal(String),
}

/// What a file is, from its first bytes (`Pdf.isPdf`, then `Comic.kind`, then `Ebooks.format`), as preparing it
/// sees it: a Kindle book is [`Format::Refused`].
pub(super) fn detect(path: &Path) -> std::io::Result<Format> {
    use std::io::Read as _;
    let mut head = Vec::with_capacity(1024);
    std::fs::File::open(path)?.take(1024).read_to_end(&mut head)?;
    if pdf::is_pdf(&head) {
        return Ok(Format::Pdf);
    }
    if let Some(kind) = comic::kind(path) {
        return Ok(Format::Comic(kind));
    }
    Ok(match ebooks::format(path) {
        Ok(Some(format)) => Format::Ebook(format),
        Ok(None) => Format::Epub,
        Err(failure) => Format::Refused(failure.code()),
    })
}

/// What a kept original is, as reading it sees it (`runCatching { Ebooks.format(path) }.getOrNull()`): a book
/// `Ebooks.format` refuses reads as the EPUB it may be.
pub(super) fn kept(path: &Path) -> std::io::Result<Format> {
    Ok(match detect(path)? {
        Format::Refused(_) => Format::Epub,
        other => other,
    })
}

/// A KEPUB's or FB2's failure as preparing it answers: Kotlin's code, or the server's own for an I/O failure.
pub(super) fn ebook_failure(failure: &ebooks::Failure) -> Unread {
    match failure {
        ebooks::Failure::Io(why) => Unread::Internal(why.clone()),
        other => Unread::Reader(other.code()),
    }
}

/// A book read: what preparing it stores.
#[derive(Debug)]
pub(super) struct Read {
    pub(super) sections: Vec<Section>,
    pub(super) blocks: Vec<Block>,
    /// `edition_metadata.fields`.
    pub(super) metadata: String,
    /// For a book read page by page: its layout file's JSON and its name for the reader (`pdf`, `pdf-scan`).
    pub(super) layout: Option<(String, &'static str)>,
}

fn sha256(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// Where reading a book keeps what it makes: the EPUB made from a KEPUB or FB2, and a 7z or RAR comic's pages.
#[derive(Debug, Clone, Copy)]
pub(super) struct Made<'a> {
    pub(super) converted: &'a Path,
    /// `pages/<sha>/src`, made when a comic is read.
    pub(super) extracted: &'a Path,
}

/// Reads `path` as `format` (`Epub.readPublication`, `Pdf.read`, `Comic.read`); a KEPUB or FB2 is converted to
/// `made.converted` first (`Ebooks.convert`) and read from there.
pub(super) fn read(format: Format, path: &Path, made: Made<'_>, helper: Option<&Helper>) -> Result<Read, Unread> {
    match format {
        Format::Refused("io") => Err(Unread::Internal("the book could not be read".into())),
        Format::Refused(code) => Err(Unread::Reader(code)),
        Format::Ebook(ebook) => {
            ebooks::convert(path, ebook, made.converted).map_err(|e| ebook_failure(&e))?;
            read(Format::Epub, made.converted, made, helper)
        }
        Format::Comic(_) => read_comic(path, made.extracted, helper),
        Format::Epub => {
            let publication = epub::extract(path).map_err(|e| Unread::Reader(e.code()))?;
            let blocks = blocks::reading_blocks(publication.texts());
            let sections = publication
                .resources
                .into_iter()
                .map(|r| Section {
                    href: r.href,
                    text: r.text,
                    sha256: r.text_sha256,
                })
                .collect();
            Ok(Read {
                sections,
                blocks,
                metadata: publication.metadata.to_json(),
                layout: None,
            })
        }
        Format::Pdf => {
            let helper = helper.ok_or_else(|| Unread::Internal("no content helper".into()))?;
            let book = pdf::read(helper, path).map_err(|e| pdf_failure(&e))?;
            let blocks = blocks::reading_blocks(book.resources.iter().map(|r| (r.href.as_str(), r.text.as_str())));
            let layout = Some((book.layout.to_json(), book.layout.name()));
            let sections = book
                .resources
                .into_iter()
                .map(|r| Section {
                    sha256: sha256(&r.text),
                    href: r.href,
                    text: r.text,
                })
                .collect();
            Ok(Read {
                sections,
                blocks,
                metadata: book.metadata.to_json(),
                layout,
            })
        }
    }
}

/// `Comic.read`: each page a section with no text, and the pages as the layout.
fn read_comic(path: &Path, extracted: &Path, helper: Option<&Helper>) -> Result<Read, Unread> {
    let helper = helper.ok_or_else(|| Unread::Internal("no content helper".into()))?;
    std::fs::create_dir_all(extracted).map_err(|e| Unread::Internal(e.to_string()))?;
    let book = comic::read(helper, path, Some(extracted)).map_err(|e| comic_failure(&e))?;
    let resources = book.resources();
    let blocks = blocks::reading_blocks(resources.iter().map(|r| (r.href.as_str(), r.text.as_str())));
    let sections = resources
        .into_iter()
        .map(|r| Section {
            sha256: sha256(&r.text),
            href: r.href,
            text: r.text,
        })
        .collect();
    Ok(Read {
        sections,
        blocks,
        metadata: book.metadata().to_json(),
        layout: Some((book.layout_json(), "comic")),
    })
}

/// A comic's refusal as the reader is told it; anything else the helper says is the server's own.
pub(super) fn comic_failure(error: &comic::ComicError) -> Unread {
    match error.code() {
        "invalid_comic" => Unread::Reader("invalid_comic"),
        "comic_page_limit" => Unread::Reader("comic_page_limit"),
        "unsupported_comic_archive" => Unread::Reader("unsupported_comic_archive"),
        "page_not_found" => Unread::Reader("page_not_found"),
        other => Unread::Internal(format!("the content helper refused: {other}")),
    }
}

/// A PDF's refusal as the reader is told it; anything the helper says that Kotlin never would is the server's own.
pub(super) fn pdf_failure(error: &pdf::PdfError) -> Unread {
    match error.code() {
        "invalid_pdf" => Unread::Reader("invalid_pdf"),
        "unsupported_pdf_encryption" => Unread::Reader("unsupported_pdf_encryption"),
        "pdf_text_limit" => Unread::Reader("pdf_text_limit"),
        "page_not_found" => Unread::Reader("page_not_found"),
        other => Unread::Internal(format!("the content helper refused: {other}")),
    }
}
