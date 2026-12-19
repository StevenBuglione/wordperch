use serde::Serialize;

use wordperch_core::java::float::float_to_string;
use wordperch_core::utf16;

use super::{MAX_PAGES, MAX_TEXT, PAGE_WIDTHS, PdfError, PdfSource, SourcePage, chapter, json_string, plan};
use crate::java::text::collapse_whitespace;

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPage {
    pub width: f32,
    pub height: f32,
    pub href: String,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub text: bool,
    pub pages: Vec<LayoutPage>,
}

impl Layout {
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

    pub fn name(&self) -> &'static str {
        if self.text { "pdf" } else { "pdf-scan" }
    }
}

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
            let length = utf16::utf16_len(&cleaned);
            ((1..=256).contains(&length) && !cleaned.chars().any(utf16::is_iso_control)).then_some(cleaned)
        }
        Self {
            title: field(source.title.as_ref()),
            creators: field(source.author.as_ref()).into_iter().collect(),
            languages: field(source.language.as_ref()).into_iter().collect(),
            publisher: None,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub href: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfBook {
    pub resources: Vec<Resource>,
    pub layout: Layout,
    pub metadata: Metadata,
    pub headings: Vec<(String, String)>,
}

impl PdfBook {
    pub fn markup_json(&self, href: &str) -> String {
        let marks = self
            .headings
            .iter()
            .find(|(h, _)| h == href)
            .map_or_else(String::new, |(_, title)| {
                format!(
                    r#"{{"start":0,"end":{},"kind":"heading","level":1}}"#,
                    utf16::utf16_len(title)
                )
            });
        format!(r#"{{"href":{},"marks":[{marks}]}}"#, json_string(href))
    }
}

fn letters(text: &str) -> i64 {
    let count = text
        .chars()
        .filter(|c| c.len_utf16() == 1 && utf16::is_letter(*c))
        .count();
    i64::try_from(count).unwrap_or(i64::MAX)
}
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
        let Some(part_pages) = source.pages.get(part.first..=part.last) else {
            return Err(PdfError::refused("invalid_pdf"));
        };
        let texts = part_pages.iter().map(|p| p.text.as_deref().unwrap_or(""));
        let chapter = chapter(texts, part.title.as_deref());
        total += utf16::utf16_len(&chapter.text);
        if total > MAX_TEXT {
            return Err(PdfError::refused("pdf_text_limit"));
        }
        letter_count += letters(&chapter.text) - part.title.as_deref().map_or(0, letters);
        let href = part.href();
        for (&(width, height), start) in sizes.iter().skip(part.first).zip(&chapter.starts) {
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
