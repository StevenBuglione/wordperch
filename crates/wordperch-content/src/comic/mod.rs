//! Comics and manga (CBZ, CB7, CBR) as the Kotlin server's `Comic` reads them (#125, ported in #266): the pages
//! are the archive's pictures that `ImageIO` can size, in Kotlin's natural name order, each a section with no text;
//! `ComicInfo.xml` gives the title, writer, language, series, number and reading direction.
//!
//! ZIP and 7z archives are read here ([`archive`]); RAR is read by unRAR, which only the content helper runs
//! (`wordperch-content-helper`), so [`read`] hands a CBR to it, and [`render`] hands every page it draws to it.
//! A picture's size is read from its header as `ImageIO` reads it ([`size`]), which decides what a page is.
//!
//! Since `COMIC_PAGES_VERSION` 2 the picture drawn for a page is exactly the one the layout lists, in Kotlin and
//! here ([`page_bytes`]); the drawn JPEG itself is a cache and its bytes differ from Java's.

mod archive;
mod info;
pub mod size;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use archive::{Archive, ReadEntry, Visit, bounded, open};
pub use info::{ComicInfo, comic_info};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};
use crate::java::chars::compare_to_ignore_case;
use crate::java::collections::hash_map_order;
use crate::order::sort_pages;
use crate::pdf::{DrawnPage, Layout, LayoutPage, MAX_PAGE_PIXELS_HIGH, Metadata, Resource};

/// The text version of a comic's reading copy: it has pages and no text.
pub const TEXT_VERSION: &str = "wp-comic-1";
/// The version of a comic's drawn pages: 2 since each is the picture its layout lists (#266).
pub const PAGES_VERSION: u32 = 2;
/// The most pages a comic may have.
pub const MAX_PAGES: usize = 2000;
/// The most bytes one file of a comic may have.
pub const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;
/// The most bytes a comic's pages may have together.
pub const MAX_COMIC_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// A page this many pixels or larger is refused rather than drawn.
pub const MAX_PAGE_PIXELS: i64 = 120_000_000;

/// The archive a comic is (`Comic.Kind`).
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
    /// The Kotlin enum constant's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::SevenZip => "SEVEN_ZIP",
            Self::Rar => "RAR",
        }
    }
}

/// Why a comic isn't read or a page isn't drawn, as the reader is told (`ReaderFailure` codes).
#[derive(Debug, thiserror::Error)]
pub enum ComicError {
    /// `invalid_comic`, `comic_page_limit`, `unsupported_comic_archive` or `page_not_found`.
    #[error("{0}")]
    Refused(String),
    /// The helper gave no answer: a crash, a timeout, too much output.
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

    /// The reader's failure code: a helper that gave no answer read no comic.
    pub fn code(&self) -> &str {
        match self {
            Self::Refused(code) => code,
            Self::Helper(_) => "invalid_comic",
        }
    }
}

/// `comic-page-0001` for page 0.
pub fn page_href(page: usize) -> String {
    format!("comic-page-{:04}", page + 1)
}

/// `comicSourceName`: where an extracted page of a 7z or RAR comic is kept, by its name in the archive.
pub fn source_name(entry: &str) -> String {
    crate::blocks::hex(&Sha256::digest(entry.as_bytes())[..16])
}

/// `Comic.isPage`: a picture's name (`(?i).+\.(jpe?g|png|gif|webp|bmp)` on the base name, which no line end is
/// part of), not hidden and not in `__MACOSX`.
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

/// The size `Comic.render` draws a picture of `w` × `h` pixels at most `width` wide: no wider than it is, no
/// taller than [`MAX_PAGE_PIXELS_HIGH`], at least a pixel each way. From [`MAX_PAGE_PIXELS`] pixels it is
/// `comic_page_limit`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Kotlin's Float arithmetic on Ints and Float.toInt()"
)]
pub fn drawn_size(w: i32, h: i32, width: u32) -> Result<(u32, u32), ComicError> {
    if i64::from(w) * i64::from(h) > MAX_PAGE_PIXELS {
        return Err(ComicError::refused("comic_page_limit"));
    }
    let scale = 1f32.min(width as f32 / w as f32).min(MAX_PAGE_PIXELS_HIGH / h as f32);
    let side = |pixels: i32| ((pixels as f32 * scale) as i32).max(1) as u32;
    Ok((side(w), side(h)))
}

/// The base name is `ComicInfo.xml` in any case (`equals(ignoreCase = true)`).
fn is_comic_info(name: &str) -> bool {
    let base: Vec<u16> = name.rsplit('/').next().unwrap_or(name).encode_utf16().collect();
    let target: Vec<u16> = "ComicInfo.xml".encode_utf16().collect();
    base.len() == target.len() && compare_to_ignore_case(&base, &target) == 0
}

/// `Comic.kind`: the archive a file is by its first bytes; a ZIP is a comic when it is no EPUB and has a picture.
pub fn kind(path: &Path) -> Option<Kind> {
    let mut head = [0u8; 8];
    let read = std::fs::File::open(path)
        .and_then(|mut f| read_head(&mut f, &mut head))
        .ok()?;
    let head = &head[..read];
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
        match file.read(&mut head[filled..])? {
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
    // An entry that can't be read is an exception, which makes the file no comic.
    let epub = if names.contains(&"META-INF/container.xml") {
        true
    } else if let Some(entry) = zip.entry("mimetype") {
        let Ok(bytes) = zip.read(&entry, 64) else {
            return false;
        };
        wordperch_domain::kotlin::trim(&crate::java::text::decode_utf8(&bytes)) == "application/epub+zip"
    } else {
        false
    };
    !epub && names.iter().any(|n| is_page(n))
}

/// One page: the picture's name in the archive and its size from its header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComicPage {
    pub name: String,
    pub width: f32,
    pub height: f32,
}

/// A comic read as WordPerch's reading model (`ComicBook`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComicBook {
    /// The archive (`archive` on the helper's pipe, whose replies are tagged `kind`).
    #[serde(rename = "archive")]
    pub kind: Kind,
    pub pages: Vec<ComicPage>,
    pub info: ComicInfo,
}

impl ComicBook {
    /// Each page a section with no text.
    pub fn resources(&self) -> Vec<Resource> {
        (0..self.pages.len())
            .map(|i| Resource {
                href: page_href(i),
                text: String::new(),
            })
            .collect()
    }

    /// The title, else `series #number`, else the series.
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

    /// The pages as a scan's layout.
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

    /// The layout file's JSON as kotlinx writes `PdfLayout` for a comic: a scan's, then its direction and, when
    /// known, its series and number.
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
        format!("{}{extra}}}", &scan[..scan.len() - 1])
    }

    /// `ChapterMarkup` of a page: a comic has no marks.
    pub fn markup_json(href: &str) -> String {
        format!(
            r#"{{"href":{},"marks":[]}}"#,
            serde_json::to_string(href).unwrap_or_default()
        )
    }
}

/// A `HashMap<String, _>`'s keys sorted in natural order (`keys.sortedWith(naturalOrder)`), `names` being the keys
/// in the order they were first put.
fn sorted(names: &[&str]) -> Result<Vec<usize>, ComicError> {
    let order = hash_map_order(names);
    let keys: Vec<&str> = order.iter().map(|&i| names[i]).collect();
    let sorted = sort_pages(&keys).map_err(|_| ComicError::invalid())?;
    Ok(sorted.into_iter().map(|i| order[i]).collect())
}

/// What `Comic.read` collects as it visits the archive.
#[derive(Default)]
struct Pages {
    /// Readable pages by name, in the order their names were first put.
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
            self.total += bytes.len() as u64;
            if self.total > MAX_COMIC_BYTES {
                return Err(ComicError::refused("comic_page_limit"));
            }
            // A picture that can't be read is left out rather than refusing the whole issue.
            if let Some(size) = size::size(&bytes) {
                if self.sizes.insert(name.to_owned(), size).is_none() {
                    self.names.push(name.to_owned());
                }
                if let Some(dir) = extract.filter(|_| kind != Kind::Zip) {
                    std::fs::write(dir.join(source_name(name)), &bytes).map_err(|_| ComicError::invalid())?;
                }
            }
        }
        Ok(())
    }
}

/// `Comic.read` over an open archive: the pages and what ComicInfo.xml says. A 7z or RAR comic's pages are also
/// written to `extract`, when given, for [`page_bytes`] to find.
pub fn read_archive(archive: &mut dyn Archive, extract: Option<&Path>) -> Result<ComicBook, ComicError> {
    let kind = archive.kind();
    let mut pages = Pages::default();
    let wanted = |name: &str| is_comic_info(name) || is_page(name);
    archive.each(&wanted, &mut |name, read| pages.visit(name, read, kind, extract))?;
    if pages.names.is_empty() {
        return Err(ComicError::invalid());
    }
    let names: Vec<&str> = pages.names.iter().map(String::as_str).collect();
    let pages_in_order = sorted(&names)?
        .into_iter()
        .map(|i| {
            let (width, height) = pages.sizes[names[i]];
            ComicPage {
                name: names[i].to_owned(),
                width,
                height,
            }
        })
        .collect();
    Ok(ComicBook {
        kind,
        pages: pages_in_order,
        info: pages.info,
    })
}

/// The picture of page `page` (from 0) as [`read_archive`] counts the pages: those whose size can be read, in
/// natural order, each the last entry with its name whose size can be read (`Comic.pageBytes`). A 7z or RAR page
/// already extracted to `extracted` is read from there.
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
        .map(|&i| names[i])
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

/// Reads a comic (`Comic.read`): a ZIP or 7z one here, a RAR one through the helper. Pages of a 7z or RAR comic
/// are also written to `extract`, a directory, when given.
pub fn read(helper: &Helper, path: &Path, extract: Option<&Path>) -> Result<ComicBook, ComicError> {
    match kind(path).ok_or_else(ComicError::invalid)? {
        Kind::Rar => {
            let job = Job::ComicRead {
                path: path.to_owned(),
                extract: extract.map(Path::to_owned),
            };
            match reply(helper.run(job))? {
                JobResult::Comic(book) => Ok(book),
                _ => Err(ComicError::invalid()),
            }
        }
        kind => read_archive(open(path, kind)?.as_mut(), extract),
    }
}

/// Draws page `page` (from 0) at most `width` pixels wide into `output`, as a JPEG at quality 0.88, through the
/// helper (`Comic.render`).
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
        _ => Err(ComicError::invalid()),
    }
}

#[cfg(test)]
mod tests {
    use crate::java::collections::string_hash;

    /// The most keys any bucket of a default `HashMap<String, _>` holds while its table has 64 or more buckets, as
    /// `names` are put in: at nine, `putVal` makes that bucket a tree, whose order `hash_map_order` doesn't model.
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
            let bucket = keys
                .iter()
                .filter(|&&k| (k as usize & (capacity - 1)) == (hash as usize & (capacity - 1)));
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
        // It takes names chosen to collide: "Aa" and "BB" hash alike, and so does every string made of them.
        let mut names: Vec<String> = (0..60).map(|i| format!("{i}.jpg")).collect();
        let collide = (0..9).map(|i: u32| (0..4).map(|b| if i >> b & 1 == 1 { "Aa" } else { "BB" }).collect());
        names.extend(collide.map(|stem: String| format!("{stem}.jpg")));
        assert!(largest_bucket_in_a_big_table(&names) >= 9);
    }
}
