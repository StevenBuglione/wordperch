use std::collections::BTreeMap;

use wordperch_core::java::float::float_to_string;
use wordperch_core::numeric::{Approx, Saturate};
use wordperch_core::utf16;

use super::{PdfError, PdfSource, SourcePage, WordLine, chapter, is_page_number, json_string, plan};
use crate::java::text::collapse_whitespace;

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

#[derive(Debug, Clone, PartialEq)]
pub struct PdfWords {
    pub href: String,
    pub words: Vec<PdfWord>,
}

impl PdfWords {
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

fn round(value: f32) -> f32 {
    Approx::<f32>::approx(Saturate::<i32>::saturate(value.clamp(0.0, 1.0) * 10000.0)) / 10000.0
}

fn index_of(text: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(text.len()));
    }
    text.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

pub fn page_words(page: &SourcePage, lines: &[WordLine], text: &str, from: usize) -> Vec<PdfWord> {
    let (page_w, page_h) = page.size();
    if page_w <= 0.0 || page_h <= 0.0 {
        return Vec::new();
    }
    let mut lines: Vec<&WordLine> = lines.iter().collect();
    let lone = |line: Option<&&WordLine>| line.is_some_and(|l| is_page_number(utf16::trim(&l.text)));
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
        let Some(matched_units) = units.get(start..end) else {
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
            text: utf16::from_units(matched_units),
        });
    }
    found
}

pub fn words(source: &PdfSource, page: usize) -> Result<BTreeMap<usize, PdfWords>, PdfError> {
    if page >= source.pages.len() {
        return Err(PdfError::refused("page_not_found"));
    }
    let parts = plan(&source.outline, source.pages.len());
    let part = parts
        .iter()
        .find(|p| (p.first..=p.last).contains(&page))
        .ok_or_else(|| PdfError::refused("page_not_found"))?;
    let Some(part_pages) = source.pages.get(part.first..=part.last) else {
        return Err(PdfError::refused("page_not_found"));
    };
    let texts = part_pages.iter().map(|p| p.text.as_deref().unwrap_or(""));
    let chapter = chapter(texts, part.title.as_deref());
    let href = part.href();
    Ok(part_pages
        .iter()
        .zip(&chapter.words)
        .zip(part.first..)
        .map(|((source_page, &from), at)| {
            let lines = source_page.lines.as_deref().unwrap_or(&[]);
            let words = page_words(source_page, lines, &chapter.text, from);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_down_to_four_decimals() {
        assert_eq!(round(0.117_65), 0.1176);
        assert_eq!(round(1.5), 1.0);
        assert_eq!(round(-0.2), 0.0);
    }
}
