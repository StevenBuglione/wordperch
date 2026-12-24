use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;

use pdfium_render::prelude::*;
use wordperch_content::contents::{MAX_ENTRIES, PageMark};
use wordperch_content::helper::{JobResult, PDFIUM_ENV, Reply};
use wordperch_content::pdf::standard::{Standard, standard};
use wordperch_content::pdf::strip::{self, Glyph, GlyphPage};
use wordperch_content::pdf::{self as model, DrawnPage, MAX_OUTLINE, MAX_PAGES, OutlineEntry, PdfSource, SourcePage};
use wordperch_core::numeric::Saturate;

const BUILT_LIBRARY: Option<&str> = option_env!("WORDPERCH_PDFIUM_LIBRARY");

const MARK_TITLE: usize = 1000;

pub(crate) const UNAVAILABLE: &str = "pdfium_unavailable";

fn library() -> Option<String> {
    std::env::var(PDFIUM_ENV)
        .ok()
        .filter(|path| !path.is_empty())
        .or_else(|| BUILT_LIBRARY.map(str::to_owned))
}

fn bind() -> Result<(Pdfium, String), String> {
    let library = library().ok_or(UNAVAILABLE)?;
    let bindings = Pdfium::bind_to_library(&library).map_err(|_| UNAVAILABLE.to_owned())?;
    Ok((Pdfium::new(bindings), library))
}

fn failed(code: impl Into<String>) -> Reply {
    Reply::Failed { code: code.into() }
}

fn done(result: JobResult) -> Reply {
    Reply::Done { result }
}

pub(crate) fn probe() -> Reply {
    match bind() {
        Ok((_, library)) => done(JobResult::Pdfium { library }),
        Err(code) => failed(code),
    }
}

fn open<'a>(pdfium: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, String> {
    pdfium.load_pdf_from_file(path, None).map_err(|error| {
        let encrypted = matches!(
            error,
            PdfiumError::PdfiumLibraryInternalError(
                PdfiumInternalError::PasswordError | PdfiumInternalError::SecurityError,
            )
        );
        if encrypted {
            "unsupported_pdf_encryption"
        } else {
            "invalid_pdf"
        }
        .to_owned()
    })
}

fn with_document(path: &Path, job: impl FnOnce(&PdfDocument<'_>) -> Result<JobResult, String>) -> Reply {
    let (pdfium, _) = match bind() {
        Ok(bound) => bound,
        Err(code) => return failed(code),
    };
    let document = match open(&pdfium, path) {
        Ok(document) => document,
        Err(code) => return failed(code),
    };
    match job(&document) {
        Ok(result) => done(result),
        Err(code) => failed(code),
    }
}

fn invalid<E>(_: E) -> String {
    "invalid_pdf".into()
}

fn page_count(document: &PdfDocument<'_>) -> usize {
    usize::try_from(document.pages().len()).unwrap_or(0)
}

fn page_at<'a>(document: &PdfDocument<'a>, index: usize) -> Result<PdfPage<'a>, String> {
    let index = PdfPageIndex::try_from(index).map_err(invalid)?;
    document.pages().get(index).map_err(invalid)
}

pub(crate) fn read(path: &Path) -> Reply {
    with_document(path, |document| {
        let count = page_count(document);
        if count == 0 {
            return Err("invalid_pdf".into());
        }
        if count > MAX_PAGES {
            return Err("pdf_text_limit".into());
        }
        let mut source = source(document, count)?;
        for (index, page) in source.pages.iter_mut().enumerate() {
            let glyphs = glyph_page(&page_at(document, index)?)?;
            page.text = Some(strip::strip(&glyphs).text);
        }
        Ok(JobResult::Pdf(source))
    })
}

fn source(document: &PdfDocument<'_>, count: usize) -> Result<PdfSource, String> {
    let mut pages = Vec::with_capacity(count);
    for index in 0..count {
        let page = page_at(document, index)?;
        let (_, _, width, height) = crop_box(&page)?;
        pages.push(SourcePage {
            width,
            height,
            rotation: rotation(&page),
            text: None,
            lines: None,
        });
    }
    let metadata = document.metadata();
    let tag = |kind| metadata.get(kind).map(|t: PdfDocumentMetadataTag| t.value().to_owned());
    Ok(PdfSource {
        pages,
        outline: outline(document),
        title: tag(PdfDocumentMetadataTagType::Title),
        author: tag(PdfDocumentMetadataTagType::Author),
        language: document.catalog().get_language().ok(),
    })
}

pub(crate) fn words(path: &Path, page: u32) -> Reply {
    with_document(path, |document| {
        let count = page_count(document);
        let page = usize::try_from(page).map_err(invalid)?;
        if page >= count {
            return Err("page_not_found".into());
        }
        let mut source = source(document, count)?;
        let parts = model::plan(&source.outline, count);
        let part = parts
            .iter()
            .find(|p| (p.first..=p.last).contains(&page))
            .ok_or("page_not_found")?;
        for (index, target) in source.pages.iter_mut().enumerate().take(part.last + 1).skip(part.first) {
            let stripped = strip::strip(&glyph_page(&page_at(document, index)?)?);
            target.lines = Some(stripped.word_lines());
            target.text = Some(stripped.text);
        }
        Ok(JobResult::Pdf(source))
    })
}

pub(crate) fn marks(path: &Path) -> Reply {
    with_document(path, |document| {
        let mut marks: Vec<PageMark> = Vec::new();
        let mut stack = vec![(document.bookmarks().root(), None)];
        while let Some((bookmark, parent)) = stack.pop() {
            let Some(bookmark) = bookmark else { continue };
            if marks.len() >= MAX_ENTRIES {
                break;
            }
            stack.push((bookmark.next_sibling(), parent));
            stack.push((bookmark.first_child(), Some(marks.len())));
            marks.push(PageMark {
                title: bookmark.title().unwrap_or_default().chars().take(MARK_TITLE).collect(),
                parent,
                page: target_page(&bookmark),
            });
        }
        Ok(JobResult::PdfOutline { marks })
    })
}

fn target_page(bookmark: &PdfBookmark<'_>) -> Option<usize> {
    let page = bookmark.destination().and_then(|d| d.page_index().ok()).or_else(|| {
        let action = bookmark.action()?;
        let local = action.as_local_destination_action()?;
        local.destination().ok()?.page_index().ok()
    })?;
    usize::try_from(page).ok()
}

fn outline(document: &PdfDocument<'_>) -> Vec<OutlineEntry> {
    let mut entries = Vec::new();
    let mut next = document.bookmarks().root();
    while let Some(bookmark) = next {
        if entries.len() >= MAX_OUTLINE {
            break;
        }
        entries.push(OutlineEntry {
            title: bookmark.title(),
            page: target_page(&bookmark).and_then(|page| i64::try_from(page).ok()),
        });
        next = bookmark.next_sibling();
    }
    entries
}

fn rotation(page: &PdfPage<'_>) -> u16 {
    match page.rotation() {
        Ok(PdfPageRenderRotation::Degrees90) => 90,
        Ok(PdfPageRenderRotation::Degrees180) => 180,
        Ok(PdfPageRenderRotation::Degrees270) => 270,
        _ => 0,
    }
}

fn crop_box(page: &PdfPage<'_>) -> Result<(f32, f32, f32, f32), String> {
    let bounds = page.boundaries().bounding().map_err(invalid)?.bounds;
    Ok((
        bounds.left().value,
        bounds.bottom().value,
        bounds.width().value,
        bounds.height().value,
    ))
}

struct Raw {
    text: String,
    matrix: [f32; 4],
    x: f32,
    y: f32,
    along: f32,
    across: f32,
    size: f32,
    font: String,
    standard: Option<Standard>,
}

impl Raw {
    fn scale(&self) -> f32 {
        let [a, b, _, _] = self.matrix;
        a.hypot(b).max(f32::MIN_POSITIVE)
    }

    fn scale_across(&self) -> f32 {
        let [_, _, c, d] = self.matrix;
        c.hypot(d)
    }
}

fn raw(character: &PdfPageTextChar<'_>, left: f32, bottom: f32) -> Option<Raw> {
    if character.is_generated().unwrap_or(false) {
        return None;
    }
    let text = match character.unicode_char()? {
        '\0' | '\u{FFFE}' | '\u{FFFF}' => return None,
        '\u{2}' => "-".to_owned(),
        c => c.to_string(),
    };
    let matrix = character.matrix().ok()?;
    let matrix = [matrix.a(), matrix.b(), matrix.c(), matrix.d()];
    let (x, y) = character.origin().ok()?;
    let loose = character.loose_bounds().ok()?;
    let (w, h) = (loose.width().value, loose.height().value);
    let upright = matrix[0].abs() >= matrix[1].abs();
    let (along, across) = if upright { (w, h) } else { (h, w) };
    Some(Raw {
        text,
        matrix,
        x: x.value - left,
        y: y.value - bottom,
        along,
        across,
        size: character.unscaled_font_size().value,
        font: character.font_name(),
        standard: None,
    })
}

fn standard_metrics(character: &PdfPageTextChar<'_>, name: &str) -> Option<Standard> {
    let metrics = standard(name)?;
    let embedded = character.text_object().ok()?.font().is_embedded().ok()?;
    (!embedded).then_some(metrics)
}

fn raws(page: &PdfPage<'_>, left: f32, bottom: f32) -> Result<Vec<Raw>, String> {
    let text = page.text().map_err(invalid)?;
    let mut out: Vec<Raw> = Vec::new();
    let mut standards: HashMap<String, Option<Standard>> = HashMap::new();
    for character in text.chars().iter() {
        let Some(mut next) = raw(&character, left, bottom) else {
            continue;
        };
        next.standard = *standards
            .entry(next.font.clone())
            .or_insert_with(|| standard_metrics(&character, &next.font));
        match out.last_mut() {
            Some(last) if same_glyph(last, &next) => {
                last.text.push_str(&next.text);
            }
            _ => out.push(next),
        }
    }
    Ok(out)
}

fn same_glyph(last: &Raw, next: &Raw) -> bool {
    let equal = |a: f32, b: f32| a.partial_cmp(&b) == Some(std::cmp::Ordering::Equal);
    equal(last.x, next.x) && equal(last.y, next.y) && equal(last.along, next.along) && next.text != " "
}

fn space_widths(raws: &[Raw]) -> HashMap<&str, f32> {
    let mut spaces: HashMap<&str, f32> = HashMap::new();
    let mut sums: HashMap<&str, (f32, f32)> = HashMap::new();
    for raw in raws {
        let unit = raw.size * raw.scale();
        if unit <= 0.0 {
            continue;
        }
        if raw.text == " " {
            spaces.entry(&raw.font).or_insert(raw.along / unit);
        } else {
            let sum = sums.entry(&raw.font).or_default();
            *sum = (sum.0 + raw.along / unit, sum.1 + 1.0);
        }
    }
    for (font, (total, count)) in sums {
        spaces.entry(font).or_insert(total / count * 0.8);
    }
    spaces
}

const HEIGHT_OF_LOOSE_BOX: f32 = 0.625;

fn glyph_page(page: &PdfPage<'_>) -> Result<GlyphPage, String> {
    let (left, bottom, width, height) = crop_box(page)?;
    let raws = raws(page, left, bottom)?;
    let spaces = space_widths(&raws);
    let mut fonts: HashMap<&str, u32> = HashMap::new();
    let mut glyphs = Vec::with_capacity(raws.len());
    for raw in &raws {
        let next = u32::try_from(fonts.len()).unwrap_or(u32::MAX);
        let font = *fonts.entry(&raw.font).or_insert(next);
        let unit = raw.size * raw.scale();
        let space = match (raw.standard, spaces.get(raw.font.as_str())) {
            (Some(standard), _) => standard.space / 1000.0 * unit,
            (None, Some(space)) => space * unit,
            (None, None) => unit * 0.25,
        };
        let height = raw.standard.map_or(raw.across * HEIGHT_OF_LOOSE_BOX, |standard| {
            standard.height / 1000.0 * raw.size * raw.scale_across()
        });
        glyphs.push(Glyph {
            text: raw.text.clone(),
            matrix: raw.matrix,
            x: raw.x,
            y: raw.y,
            advance: raw.along,
            height,
            space,
            font_size: raw.size,
            font_pt: unit.saturate(),
            font,
        });
    }
    Ok(GlyphPage {
        width,
        height,
        rotation: rotation(page),
        glyphs,
    })
}

pub(crate) fn render(path: &Path, page: u32, width: u32, text: bool, output: &Path) -> Reply {
    with_document(path, |document| {
        let index = usize::try_from(page).map_err(invalid)?;
        if index >= page_count(document) {
            return Err("page_not_found".into());
        }
        let pdf_page = page_at(document, index)?;
        let (_, _, w, h) = crop_box(&pdf_page)?;
        let shape = SourcePage {
            width: w,
            height: h,
            rotation: rotation(&pdf_page),
            text: None,
            lines: None,
        };
        let (pixels_w, pixels_h) = model::drawn_size(&shape, width).ok_or("invalid_pdf")?;
        let config = PdfRenderConfig::new()
            .set_target_width(Pixels::try_from(pixels_w).map_err(invalid)?)
            .set_target_height(Pixels::try_from(pixels_h).map_err(invalid)?)
            .set_clear_color(PdfColor::WHITE)
            .render_annotations(true)
            .render_form_data(true);
        let bitmap = pdf_page.render_with_config(&config).map_err(invalid)?;
        let rgba = bitmap.as_rgba_bytes();
        let rgb: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let bytes = encode(&rgb, pixels_w, pixels_h, text)?;
        let mut file = std::fs::File::create(output).map_err(invalid)?;
        file.write_all(&bytes).map_err(invalid)?;
        Ok(JobResult::PdfPage(DrawnPage {
            width: pixels_w,
            height: pixels_h,
            bytes: u64::try_from(bytes.len()).map_err(invalid)?,
        }))
    })
}

fn encode(rgb: &[u8], width: u32, height: u32, text: bool) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    let mut out = Vec::new();
    let colour = image::ExtendedColorType::Rgb8;
    if text {
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(rgb, width, height, colour)
            .map_err(invalid)?;
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
            .write_image(rgb, width, height, colour)
            .map_err(invalid)?;
    }
    Ok(out)
}
