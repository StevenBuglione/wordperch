use crate::files::{self, OFFLINE};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::Path;
use wordperch_content::{comic, ebooks, epub, helper::Helper, pdf};
use wordperch_folders_api::{Identifier, Metadata};
use wordperch_store::{Error, Result};

const INVALID: Error = Error::Failure("invalid_library_book");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unsupported,
    Protected,
    Damaged,
    ChapterTooLong,
    Server,
}

type Inspected<T> = std::result::Result<T, Refusal>;

fn server<E>(_: E) -> Refusal {
    Refusal::Server
}

fn printed_refusal(code: &str, broken: bool) -> Refusal {
    match code {
        "unsupported_pdf_encryption" => Refusal::Protected,
        "comic_page_limit" | "pdf_text_limit" | "pdf_page_limit" => Refusal::Unsupported,
        code if code.starts_with("unsupported") => Refusal::Unsupported,
        _ if broken => Refusal::Server,
        _ => Refusal::Damaged,
    }
}

fn epub_refusal(failure: &epub::Failure) -> Refusal {
    match failure {
        epub::Failure::Encrypted => Refusal::Protected,
        epub::Failure::ChapterLimit => Refusal::ChapterTooLong,
        epub::Failure::Unsupported | epub::Failure::TextLimit => Refusal::Unsupported,
        epub::Failure::Invalid(_) => Refusal::Damaged,
    }
}

fn converted_refusal(failure: &ebooks::Failure) -> Refusal {
    match failure {
        ebooks::Failure::KindleDrm => Refusal::Protected,
        ebooks::Failure::Kindle | ebooks::Failure::SizeLimit | ebooks::Failure::TextLimit => Refusal::Unsupported,
        ebooks::Failure::InvalidFb2 => Refusal::Damaged,
        ebooks::Failure::Io(_) => Refusal::Server,
    }
}
pub(crate) const MAX: u64 = 1024 * 1024 * 1024;

pub(crate) fn hash(mut f: &File) -> Result<String> {
    f.rewind().map_err(|_| OFFLINE)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 16_384];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buffer).map_err(|_| OFFLINE)?;
        if n == 0 {
            break;
        }
        size = size.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
        if size > MAX {
            return Err(INVALID);
        }
        hash.update(buffer.get(..n).ok_or(INVALID)?);
    }
    f.rewind().map_err(|_| OFFLINE)?;
    Ok(wordperch_content::blocks::hex(&hash.finalize()))
}

fn helper_stopped(error: &wordperch_content::helper::HelperError) -> bool {
    use wordperch_content::helper::HelperError;
    matches!(error, HelperError::Start(_) | HelperError::Io(_))
}

fn printed(mut file: &File, ext: &str) -> Inspected<(epub::Metadata, epub::CatalogFields)> {
    let helper = Helper::locate(wordperch_content::helper::Limits::default()).map_err(server)?;
    let mut copy = tempfile::NamedTempFile::new().map_err(server)?;
    file.rewind().map_err(server)?;
    if std::io::copy(&mut file.take(MAX + 1), &mut copy).map_err(server)? > MAX {
        return Err(Refusal::Unsupported);
    }
    if ext == "pdf" {
        let book = pdf::read(&helper, copy.path()).map_err(|e| {
            let broken = matches!(&e, pdf::PdfError::Helper(error) if helper_stopped(error));
            printed_refusal(e.code(), broken)
        })?;
        let data = book.metadata;
        return Ok((
            epub::Metadata {
                title: data.title,
                creators: data.creators,
                languages: data.languages,
                publisher: data.publisher,
            },
            epub::CatalogFields::default(),
        ));
    }
    let book = comic::read(&helper, copy.path(), None).map_err(|e| {
        let broken = matches!(&e, comic::ComicError::Helper(error) if helper_stopped(error));
        printed_refusal(e.code(), broken)
    })?;
    let data = book.metadata();
    let number = book.info.number.as_deref().and_then(epub::position);
    Ok((
        epub::Metadata {
            title: data.title,
            creators: data.creators,
            languages: data.languages,
            publisher: data.publisher,
        },
        epub::CatalogFields {
            number: number.filter(|_| book.info.series.is_some()),
            series: book.info.series,
            ..epub::CatalogFields::default()
        },
    ))
}

fn digital(path: &Path, ext: &str) -> Inspected<(epub::Metadata, epub::CatalogFields, u64)> {
    let mut converted;
    let path = if let Some(kind) = ebooks::format(path).map_err(|e| converted_refusal(&e))? {
        if ext == "fb2" && kind != ebooks::Format::Fb2 {
            return Err(Refusal::Unsupported);
        }
        converted = tempfile::NamedTempFile::new().map_err(server)?;
        converted
            .write_all(&ebooks::converted(path, kind).map_err(|e| converted_refusal(&e))?)
            .map_err(server)?;
        converted.path()
    } else if ext == "epub" {
        path
    } else {
        return Err(Refusal::Damaged);
    };
    let book = epub::extract(path).map_err(|e| epub_refusal(&e))?;
    let fields = epub::catalog(path).map_err(|e| epub_refusal(&e))?;
    let words = book
        .resources
        .iter()
        .map(|r| u64::try_from(r.text.split_whitespace().count()).unwrap_or_default())
        .sum();
    Ok((book.metadata, fields, words))
}

pub(crate) struct Read {
    pub(crate) metadata: Metadata,
    pub(crate) named_after_file: bool,
    pub(crate) filed_as: Vec<(String, String)>,
}

pub(crate) fn read(file: &File, name: &str) -> Inspected<Read> {
    let (base, extension) = name.rsplit_once('.').ok_or(Refusal::Unsupported)?;
    let ext = extension.to_ascii_lowercase();
    let (info, fields, words) = if matches!(ext.as_str(), "epub" | "fb2") {
        digital(&files::anchored(file), &ext)?
    } else {
        let (info, fields) = printed(file, &ext)?;
        (info, fields, 0)
    };
    let mut identifiers = fields
        .identifiers
        .into_iter()
        .map(|(kind, value)| Identifier { kind, value })
        .collect::<Vec<_>>();
    identifiers.sort();
    identifiers.dedup();
    let title = info.title.filter(|title| !title.trim().is_empty());
    let named_after_file = title.is_none();
    let metadata = Metadata {
        title: title.unwrap_or_else(|| base.rsplit('/').next().unwrap_or(base).to_owned()),
        authors: info.creators,
        language: info.languages.into_iter().next(),
        publisher: info.publisher,
        series: fields.series,
        cover: fields.cover,
        isbn: fields.isbn,
        words,
        number: fields.number,
        description: fields.description,
        date: fields.date,
        identifiers,
    };
    Ok(Read {
        metadata,
        named_after_file,
        filed_as: fields.filed_as,
    })
}

pub(crate) fn inspect(file: &File, name: &str) -> Result<Metadata> {
    let read = read(file, name).map_err(|refusal| match refusal {
        Refusal::Server => OFFLINE,
        Refusal::Unsupported | Refusal::Protected | Refusal::Damaged | Refusal::ChapterTooLong => INVALID,
    })?;
    let read = read.metadata;
    Ok(if is_text(name) {
        read
    } else {
        Metadata {
            series: None,
            number: None,
            ..read
        }
    })
}

fn is_text(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ending)| ["epub", "fb2"].iter().any(|text| text.eq_ignore_ascii_case(ending)))
}
