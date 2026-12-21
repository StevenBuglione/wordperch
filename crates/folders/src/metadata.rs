use crate::files::{self, OFFLINE};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::Path;
use wordperch_content::{comic, ebooks, epub, helper::Helper, pdf};
use wordperch_folders_api::Metadata;
use wordperch_store::{Error, Result};

const INVALID: Error = Error::Failure("invalid_library_book");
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

fn printed(mut file: &File, ext: &str) -> Result<epub::Metadata> {
    let helper = Helper::locate(wordperch_content::helper::Limits::default()).map_err(|_| OFFLINE)?;
    let mut copy = tempfile::NamedTempFile::new().map_err(|_| OFFLINE)?;
    file.rewind().map_err(|_| OFFLINE)?;
    if std::io::copy(&mut file.take(MAX + 1), &mut copy).map_err(|_| OFFLINE)? > MAX {
        return Err(INVALID);
    }
    let data = if ext == "pdf" {
        pdf::read(&helper, copy.path())
            .map(|book| book.metadata)
            .map_err(|_| INVALID)
    } else {
        comic::read(&helper, copy.path(), None)
            .map(|book| book.metadata())
            .map_err(|_| INVALID)
    }?;
    Ok(epub::Metadata {
        title: data.title,
        creators: data.creators,
        languages: data.languages,
        publisher: data.publisher,
    })
}

fn digital(path: &Path, ext: &str) -> Result<(epub::Metadata, epub::CatalogFields, u64)> {
    let mut converted;
    let path = if let Some(kind) = ebooks::format(path).map_err(|_| INVALID)? {
        if ext == "fb2" && kind != ebooks::Format::Fb2 {
            return Err(INVALID);
        }
        converted = tempfile::NamedTempFile::new().map_err(|_| OFFLINE)?;
        converted
            .write_all(&ebooks::converted(path, kind).map_err(|_| INVALID)?)
            .map_err(|_| OFFLINE)?;
        converted.path()
    } else if ext == "epub" {
        path
    } else {
        return Err(INVALID);
    };
    let book = epub::extract(path).map_err(|_| INVALID)?;
    let fields = epub::catalog(path).map_err(|_| INVALID)?;
    let words = book
        .resources
        .iter()
        .map(|r| u64::try_from(r.text.split_whitespace().count()).unwrap_or_default())
        .sum();
    Ok((book.metadata, fields, words))
}

pub(crate) fn inspect(file: &File, name: &str) -> Result<Metadata> {
    let (base, extension) = name.rsplit_once('.').ok_or(INVALID)?;
    let ext = extension.to_ascii_lowercase();
    let (info, fields, words) = if matches!(ext.as_str(), "epub" | "fb2") {
        digital(&files::anchored(file), &ext)?
    } else {
        (printed(file, &ext)?, epub::CatalogFields::default(), 0)
    };
    Ok(Metadata {
        title: info
            .title
            .unwrap_or_else(|| base.rsplit('/').next().unwrap_or(base).to_owned()),
        authors: info.creators,
        language: info.languages.into_iter().next(),
        publisher: info.publisher,
        series: fields.series,
        cover: fields.cover,
        isbn: fields.isbn,
        words,
    })
}
