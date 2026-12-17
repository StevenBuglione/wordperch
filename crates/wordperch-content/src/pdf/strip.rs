//! `PDFBox` 3.0.8's `PDFTextStripper` with `sortByPosition`, on characters pdfium found.
//!
//! The Kotlin server reads a PDF's text with `PDFBox` (`content/Pdf.kt`). pdfium reads the same characters but orders
//! and spaces them its own way, so the rules `PDFBox` applies to its `TextPosition`s are ported here and applied to
//! pdfium's characters instead: the position sort (`TextPositionComparator`), duplicate and diacritic handling
//! (`processTextPosition`), contained spaces (`removeContainedSpaces`), word gaps, lines and paragraphs
//! (`writePage`, `isParagraphSeparation`), and the per-word clean-up (`normalizeWord`, `handleDirection`).
//! The numbers they work on (a glyph's height and the width of a space) come from pdfium's fonts, which `PDFBox`
//! measures differently, so the text comes close to `PDFBox`'s but is not the same: it is `wp-pdf-text-2`.

#![allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::manual_midpoint,
    reason = "a port of PDFBox's float arithmetic, which compares floats exactly and averages as (a + b) / 2"
)]

use std::cmp::Ordering;

use crate::java::collections::tim_sort;

/// What separates paragraphs in the stripper's output (`Pdf.kt` `PARAGRAPH`); it never occurs in a PDF's own text.
pub const PARAGRAPH: char = '\u{2029}';

/// One glyph as `PDFBox`'s `LegacyPDFStreamEngine.showGlyph` would make it a `TextPosition`, in the page's own
/// coordinates moved so the crop box starts at 0,0.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// What it reads as: usually one character, two or more for a ligature mapped to several.
    pub text: String,
    /// The text rendering matrix's `a`, `b`, `c` and `d`: the direction the glyph is drawn in.
    pub matrix: [f32; 4],
    /// Where the glyph starts (its origin on the baseline).
    pub x: f32,
    pub y: f32,
    /// How far it advances along its direction.
    pub advance: f32,
    /// The glyph's height (`getHeightDir`).
    pub height: f32,
    /// The width of a space in its font at its size (`getWidthOfSpace`).
    pub space: f32,
    /// Its font size as set (`getFontSize`) and in points (`getFontSizeInPt`, an integer in `PDFBox`).
    pub font_size: f32,
    pub font_pt: i32,
    /// Which font it is in: glyphs in one font share the number.
    pub font: u32,
}

/// One page's glyphs in the order the page draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphPage {
    /// The crop box's size, not turned.
    pub width: f32,
    pub height: f32,
    /// `/Rotate` in degrees: 0, 90, 180 or 270.
    pub rotation: u16,
    pub glyphs: Vec<Glyph>,
}

/// A glyph with what `PDFBox` computes from it.
#[derive(Debug, Clone, PartialEq)]
struct Position {
    text: String,
    dir: f32,
    x_dir_adj: f32,
    y_dir_adj: f32,
    width_dir_adj: f32,
    height: f32,
    space: f32,
    font_size: f32,
    font: u32,
    /// `getX`, `getY` and `getWidth`: as the page is shown, turned by `/Rotate`.
    x: f32,
    y: f32,
    width: f32,
    font_pt: i32,
    /// Characters merged in, so a word's character count is right (`getIndividualWidths().length`).
    widths: usize,
}

impl Position {
    fn new(glyph: &Glyph, page: &GlyphPage) -> Self {
        let [a, b, _, _] = glyph.matrix;
        let length = a.hypot(b);
        let (ux, uy) = if length > 0.0 {
            (a / length, b / length)
        } else {
            (1.0, 0.0)
        };
        let end_x = glyph.x + glyph.advance * ux;
        let end_y = glyph.y + glyph.advance * uy;
        let dir = direction(glyph.matrix);
        let rotation = f32::from(page.rotation);
        let geometry = Geometry {
            x: glyph.x,
            y: glyph.y,
            end_x,
            end_y,
            width: page.width,
            height: page.height,
        };
        Self {
            text: glyph.text.clone(),
            dir,
            x_dir_adj: geometry.x_rot(dir),
            y_dir_adj: geometry.y_adj(dir),
            width_dir_adj: geometry.width_rot(dir),
            height: glyph.height,
            space: glyph.space,
            font_size: glyph.font_size,
            font: glyph.font,
            x: geometry.x_rot(rotation),
            y: geometry.y_adj(rotation),
            width: geometry.width_rot(rotation),
            font_pt: glyph.font_pt,
            widths: 1,
        }
    }
}

/// `TextPosition`'s coordinate arithmetic.
struct Geometry {
    x: f32,
    y: f32,
    end_x: f32,
    end_y: f32,
    width: f32,
    height: f32,
}

impl Geometry {
    /// `getXRot`.
    fn x_rot(&self, rotation: f32) -> f32 {
        match rotation as u16 {
            0 => self.x,
            90 => self.y,
            180 => self.width - self.x,
            270 => self.height - self.y,
            _ => 0.0,
        }
    }

    /// `getYLowerLeftRot`.
    fn y_lower_left_rot(&self, rotation: f32) -> f32 {
        match rotation as u16 {
            0 => self.y,
            90 => self.width - self.x,
            180 => self.height - self.y,
            270 => self.x,
            _ => 0.0,
        }
    }

    /// `getYDirAdj` (and `getY`, for the page's rotation): measured from the top.
    fn y_adj(&self, rotation: f32) -> f32 {
        if rotation == 0.0 || rotation == 180.0 {
            self.height - self.y_lower_left_rot(rotation)
        } else {
            self.width - self.y_lower_left_rot(rotation)
        }
    }

    /// `getWidthRot`.
    fn width_rot(&self, rotation: f32) -> f32 {
        if rotation == 90.0 || rotation == 270.0 {
            (self.end_y - self.y).abs()
        } else {
            (self.end_x - self.x).abs()
        }
    }
}

/// `TextPosition.getDir`: 0, 90, 180 or 270 from the text matrix.
fn direction([a, b, c, d]: [f32; 4]) -> f32 {
    if a > 0.0 && b.abs() < d && c.abs() < a && d > 0.0 {
        0.0
    } else if a < 0.0 && b.abs() < d.abs() && c.abs() < a.abs() && d < 0.0 {
        180.0
    } else if a.abs() < c.abs() && b > 0.0 && c < 0.0 && d.abs() < b {
        90.0
    } else if a.abs() < c && b < 0.0 && c > 0.0 && d.abs() < b.abs() {
        270.0
    } else {
        0.0
    }
}

/// `Float.compare`.
fn compare_f32(a: f32, b: f32) -> Ordering {
    a.total_cmp(&b)
}

/// `TextPositionComparator`: by direction, then top to bottom with some tolerance, then left to right.
fn compare_positions(p1: &Position, p2: &Position) -> Ordering {
    let by_dir = compare_f32(p1.dir, p2.dir);
    if by_dir != Ordering::Equal {
        return by_dir;
    }
    let (y1, y2) = (p1.y_dir_adj, p2.y_dir_adj);
    let (top1, top2) = (y1 - p1.height, y2 - p2.height);
    let same_line = f64::from((y1 - y2).abs()) < 0.1 || (y2 >= top1 && y2 <= y1) || (y1 >= top2 && y1 <= y2);
    if same_line {
        compare_f32(p1.x_dir_adj, p2.x_dir_adj)
    } else if y1 < y2 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// `Collections.sort` with that comparator, which is not transitive: `TimSort` as the JDK runs it, and where it
/// notices, `PDFBox`'s `IterativeMergeSort` on the original order.
fn sort_positions(positions: &[Position]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..positions.len()).collect();
    if tim_sort(&mut order, |a, b| compare_positions(&positions[*a], &positions[*b])).is_ok() {
        return order;
    }
    let mut order: Vec<usize> = (0..positions.len()).collect();
    let mut aux = order.clone();
    let n = order.len();
    let mut block = 1;
    while block < n {
        let mut start = 0;
        while start < n {
            let (mid, to) = (start + block, (start + 2 * block).min(n));
            if mid < n {
                let (mut i, mut j) = (start, mid);
                for slot in aux.iter_mut().take(to).skip(start) {
                    let take_right = i == mid
                        || (j < to && compare_positions(&positions[order[j]], &positions[order[i]]) == Ordering::Less);
                    if take_right {
                        *slot = order[j];
                        j += 1;
                    } else {
                        *slot = order[i];
                        i += 1;
                    }
                }
                order[start..to].copy_from_slice(&aux[start..to]);
            }
            start += 2 * block;
        }
        block <<= 1;
    }
    order
}

/// `Character.getType` is a non-spacing mark, a modifier symbol or a modifier letter (`TextPosition.isDiacritic`).
fn is_diacritic(text: &str) -> bool {
    use unicode_general_category::GeneralCategory as G;
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.len_utf16() == 1 => matches!(
            unicode_general_category::get_general_category(c),
            G::NonspacingMark | G::ModifierSymbol | G::ModifierLetter
        ),
        _ => false,
    }
}

/// `TextPosition.contains`: the other's horizontal extent overlaps this one's by more than 15 %, on the same line.
fn contains(outer: &Position, inner: &Position) -> bool {
    let (start, end) = (outer.x_dir_adj, outer.x_dir_adj + outer.width_dir_adj);
    let (other_start, other_end) = (inner.x_dir_adj, inner.x_dir_adj + inner.width_dir_adj);
    if other_end <= start || other_start >= end {
        return false;
    }
    if inner.y_dir_adj + inner.height < outer.y_dir_adj - outer.height
        || inner.y_dir_adj - inner.height > outer.y_dir_adj + outer.height
    {
        return false;
    }
    if other_start > start && other_end < end {
        return true;
    }
    let overlap = end.min(other_end) - start.max(other_start);
    outer.width_dir_adj > 0.0 && overlap / outer.width_dir_adj > 0.15
}

/// `TextPosition.completelyContains`.
fn completely_contains(outer: &Position, inner: &Position) -> bool {
    let (start, end) = (outer.x_dir_adj, outer.x_dir_adj + outer.width_dir_adj);
    let (other_start, other_end) = (inner.x_dir_adj, inner.x_dir_adj + inner.width_dir_adj);
    other_start >= start
        && other_end <= end
        && inner.y_dir_adj <= outer.y_dir_adj
        && inner.y_dir_adj - inner.height >= outer.y_dir_adj - outer.height
}

/// Spacing diacritics and their combining forms (`TextPosition.DIACRITICS`).
const DIACRITICS: &[(char, char)] = &[
    ('\u{60}', '\u{300}'),
    ('\u{2CB}', '\u{300}'),
    ('\u{27}', '\u{301}'),
    ('\u{2B9}', '\u{301}'),
    ('\u{2CA}', '\u{301}'),
    ('\u{5E}', '\u{302}'),
    ('\u{2C6}', '\u{302}'),
    ('\u{7E}', '\u{303}'),
    ('\u{2C9}', '\u{304}'),
    ('\u{B0}', '\u{30A}'),
    ('\u{2BA}', '\u{30B}'),
    ('\u{2C7}', '\u{30C}'),
    ('\u{2C8}', '\u{30D}'),
    ('\u{22}', '\u{30E}'),
    ('\u{2BB}', '\u{312}'),
    ('\u{2BC}', '\u{313}'),
    ('\u{486}', '\u{313}'),
    ('\u{55A}', '\u{313}'),
    ('\u{2BD}', '\u{314}'),
    ('\u{485}', '\u{314}'),
    ('\u{559}', '\u{314}'),
    ('\u{2D4}', '\u{31D}'),
    ('\u{2D5}', '\u{31E}'),
    ('\u{2D6}', '\u{31F}'),
    ('\u{2D7}', '\u{320}'),
    ('\u{2B2}', '\u{321}'),
    ('\u{2CC}', '\u{329}'),
    ('\u{2B7}', '\u{32B}'),
    ('\u{2CD}', '\u{331}'),
    ('\u{5F}', '\u{332}'),
    ('\u{204E}', '\u{359}'),
];

/// `TextPosition.combineDiacritic`.
fn combine_diacritic(text: &str) -> String {
    let first = text.chars().next();
    if let Some(&(_, combining)) = DIACRITICS.iter().find(|(spacing, _)| Some(*spacing) == first) {
        return combining.to_string();
    }
    java_trim(&unicode_normalization::UnicodeNormalization::nfkc(text).collect::<String>()).to_owned()
}

/// Java's `String.trim`: characters up to U+0020 at either end.
fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

/// `mergeDiacritic` for the common case: the diacritic goes after the base's last character.
fn merge_diacritic(base: &mut Position, diacritic: &Position) {
    base.text.push_str(&combine_diacritic(&diacritic.text));
    base.widths += 1;
}

/// `processTextPosition`: drops a glyph drawn again over itself (a fake bold), and merges a diacritic drawn as a
/// glyph of its own into the character it sits on.
fn collect(positions: Vec<Position>) -> Vec<Position> {
    let mut seen: std::collections::HashMap<String, Vec<(f32, f32)>> = std::collections::HashMap::new();
    let mut kept: Vec<Position> = Vec::new();
    for position in positions {
        let tolerance = position.width / position.text.encode_utf16().count().max(1) as f32 / 3.0;
        let same = seen.entry(position.text.clone()).or_default();
        let duplicate = same.iter().any(|(x, y)| {
            *x >= position.x - tolerance
                && *x < position.x + tolerance
                && *y >= position.y - tolerance
                && *y < position.y + tolerance
        });
        if duplicate {
            continue;
        }
        same.push((position.x, position.y));
        match kept.last_mut() {
            Some(previous) if is_diacritic(&position.text) && contains(previous, &position) => {
                merge_diacritic(previous, &position);
            }
            Some(previous) if is_diacritic(&previous.text) && contains(&position, previous) => {
                let diacritic = std::mem::replace(previous, position);
                merge_diacritic(previous, &diacritic);
            }
            _ => kept.push(position),
        }
    }
    kept
}

/// `removeContainedSpaces`: a space inside the glyph before it is dropped.
fn remove_contained_spaces(order: &mut Vec<usize>, positions: &[Position]) {
    let mut kept = Vec::with_capacity(order.len());
    let mut previous: Option<usize> = None;
    for &at in order.iter() {
        if let Some(prev) = previous
            && positions[at].text == " "
            && completely_contains(&positions[prev], &positions[at])
        {
            continue;
        }
        kept.push(at);
        previous = Some(at);
    }
    *order = kept;
}

/// A line's item: a glyph, or a word separator the stripper put in at a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Glyph(usize),
    Separator,
}

/// One word as the stripper writes it: its text after `normalizeWord`, and the glyphs it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub glyphs: Vec<usize>,
}

/// A page as the stripper reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stripped {
    /// What `getText` returns for the page with `Pdf.kt`'s settings: words joined by spaces, lines by `\n`,
    /// [`PARAGRAPH`] where a paragraph ends, and `\n` at the page's end.
    pub text: String,
    /// The words of each line, as `writeLine` receives them.
    pub lines: Vec<Vec<Word>>,
    positions: Vec<Position>,
}

/// The line-start bookkeeping of `PositionWrapper`.
#[allow(clippy::struct_excessive_bools, reason = "PositionWrapper's four flags")]
#[derive(Debug, Clone, Copy, Default)]
struct Marks {
    line_start: bool,
    paragraph_start: bool,
    article_start: bool,
    hanging_indent: bool,
}

/// The stripper's output with `Pdf.kt`'s settings: paragraph start and page start empty, paragraph end
/// [`PARAGRAPH`], line separator `\n`, page end `\n`.
#[derive(Debug, Default)]
struct Writer {
    text: String,
    in_paragraph: bool,
    lines: Vec<Vec<Word>>,
}

impl Writer {
    fn paragraph_start(&mut self) {
        if self.in_paragraph {
            self.paragraph_end();
        }
        self.in_paragraph = true;
    }

    fn paragraph_end(&mut self) {
        if !self.in_paragraph {
            self.paragraph_start();
        }
        self.text.push(PARAGRAPH);
        self.in_paragraph = false;
    }

    fn line(&mut self, words: Vec<Word>) {
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                self.text.push(' ');
            }
            self.text.push_str(&word.text);
        }
        self.lines.push(words);
    }
}

/// The running state of `writePage` over one article.
#[allow(clippy::struct_field_names, reason = "writePage's local variables, named as there")]
struct Page<'a> {
    positions: &'a [Position],
    marks: Vec<Marks>,
    writer: Writer,
    line: Vec<Item>,
    max_y_for_line: f32,
    end_of_last_text_x: f32,
    last_word_spacing: f32,
    max_height_for_line: f32,
    last: Option<usize>,
    last_line_start: Option<usize>,
    start_of_page: bool,
    start_of_article: bool,
    previous_average: f32,
}

const RESET_MAX_Y: f32 = -f32::MAX;
const RESET_END_X: f32 = -1.0;
const RESET_EXPECTED_X: f32 = -f32::MAX;

/// `PDFBox`'s `multiplyFloat`: rounded to three decimals.
fn multiply(a: f32, b: f32) -> f32 {
    ((a * b * 1000.0).round()) / 1000.0
}

/// `overlap`: whether a glyph at `y` is on the line whose lowest baseline is `y2`.
fn overlap(y1: f32, height1: f32, y2: f32, height2: f32) -> bool {
    (y1 - y2).abs() < 0.1 || (y2 <= y1 && y2 >= y1 - height1) || (y1 <= y2 && y1 >= y2 - height2)
}

/// The list item patterns `PDFBox` knows, tried against the single glyph that starts a line.
fn list_item(text: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    let dot = chars.last() == Some(&'.');
    let paren = chars.last() == Some(&')');
    let body = &chars[..chars.len().saturating_sub(1)];
    let all = |f: fn(&char) -> bool| !body.is_empty() && body.iter().all(f);
    let patterns = [
        chars == ['.'],
        dot && all(char::is_ascii_digit),
        chars.first() == Some(&'[')
            && chars.last() == Some(&']')
            && chars.len() > 2
            && chars[1..chars.len() - 1].iter().all(char::is_ascii_digit),
        paren && all(char::is_ascii_digit),
        dot && body.len() == 1 && body[0].is_ascii_uppercase(),
        dot && body.len() == 1 && body[0].is_ascii_lowercase(),
        paren && body.len() == 1 && body[0].is_ascii_uppercase(),
        paren && body.len() == 1 && body[0].is_ascii_lowercase(),
        dot && all(|c| matches!(c, 'I' | 'V' | 'X' | 'L')),
        dot && all(|c| matches!(c, 'i' | 'v' | 'x' | 'l')),
    ];
    patterns.iter().position(|p| *p)
}

impl<'a> Page<'a> {
    fn new(positions: &'a [Position]) -> Self {
        Self {
            positions,
            marks: vec![Marks::default(); positions.len()],
            writer: Writer::default(),
            line: Vec::new(),
            max_y_for_line: RESET_MAX_Y,
            end_of_last_text_x: RESET_END_X,
            last_word_spacing: -1.0,
            max_height_for_line: -1.0,
            last: None,
            last_line_start: None,
            start_of_page: true,
            start_of_article: true,
            previous_average: -1.0,
        }
    }

    /// `isParagraphSeparation`.
    fn paragraph_separation(&mut self, current: usize, last: usize, line_start: Option<usize>) {
        let p = &self.positions;
        let separate = match line_start {
            None => true,
            Some(start) => {
                let y_gap = (p[current].y_dir_adj - p[last].y_dir_adj).abs();
                let new_y = multiply(2.5, self.max_height_for_line);
                let x_gap = p[current].x_dir_adj - p[start].x_dir_adj;
                let new_x = multiply(2.0, p[current].space);
                let width = multiply(0.25, p[current].width);
                if y_gap > new_y {
                    true
                } else if x_gap > new_x {
                    if self.marks[start].paragraph_start {
                        self.marks[current].hanging_indent = true;
                        false
                    } else {
                        true
                    }
                } else if x_gap < -p[current].space {
                    !self.marks[start].paragraph_start
                } else if x_gap.abs() < width && self.marks[start].hanging_indent {
                    self.marks[current].hanging_indent = true;
                    false
                } else {
                    // Lined up with the last line's start: a new paragraph only for a list item like the last one.
                    x_gap.abs() < width
                        && self.marks[start].paragraph_start
                        && list_item(&p[start].text).is_some_and(|li| list_item(&p[current].text) == Some(li))
                }
            }
        };
        if separate {
            self.marks[current].paragraph_start = true;
        }
    }

    /// `handleLineSeparation`.
    fn line_separation(&mut self, current: usize, last: usize) {
        self.marks[current].line_start = true;
        self.paragraph_separation(current, last, self.last_line_start);
        self.last_line_start = Some(current);
        if self.marks[current].paragraph_start {
            if self.marks[last].article_start {
                if self.marks[last].line_start {
                    self.writer.text.push('\n');
                }
                self.writer.paragraph_start();
            } else {
                self.writer.text.push('\n');
                self.writer.paragraph_end();
                self.writer.paragraph_start();
            }
        } else {
            self.writer.text.push('\n');
        }
    }

    fn flush_line(&mut self) {
        let items = std::mem::take(&mut self.line);
        let words = normalize(&items, self.positions);
        self.writer.line(words);
    }

    /// One glyph of `writePage`'s loop.
    fn take(&mut self, at: usize) {
        let p = &self.positions[at];
        if let Some(last) = self.last
            && changed_font(p, &self.positions[last])
        {
            self.previous_average = -1.0;
        }
        let (x, y, width, height) = (p.x_dir_adj, p.y_dir_adj, p.width_dir_adj, p.height);
        let word_spacing = p.space;
        let delta_space = if word_spacing == 0.0 || word_spacing.is_nan() {
            f32::MAX
        } else if self.last_word_spacing < 0.0 {
            word_spacing * 0.5
        } else {
            (word_spacing + self.last_word_spacing) / 2.0 * 0.5
        };
        let characters = p.widths as f32;
        let average = if self.previous_average < 0.0 {
            width / characters
        } else {
            (self.previous_average + width / characters) / 2.0
        };
        let delta_char_width = average * 0.3;
        let mut expected = RESET_EXPECTED_X;
        if self.end_of_last_text_x != RESET_END_X {
            expected = self.end_of_last_text_x + delta_space.min(delta_char_width);
        }
        if let Some(last) = self.last {
            if self.start_of_article {
                self.marks[last].article_start = true;
                self.start_of_article = false;
            }
            if !overlap(y, height, self.max_y_for_line, self.max_height_for_line) {
                self.flush_line();
                self.line_separation(at, last);
                expected = RESET_EXPECTED_X;
                self.max_y_for_line = RESET_MAX_Y;
                self.max_height_for_line = -1.0;
            }
            let previous = &self.positions[last];
            if expected != RESET_EXPECTED_X && expected < x && !previous.text.ends_with(' ') {
                self.line.push(Item::Separator);
            }
            if (p.x - previous.x).abs() > word_spacing + delta_space {
                self.max_y_for_line = RESET_MAX_Y;
                self.max_height_for_line = -1.0;
            }
        }
        if y >= self.max_y_for_line {
            self.max_y_for_line = y;
        }
        self.end_of_last_text_x = x + width;
        if self.start_of_page && self.last.is_none() {
            self.writer.paragraph_start();
        }
        self.line.push(Item::Glyph(at));
        self.max_height_for_line = self.max_height_for_line.max(height);
        self.last = Some(at);
        if self.start_of_page {
            self.marks[at].paragraph_start = true;
            self.marks[at].line_start = true;
            self.last_line_start = Some(at);
            self.start_of_page = false;
        }
        self.last_word_spacing = word_spacing;
        self.previous_average = average;
    }
}

/// `hasFontOrSizeChanged`.
fn changed_font(a: &Position, b: &Position) -> bool {
    a.font_size != b.font_size || a.font != b.font
}

/// `normalize`: a line's items as words, cut at the separators, each through `normalizeWord`.
fn normalize(items: &[Item], positions: &[Position]) -> Vec<Word> {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut glyphs = Vec::new();
    for item in items {
        match item {
            Item::Separator => {
                words.push(Word {
                    text: normalize_word(&std::mem::take(&mut text)),
                    glyphs: std::mem::take(&mut glyphs),
                });
            }
            Item::Glyph(at) => {
                text.push_str(&positions[*at].text);
                glyphs.push(*at);
            }
        }
    }
    if !text.is_empty() {
        words.push(Word {
            text: normalize_word(&text),
            glyphs,
        });
    }
    words
}

/// `normalizeWord`: presentation forms (ligatures, Arabic forms) through NFKC, then [`handle_direction`].
fn normalize_word(word: &str) -> String {
    let units: Vec<char> = word.chars().collect();
    if !units.iter().any(|c| is_presentation_form(*c)) {
        return handle_direction(word);
    }
    let mut out = String::with_capacity(word.len() * 2);
    for (i, &c) in units.iter().enumerate() {
        if !is_presentation_form(c) {
            out.push(c);
        } else if c == '\u{FDF2}' && i > 0 && matches!(units[i - 1], '\u{627}' | '\u{FE8D}') {
            out.push_str("\u{644}\u{644}\u{647}");
        } else {
            let normal: String = unicode_normalization::UnicodeNormalization::nfkc(c.to_string().as_str()).collect();
            out.push_str(java_trim(&normal));
        }
    }
    handle_direction(&out)
}

fn is_presentation_form(c: char) -> bool {
    ('\u{FB00}'..='\u{FDFF}').contains(&c) || ('\u{FE70}'..='\u{FEFF}').contains(&c)
}

/// Mirrored pairs (`BidiMirroring.txt`) for the brackets and signs right-to-left text uses.
const MIRRORED: &[(char, char)] = &[
    ('(', ')'),
    ('<', '>'),
    ('[', ']'),
    ('{', '}'),
    ('\u{AB}', '\u{BB}'),
    ('\u{2039}', '\u{203A}'),
    ('\u{2045}', '\u{2046}'),
    ('\u{207D}', '\u{207E}'),
    ('\u{208D}', '\u{208E}'),
    ('\u{2264}', '\u{2265}'),
    ('\u{3008}', '\u{3009}'),
    ('\u{300A}', '\u{300B}'),
    ('\u{FD3E}', '\u{FD3F}'),
];

fn mirror(c: char) -> char {
    MIRRORED
        .iter()
        .find_map(|&(a, b)| {
            if c == a {
                Some(b)
            } else if c == b {
                Some(a)
            } else {
                None
            }
        })
        .unwrap_or(c)
}

/// `handleDirection`: a word with right-to-left text, which the position sort put in visual order, back in logical
/// order (`java.text.Bidi` runs, reordered, right-to-left runs reversed and mirrored).
fn handle_direction(word: &str) -> String {
    use unicode_bidi::{BidiInfo, Level};
    let info = BidiInfo::new(word, None);
    let Some(paragraph) = info.paragraphs.first() else {
        return word.to_owned();
    };
    // `isMixed`: both even and odd levels.
    let mixed = info.levels.iter().any(Level::is_ltr) && info.levels.iter().any(Level::is_rtl);
    if !mixed && paragraph.level == Level::ltr() {
        return word.to_owned();
    }
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    let mut out = String::with_capacity(word.len());
    for run in runs {
        let level = levels[run.start];
        let text = &word[run];
        if level.is_rtl() {
            out.extend(text.chars().rev().map(mirror));
        } else {
            out.push_str(text);
        }
    }
    out
}

/// Strips one page as `PDFTextStripper.getText` does for it with `sortByPosition`.
pub fn strip(page: &GlyphPage) -> Stripped {
    let raw: Vec<Position> = page.glyphs.iter().map(|g| Position::new(g, page)).collect();
    let positions = collect(raw);
    let mut order = sort_positions(&positions);
    remove_contained_spaces(&mut order, &positions);
    let mut state = Page::new(&positions);
    for &at in &order {
        state.take(at);
    }
    if !state.line.is_empty() {
        state.flush_line();
        state.writer.paragraph_end();
    }
    let mut writer = state.writer;
    writer.text.push('\n');
    Stripped {
        text: writer.text,
        lines: writer.lines,
        positions,
    }
}

/// A word on the page as printed, cut as `Pdf.kt`'s `splitWords` cuts a written run, with the box `pageWords` uses.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WordBox {
    pub text: String,
    /// Its leftmost and rightmost edges and its lowest baseline, measured from the page's top left as it is shown.
    pub left: f32,
    pub right: f32,
    pub base: f32,
    /// The larger of its font size in points and its glyphs' height.
    pub size: f32,
}

/// A line's words as `pageWords` reads them, and the line's text for spotting a lone page number.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WordLine {
    pub text: String,
    pub words: Vec<WordBox>,
}

impl Stripped {
    /// The lines `Pdf.kt`'s `Lines` stripper collects, each word cut at its spaces (`splitWords`).
    pub fn word_lines(&self) -> Vec<WordLine> {
        self.lines
            .iter()
            .filter(|line| !line.is_empty())
            .map(|line| WordLine {
                text: line.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
                words: line.iter().flat_map(|w| self.split_words(w)).collect(),
            })
            .collect()
    }

    /// `splitWords`: a run cut at whitespace, each piece with its glyphs' boxes; when a ligature made the text longer
    /// than its glyphs, the glyphs are shared out along it.
    fn split_words(&self, word: &Word) -> Vec<WordBox> {
        let units: Vec<u16> = word.text.encode_utf16().collect();
        let count = word.glyphs.len();
        if count == 0 {
            return Vec::new();
        }
        let glyph = |i: usize| {
            let index = if units.len() == count {
                i
            } else {
                (i * count / units.len().max(1)).min(count - 1)
            };
            &self.positions[word.glyphs[index]]
        };
        let mut out = Vec::new();
        let mut start: Option<usize> = None;
        for i in 0..=units.len() {
            let space = i == units.len() || is_split(units[i]);
            if !space && start.is_none() {
                start = Some(i);
            }
            if let (true, Some(from)) = (space, start) {
                let boxes: Vec<&Position> = (from..i).map(glyph).collect();
                out.push(word_box(&wordperch_domain::kotlin::from_units(&units[from..i]), &boxes));
                start = None;
            }
        }
        out
    }
}

/// Kotlin's `Char.isWhitespace()` on a UTF-16 unit, or the paragraph mark.
fn is_split(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(|c| wordperch_domain::kotlin::is_whitespace(c) || c == PARAGRAPH)
}

fn word_box(text: &str, boxes: &[&Position]) -> WordBox {
    let fold = |init: f32, f: &dyn Fn(&Position) -> f32, pick: fn(f32, f32) -> f32| {
        boxes.iter().fold(init, |acc, p| pick(acc, f(p)))
    };
    WordBox {
        text: text.to_owned(),
        left: fold(f32::INFINITY, &|p| p.x, f32::min),
        right: fold(f32::NEG_INFINITY, &|p| p.x + p.width, f32::max),
        base: fold(f32::NEG_INFINITY, &|p| p.y, f32::max),
        size: fold(f32::NEG_INFINITY, &|p| (p.font_pt as f32).max(p.height), f32::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(text: &str, x: f32, y: f32, advance: f32) -> Glyph {
        Glyph {
            text: text.into(),
            matrix: [12.0, 0.0, 0.0, 12.0],
            x,
            y,
            advance,
            height: 6.9,
            space: 3.3,
            font_size: 12.0,
            font_pt: 12,
            font: 1,
        }
    }

    fn page(glyphs: Vec<Glyph>) -> GlyphPage {
        GlyphPage {
            width: 612.0,
            height: 792.0,
            rotation: 0,
            glyphs,
        }
    }

    fn run(text: &str, x: f32, y: f32) -> Vec<Glyph> {
        text.chars()
            .enumerate()
            .map(|(i, c)| glyph(&c.to_string(), x + 6.0 * i as f32, y, 6.0))
            .collect()
    }

    #[test]
    fn lines_are_sorted_top_to_bottom_and_gaps_become_spaces() {
        let mut glyphs = run("second", 72.0, 700.0);
        glyphs.extend(run("first", 72.0, 716.0));
        glyphs.extend(run("line", 112.0, 716.0));
        let stripped = strip(&page(glyphs));
        assert_eq!(stripped.text, "first line\nsecond\u{2029}\n");
    }

    #[test]
    fn a_wide_gap_between_lines_starts_a_paragraph() {
        let mut glyphs = run("one", 72.0, 716.0);
        glyphs.extend(run("two", 72.0, 680.0));
        assert_eq!(strip(&page(glyphs)).text, "one\n\u{2029}two\u{2029}\n");
    }

    #[test]
    fn ligatures_are_spelled_out_and_right_to_left_words_reversed() {
        assert_eq!(normalize_word("\u{FB01}nd"), "find");
        assert_eq!(
            normalize_word("\u{5DD}\u{5D5}\u{5DC}\u{5E9}"),
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}"
        );
        assert_eq!(normalize_word("plain"), "plain");
    }

    #[test]
    fn a_glyph_drawn_twice_is_read_once() {
        let mut glyphs = run("bold", 72.0, 716.0);
        glyphs.extend(run("bold", 72.2, 716.0));
        assert_eq!(strip(&page(glyphs)).text, "bold\u{2029}\n");
    }
}
