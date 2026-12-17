//! PDFs as WordPerch reads them, `wp-pdf-text-2` (#124, #266): chapters, pages, words and drawn pages.
//!
//! The Kotlin server reads PDFs with `PDFBox` as `wp-pdf-text-1` (`content/Pdf.kt`). Rust reads them with pdfium, in
//! the helper process ([`crate::helper`]), because pdfium is C++ that reads whatever a library holds. pdfium can't
//! give `PDFBox`'s text character for character, so this is a new text version; the edition map carries a reader's
//! notes and places from a book's `-1` edition to its `-2` edition, as for any new edition of a book.
//!
//! What stays exactly as Kotlin has it, so that carrying is easy and the reader sees the same book:
//! - the chapter plan: one chapter per top-level outline entry (and the pages before the first), or groups of
//!   [`PAGES_PER_GROUP`] pages; the same hrefs (`pdf-pages-0002-0003`), so a note keeps its chapter;
//! - how a page's text becomes paragraphs (running page numbers dropped, words broken at a line's end hyphen joined,
//!   the outline title put in front of its chapter), the scan rule, the page sizes, the limits and the metadata;
//! - the layout and words JSON, byte for byte in form, under versioned names ([`LAYOUT_FILE`], [`words_file`]) so
//!   a `-1` and a `-2` edition of the same file never read each other's offsets.
//!
//! What differs is how a page's characters become lines and words ([`strip`], a port of `PDFBox`'s stripper onto
//! pdfium's characters). The helper runs that port next to pdfium and sends back each page's text; everything else
//! here is pure and runs in the server. `tests/vectors.rs` checks it on recorded pdfium output and measures how many
//! notes and places carry over from the Kotlin vectors' `-1` text.

pub mod standard;
pub mod strip;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wordperch_domain::java::float::float_to_string;
use wordperch_domain::kotlin;

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};
use crate::java::text::collapse_whitespace;
pub use strip::{PARAGRAPH, WordBox, WordLine};

/// The text version of a PDF edition read here.
pub const TEXT_VERSION: &str = "wp-pdf-text-2";
/// The text version the Kotlin server gives PDF editions; their files are `layout-1.json` and `words-<n>-1.json`.
pub const KOTLIN_TEXT_VERSION: &str = "wp-pdf-text-1";
/// The layout file of a `-2` edition, in `pages/<sha>/`, beside Kotlin's `layout-1.json`.
pub const LAYOUT_FILE: &str = "layout-2.json";
/// The most characters of reading text a PDF may have (`MAX_PDF_TEXT`).
pub const MAX_TEXT: usize = 8 * 1024 * 1024;
/// The most pages a PDF may have (`MAX_PDF_PAGES`).
pub const MAX_PAGES: usize = 5000;
/// Pages per chapter when a PDF has no outline (`PDF_PAGES_PER_GROUP`).
pub const PAGES_PER_GROUP: usize = 10;
/// The most top-level outline entries read.
pub const MAX_OUTLINE: usize = 2048;
const MAX_TITLE: usize = 200;
/// The widths, in pixels, a page is drawn at (`PDF_PAGE_WIDTHS`).
pub const PAGE_WIDTHS: [u32; 5] = [480, 720, 1080, 1440, 2160];
/// A very tall page is drawn no taller than this (`MAX_PAGE_PIXELS_HIGH`).
pub const MAX_PAGE_PIXELS_HIGH: f32 = 6480.0;

/// The words file of page `page` (from 1) of a `-2` edition, beside Kotlin's `words-<n>-1.json`.
pub fn words_file(page: usize) -> String {
    format!("words-{page}-2.json")
}

/// `Pdf.isPdf`: `%PDF-` somewhere in the first 1024 bytes.
pub fn is_pdf(head: &[u8]) -> bool {
    head[..head.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}

/// What the helper reads from a PDF with pdfium.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfSource {
    pub pages: Vec<SourcePage>,
    /// The top-level outline entries, in order, at most [`MAX_OUTLINE`].
    pub outline: Vec<OutlineEntry>,
    /// The document information's title and author, and the catalog's `/Lang`, as written.
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
}

/// One page: its crop box (not turned) and `/Rotate`, and what was read from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcePage {
    pub width: f32,
    pub height: f32,
    pub rotation: u16,
    /// The stripper's text for the page ([`strip::Stripped::text`]), when it was asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Its lines of words with their boxes, when they were asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<WordLine>>,
}

impl SourcePage {
    /// The page as it is shown: its crop box, turned when the page is rotated (`Pdf.size`).
    pub fn size(&self) -> (f32, f32) {
        if self.rotation.is_multiple_of(180) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }
}

/// A top-level outline entry: its title as written, and the page (from 0) it leads to, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineEntry {
    pub title: Option<String>,
    pub page: Option<i64>,
}

/// One planned chapter: pages `first` to `last` (from 0, inclusive) and the outline's title when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub first: usize,
    pub last: usize,
    pub title: Option<String>,
}

impl Part {
    pub fn href(&self) -> String {
        format!("pdf-pages-{:04}-{:04}", self.first + 1, self.last + 1)
    }
}

/// An outline title as `plan` keeps it: whitespace collapsed, control characters out, at most 200 UTF-16 units.
fn clean_title(title: &str) -> Option<String> {
    let cleaned: String = collapse_whitespace(title)
        .chars()
        .filter(|c| !kotlin::is_iso_control(*c))
        .collect();
    let kept = kotlin::take(&cleaned, MAX_TITLE).into_owned();
    (!kept.is_empty()).then_some(kept)
}

/// `Pdf.plan`: chapters from the top-level outline entries that lead to a page, or groups of pages.
pub fn plan(outline: &[OutlineEntry], pages: usize) -> Vec<Part> {
    let mut starts: BTreeMap<usize, Option<String>> = BTreeMap::new();
    for entry in outline.iter().take(MAX_OUTLINE) {
        let Some(index) = entry.page.and_then(|p| usize::try_from(p).ok()) else {
            continue;
        };
        if index < pages && !starts.contains_key(&index) {
            starts.insert(index, entry.title.as_deref().and_then(clean_title));
        }
    }
    let Some(&first) = starts.keys().next() else {
        return (0..pages)
            .step_by(PAGES_PER_GROUP)
            .map(|at| Part {
                first: at,
                last: (at + PAGES_PER_GROUP).min(pages) - 1,
                title: None,
            })
            .collect();
    };
    let mut parts = Vec::new();
    if first > 0 {
        parts.push(Part {
            first: 0,
            last: first - 1,
            title: None,
        });
    }
    let keys: Vec<usize> = starts.keys().copied().collect();
    for (i, start) in keys.iter().enumerate() {
        let end = keys.get(i + 1).copied().unwrap_or(pages);
        parts.push(Part {
            first: *start,
            last: end - 1,
            title: starts[start].clone(),
        });
    }
    parts
}

/// The running page number `Pdf.kt` drops: `(?i)^(page\s+)?(\d{1,5}|[ivxlcdm]{1,7})(\s+of\s+\d{1,5})?$`.
pub fn is_page_number(line: &str) -> bool {
    fn spaces(s: &str) -> (usize, &str) {
        let rest = s.trim_start_matches(crate::java::text::is_regex_space);
        (s.len() - rest.len(), rest)
    }
    fn digits(s: &str, most: usize) -> Option<&str> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (1..=most).contains(&n).then(|| &s[n..])
    }
    fn tail(s: &str) -> bool {
        if s.is_empty() {
            return true;
        }
        let (n, rest) = spaces(s);
        n > 0 && rest.get(..2).is_some_and(|of| of.eq_ignore_ascii_case("of")) && {
            let (m, rest) = spaces(&rest[2..]);
            m > 0 && digits(rest, 5) == Some("")
        }
    }
    fn number(s: &str) -> bool {
        if let Some(rest) = digits(s, 5) {
            return tail(rest);
        }
        let n = s.bytes().take_while(|b| b"ivxlcdmIVXLCDM".contains(b)).count();
        // A backtracking regex tries shorter runs of numerals too; a shorter run is followed by a numeral, which
        // `tail` never accepts, so the longest run decides.
        (1..=7).contains(&n) && tail(&s[n..])
    }
    if number(line) {
        return true;
    }
    line.get(..4).is_some_and(|page| page.eq_ignore_ascii_case("page")) && {
        let (n, rest) = spaces(&line[4..]);
        n > 0 && number(rest)
    }
}

/// Whether a line is blank once its paragraph marks are spaces.
fn blank(line: &str) -> bool {
    line.chars().all(|c| c == PARAGRAPH || kotlin::is_whitespace(c))
}

fn lone(line: Option<&String>) -> bool {
    line.is_some_and(|l| is_page_number(kotlin::trim(&l.replace(PARAGRAPH, " "))))
}

/// `Pdf.paragraphs`: one page's paragraphs from the stripper's text for it.
pub fn paragraphs(page_text: &str) -> Vec<String> {
    let mut kept: Vec<String> = page_text
        .split('\n')
        .map(|l| l.trim_end_matches('\r').to_owned())
        .collect();
    while kept.last().is_some_and(|l| blank(l)) {
        kept.pop();
    }
    if lone(kept.last()) {
        kept.pop();
    }
    while kept.first().is_some_and(|l| blank(l)) {
        kept.remove(0);
    }
    if lone(kept.first()) {
        kept.remove(0);
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut flush = |current: &mut String| {
        let cleaned = collapse_whitespace(current);
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
        current.clear();
    };
    for raw in &kept {
        for (i, piece) in raw.split(PARAGRAPH).enumerate() {
            if i > 0 {
                flush(&mut current);
            }
            let line = kotlin::trim(piece);
            if line.is_empty() {
                continue;
            }
            if current.is_empty() {
                current.push_str(line);
            } else if broken_word(&current, line) {
                current.pop();
                current.push_str(line);
            } else {
                current.push(' ');
                current.push_str(line);
            }
        }
    }
    flush(&mut current);
    out
}

/// "light-" then "house": a letter and a hyphen end the text so far, and the next line starts with a lower-case
/// letter (both checked on UTF-16 units, as Kotlin's `Char`s).
fn broken_word(text: &str, line: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    let n = units.len();
    let unit_char = |u: u16| char::from_u32(u32::from(u));
    n > 1
        && units[n - 1] == u16::from(b'-')
        && unit_char(units[n - 2]).is_some_and(kotlin::is_letter)
        && line
            .encode_utf16()
            .next()
            .and_then(unit_char)
            .is_some_and(char::is_lowercase)
}

/// Kotlin's `String.equals(other, ignoreCase = true)` on UTF-16 units.
fn equals_ignore_case(a: &[u16], b: &[u16]) -> bool {
    use crate::java::chars::{to_lower, to_upper};
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            let (x, y) = (u32::from(*x), u32::from(*y));
            x == y || to_upper(x) == to_upper(y) || to_lower(x) == to_lower(y)
        })
}

fn starts_with_ignore_case(text: &[u16], prefix: &[u16]) -> bool {
    text.len() >= prefix.len() && equals_ignore_case(&text[..prefix.len()], prefix)
}

/// `Pdf.withTitle`: the chapter's paragraphs with its outline title first, unless the page begins with it, and how
/// many paragraphs that put in front.
fn with_title(blocks: Vec<String>, title: Option<&str>) -> (Vec<String>, usize) {
    let Some(title) = title else {
        return (blocks, 0);
    };
    let Some(first) = blocks.first() else {
        return (vec![title.to_owned()], 1);
    };
    let first_units: Vec<u16> = first.encode_utf16().collect();
    let title_units: Vec<u16> = title.encode_utf16().collect();
    let mut with_space = title_units.clone();
    with_space.push(u16::from(b' '));
    if equals_ignore_case(&first_units, &title_units) {
        (blocks, 0)
    } else if starts_with_ignore_case(&first_units, &with_space) {
        let head = kotlin::from_units(&first_units[..title_units.len()]);
        let rest = kotlin::from_units(&first_units[title_units.len() + 1..]);
        let mut out = vec![head, rest];
        out.extend(blocks.into_iter().skip(1));
        (out, 1)
    } else {
        let mut out = vec![title.to_owned()];
        out.extend(blocks);
        (out, 1)
    }
}

/// One chapter's text, where each of its pages starts in it, and where each page's own words start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub text: String,
    pub starts: Vec<usize>,
    pub words: Vec<usize>,
}

/// `Pdf.chapter`, from the stripper's text of each of the part's pages.
pub fn chapter<'a>(pages: impl IntoIterator<Item = &'a str>, title: Option<&str>) -> Chapter {
    let mut raw: Vec<String> = Vec::new();
    let mut first_block = Vec::new();
    for page in pages {
        first_block.push(raw.len());
        raw.extend(paragraphs(page));
    }
    let raw_first_starts_with_title = match (raw.first(), title) {
        (Some(first), Some(title)) => starts_with_ignore_case(
            &first.encode_utf16().collect::<Vec<_>>(),
            &title.encode_utf16().collect::<Vec<_>>(),
        ),
        (Some(_), None) => true,
        (None, _) => false,
    };
    let (blocks, added) = with_title(raw, title);
    let text = blocks.join("\n\n");
    let length = kotlin::utf16_len(&text);
    let mut offsets = vec![0usize];
    for block in &blocks {
        offsets.push(offsets.last().copied().unwrap_or(0) + kotlin::utf16_len(block) + 2);
    }
    let at = |index: usize| if index < blocks.len() { offsets[index] } else { length };
    let starts = first_block
        .iter()
        .enumerate()
        .map(|(i, block)| at(if i == 0 { 0 } else { block + added }))
        .collect();
    // A title the page doesn't print isn't among its words; one it begins with is.
    let inserted = added == 1 && !raw_first_starts_with_title;
    let words = first_block
        .iter()
        .enumerate()
        .map(|(i, block)| at(if i == 0 { usize::from(inserted) } else { block + added }))
        .collect();
    Chapter { text, starts, words }
}

/// Why a PDF can't be read, as the reader is told (`ReaderFailure` codes).
#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    /// `invalid_pdf`, `unsupported_pdf_encryption`, `pdf_text_limit` or `page_not_found`.
    #[error("{0}")]
    Refused(String),
    /// The helper gave no answer: a crash, a timeout, too much output.
    #[error(transparent)]
    Helper(#[from] HelperError),
}

impl PdfError {
    fn refused(code: &str) -> Self {
        Self::Refused(code.to_owned())
    }

    /// The reader's failure code: a helper that gave no answer read no PDF.
    pub fn code(&self) -> &str {
        match self {
            Self::Refused(code) => code,
            Self::Helper(_) => "invalid_pdf",
        }
    }
}

/// One page as printed: its size in points and where its text begins in the reading text (`PdfPage`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPage {
    pub width: f32,
    pub height: f32,
    pub href: String,
    pub offset: usize,
}

/// A PDF's pages for reading in their original layout (`PdfLayout`). `text` is false for a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub text: bool,
    pub pages: Vec<LayoutPage>,
}

impl Layout {
    /// The layout file's JSON, as kotlinx writes `PdfLayout` (floats as JDK 17 writes them, defaults left out).
    pub fn to_json(&self) -> String {
        let widths: Vec<String> = PAGE_WIDTHS.iter().map(u32::to_string).collect();
        let pages: Vec<String> = self
            .pages
            .iter()
            .map(|p| {
                format!(
                    r#"{{"width":{},"height":{},"href":{},"offset":{}}}"#,
                    float_to_string(p.width),
                    float_to_string(p.height),
                    json_string(&p.href),
                    p.offset
                )
            })
            .collect();
        format!(
            r#"{{"text":{},"widths":[{}],"pages":[{}]}}"#,
            self.text,
            widths.join(","),
            pages.join(",")
        )
    }

    /// What a reading copy's pages are for the reader (`layoutName`).
    pub fn name(&self) -> &'static str {
        if self.text { "pdf" } else { "pdf-scan" }
    }
}

fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// A PDF's document metadata (`PublicationMetadata`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

impl Metadata {
    fn read(source: &PdfSource) -> Self {
        fn field(value: Option<&String>) -> Option<String> {
            let cleaned = collapse_whitespace(value?);
            let length = kotlin::utf16_len(&cleaned);
            ((1..=256).contains(&length) && !cleaned.chars().any(kotlin::is_iso_control)).then_some(cleaned)
        }
        Self {
            title: field(source.title.as_ref()),
            creators: field(source.author.as_ref()).into_iter().collect(),
            languages: field(source.language.as_ref()).into_iter().collect(),
            publisher: None,
        }
    }

    /// `edition_metadata.fields` as Kotlin stores it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// One chapter of reading text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub href: String,
    pub text: String,
}

/// A PDF read as WordPerch's reading model: its chapters in spine order, its pages, its metadata, and each
/// outline chapter's title for its heading.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfBook {
    pub resources: Vec<Resource>,
    pub layout: Layout,
    pub metadata: Metadata,
    pub headings: Vec<(String, String)>,
}

impl PdfBook {
    /// `Pdf.markup`: an outline chapter's heading is its title, which its text begins with. Other chapters, and
    /// every page of a scan, have no markup.
    pub fn markup_json(&self, href: &str) -> String {
        let marks = self
            .headings
            .iter()
            .find(|(h, _)| h == href)
            .map_or_else(String::new, |(_, title)| {
                format!(
                    r#"{{"start":0,"end":{},"kind":"heading","level":1}}"#,
                    kotlin::utf16_len(title)
                )
            });
        format!(r#"{{"href":{},"marks":[{marks}]}}"#, json_string(href))
    }
}

/// `count(Char::isLetter)`: letters in the BMP (half a surrogate pair is no letter).
fn letters(text: &str) -> i64 {
    let count = text
        .chars()
        .filter(|c| c.len_utf16() == 1 && kotlin::is_letter(*c))
        .count();
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// `Pdf.extract`: the reading text and pages of a PDF from the text of every page.
pub fn build(source: &PdfSource) -> Result<PdfBook, PdfError> {
    let count = source.pages.len();
    if count == 0 {
        return Err(PdfError::refused("invalid_pdf"));
    }
    if count > MAX_PAGES {
        return Err(PdfError::refused("pdf_text_limit"));
    }
    let sizes: Vec<(f32, f32)> = source.pages.iter().map(SourcePage::size).collect();
    let parts = plan(&source.outline, count);
    let (mut total, mut letter_count) = (0usize, 0i64);
    let mut resources = Vec::new();
    let mut pages = Vec::new();
    let mut headings = Vec::new();
    for part in &parts {
        let texts = (part.first..=part.last).map(|p| source.pages[p].text.as_deref().unwrap_or(""));
        let chapter = chapter(texts, part.title.as_deref());
        total += kotlin::utf16_len(&chapter.text);
        if total > MAX_TEXT {
            return Err(PdfError::refused("pdf_text_limit"));
        }
        letter_count += letters(&chapter.text) - part.title.as_deref().map_or(0, letters);
        let href = part.href();
        for (i, start) in chapter.starts.iter().enumerate() {
            let (width, height) = sizes[part.first + i];
            pages.push(LayoutPage {
                width,
                height,
                href: href.clone(),
                offset: *start,
            });
        }
        if let Some(title) = &part.title {
            headings.push((href.clone(), title.clone()));
        }
        resources.push(Resource {
            href,
            text: chapter.text,
        });
    }
    let metadata = Metadata::read(source);
    // Outline titles alone are not text to read: a scan with bookmarks still has nothing on its pages.
    if letter_count < 32.max(4 * i64::try_from(count).unwrap_or(i64::MAX)) {
        let pages = sizes
            .iter()
            .enumerate()
            .map(|(i, (width, height))| LayoutPage {
                width: *width,
                height: *height,
                href: format!("pdf-page-{:04}", i + 1),
                offset: 0,
            })
            .collect::<Vec<_>>();
        let resources = pages
            .iter()
            .map(|p| Resource {
                href: p.href.clone(),
                text: String::new(),
            })
            .collect();
        return Ok(PdfBook {
            resources,
            layout: Layout { text: false, pages },
            metadata,
            headings: Vec::new(),
        });
    }
    Ok(PdfBook {
        resources,
        layout: Layout { text: true, pages },
        metadata,
        headings,
    })
}

/// A word on a page as printed (`PdfWord`): the stretch of its chapter's text it is, and its box as fractions of the
/// page from the top left.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfWord {
    pub start: usize,
    pub end: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
}

/// The words on one page of a text PDF, in reading order, all in chapter `href` (`PdfWords`).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfWords {
    pub href: String,
    pub words: Vec<PdfWord>,
}

impl PdfWords {
    /// The words file's JSON, as kotlinx writes `PdfWords`.
    pub fn to_json(&self) -> String {
        let words: Vec<String> = self
            .words
            .iter()
            .map(|w| {
                format!(
                    r#"{{"start":{},"end":{},"x":{},"y":{},"w":{},"h":{},"text":{}}}"#,
                    w.start,
                    w.end,
                    float_to_string(w.x),
                    float_to_string(w.y),
                    float_to_string(w.w),
                    float_to_string(w.h),
                    json_string(&w.text)
                )
            })
            .collect();
        format!(
            r#"{{"href":{},"words":[{}]}}"#,
            json_string(&self.href),
            words.join(",")
        )
    }
}

/// `Pdf.round`: clamped to 0..1, then cut to four decimals.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Kotlin's Float.toInt(), which truncates toward zero, and back"
)]
fn round(value: f32) -> f32 {
    ((value.clamp(0.0, 1.0) * 10000.0) as i32) as f32 / 10000.0
}

/// `indexOf` in UTF-16 units from `from`.
fn index_of(text: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(text.len()));
    }
    text.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// `Pdf.pageWords`: a page's printed words found in its chapter's text in reading order, a short way ahead of the
/// last one each time, so a running header the text left out is skipped.
pub fn page_words(page: &SourcePage, lines: &[WordLine], text: &str, from: usize) -> Vec<PdfWord> {
    let (page_w, page_h) = page.size();
    if page_w <= 0.0 || page_h <= 0.0 {
        return Vec::new();
    }
    let mut lines: Vec<&WordLine> = lines.iter().collect();
    let lone = |line: Option<&&WordLine>| line.is_some_and(|l| is_page_number(kotlin::trim(&l.text)));
    if lone(lines.last()) {
        lines.pop();
    }
    if lone(lines.first()) {
        lines.remove(0);
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut found = Vec::new();
    let mut cursor = from;
    for word in lines.iter().flat_map(|l| &l.words) {
        let token = collapse_whitespace(&word.text);
        if token.is_empty() {
            continue;
        }
        let trimmed = token.trim_end_matches('-');
        let candidates: Vec<&str> = if trimmed == token {
            vec![&token]
        } else {
            vec![&token, trimmed]
        };
        let matched = candidates.into_iter().filter(|t| !t.is_empty()).find_map(|t| {
            let needle: Vec<u16> = t.encode_utf16().collect();
            index_of(&units, &needle, cursor)
                .filter(|at| at - cursor <= 64)
                .map(|at| (at, at + needle.len()))
        });
        let Some((start, end)) = matched else {
            continue;
        };
        cursor = end;
        let top = word.base - word.size * 0.8;
        let bottom = word.base + word.size * 0.22;
        found.push(PdfWord {
            start,
            end,
            x: round(word.left / page_w),
            y: round(top / page_h),
            w: round((word.right - word.left) / page_w),
            h: round((bottom - top) / page_h),
            text: kotlin::from_units(&units[start..end]),
        });
    }
    found
}

/// `Pdf.words`: the words on every page of the chapter page `page` (from 0) is in, by page, from a source that
/// has the text and lines of those pages ([`Job::PdfWords`]).
pub fn words(source: &PdfSource, page: usize) -> Result<BTreeMap<usize, PdfWords>, PdfError> {
    if page >= source.pages.len() {
        return Err(PdfError::refused("page_not_found"));
    }
    let parts = plan(&source.outline, source.pages.len());
    let part = parts
        .iter()
        .find(|p| (p.first..=p.last).contains(&page))
        .ok_or_else(|| PdfError::refused("page_not_found"))?;
    let texts = (part.first..=part.last).map(|p| source.pages[p].text.as_deref().unwrap_or(""));
    let chapter = chapter(texts, part.title.as_deref());
    let href = part.href();
    Ok((part.first..=part.last)
        .map(|at| {
            let source_page = &source.pages[at];
            let lines = source_page.lines.as_deref().unwrap_or(&[]);
            let words = page_words(source_page, lines, &chapter.text, chapter.words[at - part.first]);
            (
                at,
                PdfWords {
                    href: href.clone(),
                    words,
                },
            )
        })
        .collect())
}

/// A drawn page as the helper wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawnPage {
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// The pixel size a page is drawn at for `width` (`Pdf.render` with `PDFRenderer.renderImage`): scaled to the
/// width, no taller than [`MAX_PAGE_PIXELS_HIGH`], at least one pixel each way.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "PDFBox's (int) Math.max(Math.floor(points * scale), 1)"
)]
pub fn drawn_size(page: &SourcePage, width: u32) -> Option<(u32, u32)> {
    let (w, h) = page.size();
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let scale = (width as f32 / w).min(MAX_PAGE_PIXELS_HIGH / h);
    let px = |points: f32| f64::from(points * scale).floor().max(1.0) as u32;
    let (box_w, box_h) = (px(page.width), px(page.height));
    Some(if page.rotation.is_multiple_of(180) {
        (box_w, box_h)
    } else {
        (box_h, box_w)
    })
}

fn reply(result: Result<Reply, HelperError>) -> Result<JobResult, PdfError> {
    match result? {
        Reply::Done { result } => Ok(result),
        Reply::Failed { code } => Err(PdfError::Refused(code)),
    }
}

fn unexpected() -> PdfError {
    PdfError::refused("invalid_pdf")
}

/// Reads a PDF through the helper: what preparing it stores (`Pdf.read`).
pub fn read(helper: &Helper, path: &Path) -> Result<PdfBook, PdfError> {
    match reply(helper.run(Job::PdfRead { path: path.to_owned() }))? {
        JobResult::Pdf(source) => build(&source),
        _ => Err(unexpected()),
    }
}

/// The words on every page of the chapter page `page` (from 0) is in (`Pdf.words`).
pub fn read_words(helper: &Helper, path: &Path, page: usize) -> Result<BTreeMap<usize, PdfWords>, PdfError> {
    let page_index = u32::try_from(page).map_err(|_| PdfError::refused("page_not_found"))?;
    match reply(helper.run(Job::PdfWords {
        path: path.to_owned(),
        page: page_index,
    }))? {
        JobResult::Pdf(source) => words(&source, page),
        _ => Err(unexpected()),
    }
}

/// Draws page `page` (from 0) `width` pixels wide into `output` (`Pdf.render`): a PNG for a text PDF, a JPEG at
/// quality 0.85 for a scan.
pub fn render(
    helper: &Helper,
    path: &Path,
    page: usize,
    width: u32,
    text: bool,
    output: PathBuf,
) -> Result<DrawnPage, PdfError> {
    let page = u32::try_from(page).map_err(|_| PdfError::refused("page_not_found"))?;
    match reply(helper.run(Job::PdfRender {
        path: path.to_owned(),
        page,
        width,
        text,
        output,
    }))? {
        JobResult::PdfPage(drawn) => Ok(drawn),
        _ => Err(unexpected()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_page_numbers_are_recognised() {
        for yes in ["12", "page 3", "Page 4 of 10", "xiv", "IV", "PAGE  vii", "3 OF 9"] {
            assert!(is_page_number(yes), "{yes}");
        }
        for no in ["", "page", "123456", "12a", "chapter 1", "ivxlcdmi", "3 of", "page3"] {
            assert!(!is_page_number(no), "{no}");
        }
    }

    #[test]
    fn a_line_end_hyphen_joins_a_broken_word_and_page_numbers_drop() {
        let page = "2\nThe light-\nhouse stood\u{2029}\nNext one\u{2029}\n7\n";
        assert_eq!(paragraphs(page), ["The lighthouse stood", "Next one"]);
    }

    #[test]
    fn the_plan_follows_the_outline_or_groups_pages() {
        let outline = [
            OutlineEntry {
                title: Some(" The  Keeper ".into()),
                page: Some(1),
            },
            OutlineEntry {
                title: Some("Again".into()),
                page: Some(1),
            },
            OutlineEntry {
                title: None,
                page: Some(3),
            },
            OutlineEntry {
                title: Some("Nowhere".into()),
                page: Some(40),
            },
        ];
        let parts = plan(&outline, 5);
        let hrefs: Vec<String> = parts.iter().map(Part::href).collect();
        assert_eq!(
            hrefs,
            ["pdf-pages-0001-0001", "pdf-pages-0002-0003", "pdf-pages-0004-0005"]
        );
        assert_eq!(parts[1].title.as_deref(), Some("The Keeper"));
        assert_eq!(
            plan(&[], 23).iter().map(Part::href).collect::<Vec<_>>(),
            ["pdf-pages-0001-0010", "pdf-pages-0011-0020", "pdf-pages-0021-0023"]
        );
    }

    #[test]
    fn a_title_the_page_begins_with_is_split_off() {
        let chapter = chapter(["The Keeper Mara wound the clock.\u{2029}\n"], Some("The Keeper"));
        assert_eq!(chapter.text, "The Keeper\n\nMara wound the clock.");
        assert_eq!((chapter.starts, chapter.words), (vec![0], vec![0]));
        let inserted = chapter_of("Mara wound the clock.\u{2029}\n", "The Keeper");
        assert_eq!(inserted.text, "The Keeper\n\nMara wound the clock.");
        assert_eq!((inserted.starts, inserted.words), (vec![0], vec![12]));
    }

    fn chapter_of(page: &str, title: &str) -> Chapter {
        chapter([page], Some(title))
    }

    #[test]
    fn words_round_down_to_four_decimals() {
        assert_eq!(round(0.117_65), 0.1176);
        assert_eq!(round(1.5), 1.0);
        assert_eq!(round(-0.2), 0.0);
    }
}
