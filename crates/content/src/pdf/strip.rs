#![allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::manual_midpoint,
    reason = "a port of PDFBox's float arithmetic, which compares floats exactly and averages as (a + b) / 2"
)]
mod boxes;
mod diacritics;
mod layout;
mod position;
mod words;

pub use boxes::{WordBox, WordLine};
use diacritics::{collect, remove_contained_spaces};
use layout::Page;
use position::{Position, sort_positions};

pub const PARAGRAPH: char = '\u{2029}';

#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub text: String,
    pub matrix: [f32; 4],
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    pub height: f32,
    pub space: f32,
    pub font_size: f32,
    pub font_pt: i32,
    pub font: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphPage {
    pub width: f32,
    pub height: f32,
    pub rotation: u16,
    pub glyphs: Vec<Glyph>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Glyph(usize),
    Separator,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub glyphs: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stripped {
    pub text: String,
    pub lines: Vec<Vec<Word>>,
    positions: Vec<Position>,
}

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

#[cfg(test)]
mod tests {
    use super::words::normalize_word;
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
