//! What a downloaded original is and how it is read (Kotlin `prepareForGrant`'s middle): every format the server
//! reads goes through [`Format`]. [`detect`] tells the format from the file itself, [`read`] makes the reading text,
//! its blocks, the book's metadata and, for a book read page by page, its layout, and [`Format::reusable`] says
//! whether an edition prepared from the same file may stand for it without reading it again.
//!
//! EPUB, PDF, KEPUB and FB2 are read here; a KEPUB or FB2 is read through the EPUB made from it, kept in
//! `converted/` (#126). The comics reader (#125) plugs in as a further variant of [`Format`] with its detection in
//! [`detect`]. Until it does, a file that may be one, or anything else that is none of these, is
//! [`Format::Unported`]: Kotlin prepares it, as it did before (the front door hands the request back, and
//! `/internal/prepare` tells Kotlin to prepare it itself).

use std::path::Path;

use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::{self, Block, hex};
use wordperch_content::helper::Helper;
use wordperch_content::{ebooks, epub, pdf};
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
    /// A KEPUB or an FB2, read through the EPUB made from it (`wp-kepub-1`, `wp-fb2-1`).
    Ebook(ebooks::Format),
    /// A book `Ebooks.format` refuses when it is prepared: a Kindle book's code, or `io` for a file Kotlin fails on
    /// with an unexpected exception.
    Refused(&'static str),
    /// A comic or anything else Kotlin tells apart: not read here yet.
    Unported,
}

impl Format {
    /// The text version an edition read this way has.
    pub(super) fn text_version(self) -> &'static str {
        match self {
            Self::Epub | Self::Refused(_) | Self::Unported => epub::TEXT_VERSION,
            Self::Pdf => pdf::TEXT_VERSION,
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
        matches!(self, Self::Unported)
    }
}

/// Why a book can't be read: a reader failure's code, or a failure of the server's own (an I/O error, the content
/// helper missing its library), which is a 500.
#[derive(Debug)]
pub(super) enum Unread {
    Reader(&'static str),
    Internal(String),
    /// A format Kotlin reads and this server doesn't yet.
    Unported,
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
    match ebooks::format(path) {
        Ok(Some(format)) => return Ok(Format::Ebook(format)),
        Ok(None) => {}
        Err(failure) => return Ok(Format::Refused(failure.code())),
    }
    if !head.starts_with(b"PK\x03\x04") {
        return Ok(Format::Unported);
    }
    let Ok(zip) = wordperch_content::zip::ZipFile::open(path) else {
        return Ok(Format::Unported);
    };
    if zip.entry("META-INF/container.xml").is_none() && zip.entry("mimetype").is_none() {
        return Ok(Format::Unported);
    }
    Ok(Format::Epub)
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

/// Reads `path` as `format` (`Epub.readPublication`, `Pdf.read`); a KEPUB or FB2 is converted to `converted`
/// first (`Ebooks.convert`) and read from there.
pub(super) fn read(format: Format, path: &Path, converted: &Path, helper: Option<&Helper>) -> Result<Read, Unread> {
    match format {
        Format::Unported => Err(Unread::Unported),
        Format::Refused("io") => Err(Unread::Internal("the book could not be read".into())),
        Format::Refused(code) => Err(Unread::Reader(code)),
        Format::Ebook(ebook) => {
            ebooks::convert(path, ebook, converted).map_err(|e| ebook_failure(&e))?;
            read(Format::Epub, converted, converted, helper)
        }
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
