mod book;
mod paragraphs;
pub mod standard;
pub mod strip;
mod words;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wordperch_core::utf16;

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};
use crate::java::text::collapse_whitespace;
pub use book::{Layout, LayoutPage, Metadata, PdfBook, Resource, build};
pub use paragraphs::{Chapter, chapter, is_page_number, paragraphs};
pub use strip::{PARAGRAPH, WordBox, WordLine};
pub use words::{PdfWord, PdfWords, page_words, words};

pub const TEXT_VERSION: &str = "wp-pdf-text-2";
pub const PDFBOX_TEXT_VERSION: &str = "wp-pdf-text-1";
pub const LAYOUT_FILE: &str = "layout-2.json";
pub const MAX_TEXT: usize = 8 * 1024 * 1024;
pub const MAX_PAGES: usize = 5000;
pub const PAGES_PER_GROUP: usize = 10;
pub const MAX_OUTLINE: usize = 2048;
const MAX_TITLE: usize = 200;
pub const PAGE_WIDTHS: [u32; 5] = [480, 720, 1080, 1440, 2160];
pub const MAX_PAGE_PIXELS_HIGH: f32 = 6480.0;

pub fn words_file(page: usize) -> String {
    format!("words-{page}-2.json")
}

pub fn is_pdf(head: &[u8]) -> bool {
    head[..head.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfSource {
    pub pages: Vec<SourcePage>,
    pub outline: Vec<OutlineEntry>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcePage {
    pub width: f32,
    pub height: f32,
    pub rotation: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<WordLine>>,
}

impl SourcePage {
    pub fn size(&self) -> (f32, f32) {
        if self.rotation.is_multiple_of(180) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineEntry {
    pub title: Option<String>,
    pub page: Option<i64>,
}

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

fn clean_title(title: &str) -> Option<String> {
    let cleaned: String = collapse_whitespace(title)
        .chars()
        .filter(|c| !utf16::is_iso_control(*c))
        .collect();
    let kept = utf16::take(&cleaned, MAX_TITLE).into_owned();
    (!kept.is_empty()).then_some(kept)
}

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

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Helper(#[from] HelperError),
}

impl PdfError {
    fn refused(code: &str) -> Self {
        Self::Refused(code.to_owned())
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Refused(code) => code,
            Self::Helper(_) => "invalid_pdf",
        }
    }
}
fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawnPage {
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}
#[expect(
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

pub fn read(helper: &Helper, path: &Path) -> Result<PdfBook, PdfError> {
    match reply(helper.run(Job::PdfRead { path: path.to_owned() }))? {
        JobResult::Pdf(source) => build(&source),
        _ => Err(unexpected()),
    }
}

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
}
