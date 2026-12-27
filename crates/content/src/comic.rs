mod archive;
mod info;
pub mod size;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wordperch_core::numeric::{Approx, Saturate};

pub use archive::{Archive, ReadEntry, Visit, bounded, open};
pub use info::{ComicInfo, comic_info};

use crate::contents::PageMark;
use crate::helper::{Helper, HelperError, Job, JobResult, Reply};
use crate::java::chars::compare_to_ignore_case;
use crate::java::collections::hash_map_order;
use crate::order::sort_pages;
use crate::pdf::{DrawnPage, Layout, LayoutPage, MAX_PAGE_PIXELS_HIGH, Metadata, Resource};

pub const TEXT_VERSION: &str = "wp-comic-1";
pub const PAGES_VERSION: u32 = 2;
pub const MAX_PAGES: usize = 2000;
pub const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_COMIC_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_PAGE_PIXELS: i64 = 120_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "ZIP")]
    Zip,
    #[serde(rename = "SEVEN_ZIP")]
    SevenZip,
    #[serde(rename = "RAR")]
    Rar,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::SevenZip => "SEVEN_ZIP",
            Self::Rar => "RAR",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ComicError {
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Helper(#[from] HelperError),
}

impl ComicError {
    pub fn refused(code: &str) -> Self {
        Self::Refused(code.to_owned())
    }

    pub fn invalid() -> Self {
        Self::refused("invalid_comic")
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Refused(code) => code,
            Self::Helper(_) => "invalid_comic",
        }
    }
}

pub fn page_href(page: usize) -> String {
    format!("comic-page-{:04}", page + 1)
}

pub fn source_name(entry: &str) -> String {
    let digest = Sha256::digest(entry.as_bytes());
    crate::blocks::hex(digest.get(..16).unwrap_or_default())
}

pub fn is_page(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    let Some((stem, extension)) = base.rsplit_once('.') else {
        return false;
    };
    let picture = ["jpg", "jpeg", "png", "gif", "webp", "bmp"]
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e));
    let line_end = |c: char| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    picture
        && !stem.is_empty()
        && !base.contains(line_end)
        && !base.starts_with('.')
        && !name.starts_with("__MACOSX/")
        && !name.contains("/__MACOSX/")
}

pub fn drawn_size(w: i32, h: i32, width: u32) -> Result<(u32, u32), ComicError> {
    if i64::from(w) * i64::from(h) > MAX_PAGE_PIXELS {
        return Err(ComicError::refused("comic_page_limit"));
    }
    let scale = 1f32
        .min(Approx::<f32>::approx(width) / Approx::<f32>::approx(w))
        .min(MAX_PAGE_PIXELS_HIGH / Approx::<f32>::approx(h));
    let side = |pixels: i32| {
        Saturate::<i32>::saturate(Approx::<f32>::approx(pixels) * scale)
            .max(1)
            .unsigned_abs()
    };
    Ok((side(w), side(h)))
}

fn is_comic_info(name: &str) -> bool {
    let base: Vec<u16> = name.rsplit('/').next().unwrap_or(name).encode_utf16().collect();
    let target: Vec<u16> = "ComicInfo.xml".encode_utf16().collect();
    base.len() == target.len() && compare_to_ignore_case(&base, &target) == 0
}

pub fn kind(path: &Path) -> Option<Kind> {
    let mut head = [0u8; 8];
    let read = std::fs::File::open(path)
        .and_then(|mut f| read_head(&mut f, &mut head))
        .ok()?;
    let head = head.get(..read).unwrap_or_default();
    if head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(Kind::SevenZip)
    } else if head.starts_with(b"Rar!\x1a\x07") {
        Some(Kind::Rar)
    } else if head.starts_with(b"PK\x03\x04") {
        zip_comic(path).then_some(Kind::Zip)
    } else {
        None
    }
}

fn read_head(file: &mut std::fs::File, head: &mut [u8]) -> std::io::Result<usize> {
    use std::io::Read as _;
    let mut filled = 0;
    while filled < head.len() {
        let Some(rest) = head.get_mut(filled..) else {
            break;
        };
        match file.read(rest)? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

fn zip_comic(path: &Path) -> bool {
    let Ok(zip) = crate::zip::ZipFile::open(path) else {
        return false;
    };
    let names: Vec<&str> = zip
        .entries()
        .iter()
        .filter(|e| !e.is_directory())
        .map(|e| e.name.as_str())
        .collect();
    let epub = if names.contains(&"META-INF/container.xml") {
        true
    } else if let Some(entry) = zip.entry("mimetype") {
        let Ok(bytes) = zip.read(&entry, 64) else {
            return false;
        };
        wordperch_core::utf16::trim(&crate::java::text::decode_utf8(&bytes)) == "application/epub+zip"
    } else {
        false
    };
    !epub && names.iter().any(|n| is_page(n))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComicPage {
    pub name: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComicBook {
    #[serde(rename = "archive")]
    pub kind: Kind,
    pub pages: Vec<ComicPage>,
    pub info: ComicInfo,
}

impl ComicBook {
    pub fn resources(&self) -> Vec<Resource> {
        (0..self.pages.len())
            .map(|i| Resource {
                href: page_href(i),
                text: String::new(),
            })
            .collect()
    }

    pub fn title(&self) -> Option<String> {
        let info = &self.info;
        info.title.clone().or_else(|| {
            let series = info.series.as_ref()?;
            Some(
                info.number
                    .as_ref()
                    .map_or_else(|| series.clone(), |n| format!("{series} #{n}")),
            )
        })
    }

    pub fn metadata(&self) -> Metadata {
        Metadata {
            title: self.title(),
            creators: self.info.writer.iter().cloned().collect(),
            languages: self.info.language.iter().cloned().collect(),
            publisher: None,
        }
    }

    pub fn layout(&self) -> Layout {
        let pages = self.pages.iter().enumerate();
        Layout {
            text: false,
            pages: pages
                .map(|(i, p)| LayoutPage {
                    width: p.width,
                    height: p.height,
                    href: page_href(i),
                    offset: 0,
                })
                .collect(),
        }
    }

    pub fn layout_json(&self) -> String {
        use std::fmt::Write as _;
        let scan = self.layout().to_json();
        let mut extra = format!(
            r#","comic":true,"direction":"{}""#,
            if self.info.right_to_left { "rtl" } else { "ltr" }
        );
        for (key, value) in [("series", &self.info.series), ("number", &self.info.number)] {
            if let Some(value) = value {
                let _ = write!(
                    extra,
                    r#","{key}":{}"#,
                    serde_json::to_string(value).unwrap_or_default()
                );
            }
        }
        let body = scan.get(..scan.len().saturating_sub(1)).unwrap_or_default();
        format!("{body}{extra}}}")
    }

    pub fn markup_json(href: &str) -> String {
        format!(
            r#"{{"href":{},"marks":[]}}"#,
            serde_json::to_string(href).unwrap_or_default()
        )
    }
}

fn sorted(names: &[&str]) -> Result<Vec<usize>, ComicError> {
    let order = hash_map_order(names);
    let mut keys: Vec<&str> = Vec::with_capacity(order.len());
    for &i in &order {
        keys.push(names.get(i).copied().ok_or_else(ComicError::invalid)?);
    }
    let mut sorted = sort_pages(&keys).map_err(|_| ComicError::invalid())?;
    for slot in &mut sorted {
        *slot = order.get(*slot).copied().ok_or_else(ComicError::invalid)?;
    }
    Ok(sorted)
}

#[derive(Default)]
struct Pages {
    names: Vec<String>,
    sizes: std::collections::HashMap<String, (f32, f32)>,
    info: ComicInfo,
    total: u64,
}

impl Pages {
    fn visit(
        &mut self,
        name: &str,
        read: &mut ReadEntry<'_>,
        kind: Kind,
        extract: Option<&Path>,
    ) -> Result<(), ComicError> {
        if is_comic_info(name) {
            self.info = comic_info(&read()?);
        } else if is_page(name) {
            if self.sizes.len() >= MAX_PAGES {
                return Err(ComicError::refused("comic_page_limit"));
            }
            let bytes = read()?;
            self.total += u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            if self.total > MAX_COMIC_BYTES {
                return Err(ComicError::refused("comic_page_limit"));
            }
            if let Some(size) = size::size(&bytes) {
                self.keep(name, &bytes, size, kind, extract)?;
            }
        }
        Ok(())
    }

    fn keep(
        &mut self,
        name: &str,
        bytes: &[u8],
        size: (f32, f32),
        kind: Kind,
        extract: Option<&Path>,
    ) -> Result<(), ComicError> {
        if self.sizes.insert(name.to_owned(), size).is_none() {
            self.names.push(name.to_owned());
        }
        if let Some(dir) = extract.filter(|_| kind != Kind::Zip) {
            std::fs::write(dir.join(source_name(name)), bytes).map_err(|_| ComicError::invalid())?;
        }
        Ok(())
    }
}

pub fn read_archive(archive: &mut dyn Archive, extract: Option<&Path>) -> Result<ComicBook, ComicError> {
    let kind = archive.kind();
    let mut pages = Pages::default();
    let wanted = |name: &str| is_comic_info(name) || is_page(name);
    archive.each(&wanted, &mut |name, read| pages.visit(name, read, kind, extract))?;
    if pages.names.is_empty() {
        return Err(ComicError::invalid());
    }
    let names: Vec<&str> = pages.names.iter().map(String::as_str).collect();
    let order = sorted(&names)?;
    let mut pages_in_order = Vec::with_capacity(order.len());
    for i in order {
        let name = names.get(i).ok_or_else(ComicError::invalid)?;
        let &(width, height) = pages.sizes.get(*name).ok_or_else(ComicError::invalid)?;
        pages_in_order.push(ComicPage {
            name: (*name).to_owned(),
            width,
            height,
        });
    }
    Ok(ComicBook {
        kind,
        pages: pages_in_order,
        info: pages.info,
    })
}

pub fn page_bytes(archive: &mut dyn Archive, page: usize, extracted: Option<&Path>) -> Result<Vec<u8>, ComicError> {
    let kind = archive.kind();
    let kept = |name: &str| -> Option<PathBuf> {
        let path = extracted?.join(source_name(name));
        (kind != Kind::Zip && path.is_file()).then_some(path)
    };
    let mut readable: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let wanted = |name: &str| is_page(name) && kept(name).is_none();
    archive.each(&wanted, &mut |name, read| {
        if is_page(name) && (kept(name).is_some() || size::size(&read()?).is_some()) && seen.insert(name.to_owned()) {
            readable.push(name.to_owned());
        }
        Ok(())
    })?;
    let names: Vec<&str> = readable.iter().map(String::as_str).collect();
    let order = sorted(&names)?;
    let name = order
        .get(page)
        .and_then(|&i| names.get(i).copied())
        .ok_or_else(|| ComicError::refused("page_not_found"))?;
    if let Some(path) = kept(name) {
        return std::fs::read(path).map_err(|_| ComicError::invalid());
    }
    let mut bytes = None;
    archive.each(&|n| n == name, &mut |n, read| {
        if n == name {
            let picture = read()?;
            if size::size(&picture).is_some() {
                bytes = Some(picture);
            }
        }
        Ok(())
    })?;
    bytes.ok_or_else(|| ComicError::refused("page_not_found"))
}

fn reply(result: Result<Reply, HelperError>) -> Result<JobResult, ComicError> {
    match result? {
        Reply::Done { result } => Ok(result),
        Reply::Failed { code } => Err(ComicError::Refused(code)),
    }
}

pub fn read(helper: &Helper, path: &Path, extract: Option<&Path>) -> Result<ComicBook, ComicError> {
    match kind(path).ok_or_else(ComicError::invalid)? {
        Kind::Rar => {
            let job = Job::ComicRead {
                path: path.to_owned(),
                extract: extract.map(Path::to_owned),
            };
            match reply(helper.run(job))? {
                JobResult::Comic(book) => Ok(book),
                JobResult::Echo { .. }
                | JobResult::Audio(_)
                | JobResult::Films { .. }
                | JobResult::FilmSubtitles { .. }
                | JobResult::FilmWords { .. }
                | JobResult::Audiobook { .. }
                | JobResult::Cover(_)
                | JobResult::PdfOutline { .. }
                | JobResult::Portrait { .. }
                | JobResult::BookCover { .. }
                | JobResult::Limits { .. }
                | JobResult::Pdfium { .. }
                | JobResult::Pdf(_)
                | JobResult::PdfPage(_)
                | JobResult::ComicPage(_) => Err(ComicError::invalid()),
            }
        }
        kind @ (Kind::Zip | Kind::SevenZip) => read_archive(open(path, kind)?.as_mut(), extract),
    }
}

pub fn marks(helper: &Helper, path: &Path) -> Result<Vec<PageMark>, ComicError> {
    let info = match kind(path).ok_or_else(ComicError::invalid)? {
        Kind::Rar => read(helper, path, None)?.info,
        kind @ (Kind::Zip | Kind::SevenZip) => {
            let mut info = ComicInfo::default();
            open(path, kind)?.each(&is_comic_info, &mut |name, read| {
                if is_comic_info(name) {
                    info = comic_info(&read()?);
                }
                Ok(())
            })?;
            info
        }
    };
    let mark = |(page, title)| PageMark {
        title,
        parent: None,
        page: Some(page),
    };
    Ok(info.bookmarks.into_iter().map(mark).collect())
}

pub fn render(
    helper: &Helper,
    path: &Path,
    page: usize,
    width: u32,
    extracted: Option<&Path>,
    output: PathBuf,
) -> Result<DrawnPage, ComicError> {
    let page = u32::try_from(page).map_err(|_| ComicError::refused("page_not_found"))?;
    let job = Job::ComicRender {
        path: path.to_owned(),
        page,
        width,
        extracted: extracted.map(Path::to_owned),
        output,
    };
    match reply(helper.run(job))? {
        JobResult::ComicPage(drawn) => Ok(drawn),
        JobResult::Echo { .. }
        | JobResult::Audio(_)
        | JobResult::Films { .. }
        | JobResult::FilmSubtitles { .. }
        | JobResult::FilmWords { .. }
        | JobResult::Audiobook { .. }
        | JobResult::Cover(_)
        | JobResult::PdfOutline { .. }
        | JobResult::Portrait { .. }
        | JobResult::BookCover { .. }
        | JobResult::Limits { .. }
        | JobResult::Pdfium { .. }
        | JobResult::Pdf(_)
        | JobResult::PdfPage(_)
        | JobResult::Comic(_) => Err(ComicError::invalid()),
    }
}

#[cfg(test)]
mod tests {
    use crate::java::collections::string_hash;

    fn largest_bucket_in_a_big_table(names: &[String]) -> usize {
        let spread = |name: &str| {
            let h = string_hash(name).cast_unsigned();
            h ^ (h >> 16)
        };
        let mut capacity = 16usize;
        let mut keys: Vec<u32> = Vec::new();
        let mut largest = 0;
        for name in names {
            let hash = spread(name);
            keys.push(hash);
            let mask = u32::try_from(capacity - 1).unwrap_or(u32::MAX);
            let bucket = keys.iter().filter(|&&k| (k & mask) == (hash & mask));
            if capacity >= 64 {
                largest = largest.max(bucket.count());
            }
            if keys.len() > capacity * 3 / 4 {
                capacity *= 2;
            }
        }
        largest
    }

    #[test]
    fn realistic_page_names_never_make_a_hash_map_bucket_a_tree() {
        let schemes: [&dyn Fn(usize) -> String; 12] = [
            &|i| format!("{i}.jpg"),
            &|i| format!("{i:03}.jpg"),
            &|i| format!("{i:04}.png"),
            &|i| format!("page {i}.jpg"),
            &|i| format!("Page_{i:04}.jpeg"),
            &|i| format!("img{i:05}.webp"),
            &|i| format!("Comic/Issue 01/p{i:03}.jpg"),
            &|i| format!("Chapter {:02}/{:03}.png", i / 40 + 1, i % 40 + 1),
            &|i| format!("Vol.{} Ch.{} - {:02}.jpg", i / 400 + 1, i / 20 + 1, i % 20),
            &|i| format!("scan-{}-{}.png", i / 2 + 1, i % 2 + 1),
            &|i| {
                format!(
                    "Series Name - c{:03} (v{:02}) - p{i:03} [Group].jpg",
                    i / 30 + 1,
                    i / 200 + 1
                )
            },
            &|i| format!("{:x}.gif", 0x1000 + i * 7),
        ];
        for (n, scheme) in schemes.iter().enumerate() {
            let names: Vec<String> = (0..super::MAX_PAGES).map(scheme).collect();
            let largest = largest_bucket_in_a_big_table(&names);
            assert!(largest < 9, "scheme {n} puts {largest} names in one bucket");
        }
        let mut names: Vec<String> = (0..60).map(|i| format!("{i}.jpg")).collect();
        let collide = (0..9).map(|i: u32| (0..4).map(|b| if i >> b & 1 == 1 { "Aa" } else { "BB" }).collect());
        names.extend(collide.map(|stem: String| format!("{stem}.jpg")));
        assert!(largest_bucket_in_a_big_table(&names) >= 9);
    }
}
