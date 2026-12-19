use std::path::Path;

use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::{self, Block, hex};
use wordperch_content::helper::Helper;
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_reading_api::prepared::{REUSABLE_TEXT_VERSIONS, Section};

pub(super) const MAX_EPUB_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Epub,
    Pdf,
    Comic(comic::Kind),
    Ebook(ebooks::Format),
    Refused(&'static str),
}

impl Format {
    pub(super) fn text_version(self) -> &'static str {
        match self {
            Self::Epub | Self::Refused(_) => epub::TEXT_VERSION,
            Self::Pdf => pdf::TEXT_VERSION,
            Self::Comic(_) => comic::TEXT_VERSION,
            Self::Ebook(format) => format.text_version(),
        }
    }

    pub(super) fn reusable(self) -> bool {
        REUSABLE_TEXT_VERSIONS.contains(&self.text_version())
    }

    pub(super) fn large(self) -> bool {
        matches!(self, Self::Comic(_))
    }
}

#[derive(Debug)]
pub(super) enum Unread {
    Reader(&'static str),
    Internal(String),
}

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

pub(super) fn kept(path: &Path) -> std::io::Result<Format> {
    Ok(match detect(path)? {
        Format::Refused(_) => Format::Epub,
        other @ (Format::Epub | Format::Pdf | Format::Comic(_) | Format::Ebook(_)) => other,
    })
}

pub(super) fn ebook_failure(failure: &ebooks::Failure) -> Unread {
    match failure {
        ebooks::Failure::Io(why) => Unread::Internal(why.clone()),
        other @ (ebooks::Failure::KindleDrm
        | ebooks::Failure::Kindle
        | ebooks::Failure::SizeLimit
        | ebooks::Failure::TextLimit
        | ebooks::Failure::InvalidFb2) => Unread::Reader(other.code()),
    }
}

#[derive(Debug)]
pub(super) struct Read {
    pub(super) sections: Vec<Section>,
    pub(super) blocks: Vec<Block>,
    pub(super) metadata: String,
    pub(super) layout: Option<(String, &'static str)>,
}

fn sha256(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Made<'a> {
    pub(super) converted: &'a Path,
    pub(super) extracted: &'a Path,
}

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

pub(super) fn comic_failure(error: &comic::ComicError) -> Unread {
    match error.code() {
        "invalid_comic" => Unread::Reader("invalid_comic"),
        "comic_page_limit" => Unread::Reader("comic_page_limit"),
        "unsupported_comic_archive" => Unread::Reader("unsupported_comic_archive"),
        "page_not_found" => Unread::Reader("page_not_found"),
        other => Unread::Internal(format!("the content helper refused: {other}")),
    }
}

pub(super) fn pdf_failure(error: &pdf::PdfError) -> Unread {
    match error.code() {
        "invalid_pdf" => Unread::Reader("invalid_pdf"),
        "unsupported_pdf_encryption" => Unread::Reader("unsupported_pdf_encryption"),
        "pdf_text_limit" => Unread::Reader("pdf_text_limit"),
        "page_not_found" => Unread::Reader("page_not_found"),
        other => Unread::Internal(format!("the content helper refused: {other}")),
    }
}
