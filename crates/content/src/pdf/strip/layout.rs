use std::cmp::Ordering;

use wordperch_core::numeric::Approx;

use super::position::Position;
use super::words::normalize;
use super::{Item, PARAGRAPH, Word};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Marks(u8);

impl Marks {
    const LINE_START: u8 = 1;
    const PARAGRAPH_START: u8 = 2;
    const ARTICLE_START: u8 = 4;
    const HANGING_INDENT: u8 = 8;

    fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

#[derive(Debug, Default)]
pub(super) struct Writer {
    pub(super) text: String,
    pub(super) in_paragraph: bool,
    pub(super) lines: Vec<Vec<Word>>,
}

impl Writer {
    pub(super) fn paragraph_start(&mut self) {
        if self.in_paragraph {
            self.paragraph_end();
        }
        self.in_paragraph = true;
    }

    pub(super) fn paragraph_end(&mut self) {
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

pub(super) struct Page<'a> {
    pub(super) positions: &'a [Position],
    pub(super) marks: Vec<Marks>,
    pub(super) writer: Writer,
    pub(super) line: Vec<Item>,
    pub(super) max_y_for_line: f32,
    pub(super) end_of_last_text_x: f32,
    pub(super) last_word_spacing: f32,
    pub(super) max_height_for_line: f32,
    pub(super) last: Option<usize>,
    pub(super) last_line_start: Option<usize>,
    pub(super) at_page_start: bool,
    pub(super) start_of_article: bool,
    pub(super) previous_average: f32,
}

pub(super) const RESET_MAX_Y: f32 = -f32::MAX;
pub(super) const RESET_END_X: f32 = -1.0;
pub(super) const RESET_EXPECTED_X: f32 = -f32::MAX;

pub(super) fn multiply(a: f32, b: f32) -> f32 {
    ((a * b * 1000.0).round()) / 1000.0
}

pub(super) fn overlap(y1: f32, height1: f32, y2: f32, height2: f32) -> bool {
    (y1 - y2).abs() < 0.1 || (y2 <= y1 && y2 >= y1 - height1) || (y1 <= y2 && y1 >= y2 - height2)
}

pub(super) fn list_item(text: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    let dot = chars.last() == Some(&'.');
    let paren = chars.last() == Some(&')');
    let body = chars.split_last().map_or(&[][..], |(_, body)| body);
    let all = |f: fn(&char) -> bool| !body.is_empty() && body.iter().all(f);
    let single = match body {
        [c] => Some(*c),
        _ => None,
    };
    let patterns = [
        chars == ['.'],
        dot && all(char::is_ascii_digit),
        matches!(chars.as_slice(), ['[', inner @ .., ']'] if !inner.is_empty() && inner.iter().all(char::is_ascii_digit)),
        paren && all(char::is_ascii_digit),
        dot && single.is_some_and(|c| c.is_ascii_uppercase()),
        dot && single.is_some_and(|c| c.is_ascii_lowercase()),
        paren && single.is_some_and(|c| c.is_ascii_uppercase()),
        paren && single.is_some_and(|c| c.is_ascii_lowercase()),
        dot && all(|c| matches!(c, 'I' | 'V' | 'X' | 'L')),
        dot && all(|c| matches!(c, 'i' | 'v' | 'x' | 'l')),
    ];
    patterns.iter().position(|p| *p)
}

impl<'a> Page<'a> {
    pub(super) fn new(positions: &'a [Position]) -> Self {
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
            at_page_start: true,
            start_of_article: true,
            previous_average: -1.0,
        }
    }

    fn mark(&self, at: usize) -> Marks {
        self.marks.get(at).copied().unwrap_or_default()
    }

    fn set(&mut self, at: usize, flag: u8) {
        if let Some(marks) = self.marks.get_mut(at) {
            marks.0 |= flag;
        }
    }

    fn paragraph_separation(&mut self, current: usize, last: usize, line_start: Option<usize>) {
        let separate = match line_start {
            None => true,
            Some(start) => self.separates(current, last, start),
        };
        if separate {
            self.set(current, Marks::PARAGRAPH_START);
        }
    }

    fn separates(&mut self, current: usize, last: usize, start: usize) -> bool {
        let p = self.positions;
        let (Some(now), Some(before), Some(first)) = (p.get(current), p.get(last), p.get(start)) else {
            return false;
        };
        let start_marks = self.mark(start);
        let y_gap = (now.y_dir_adj - before.y_dir_adj).abs();
        let new_y = multiply(2.5, self.max_height_for_line);
        let x_gap = now.x_dir_adj - first.x_dir_adj;
        let new_x = multiply(2.0, now.space);
        let width = multiply(0.25, now.width);
        if y_gap > new_y {
            return true;
        }
        if x_gap > new_x {
            if start_marks.has(Marks::PARAGRAPH_START) {
                self.set(current, Marks::HANGING_INDENT);
                return false;
            }
            return true;
        }
        if x_gap < -now.space {
            return !start_marks.has(Marks::PARAGRAPH_START);
        }
        if x_gap.abs() < width && start_marks.has(Marks::HANGING_INDENT) {
            self.set(current, Marks::HANGING_INDENT);
            return false;
        }
        x_gap.abs() < width
            && start_marks.has(Marks::PARAGRAPH_START)
            && list_item(&first.text).is_some_and(|li| list_item(&now.text) == Some(li))
    }

    fn line_separation(&mut self, current: usize, last: usize) {
        self.set(current, Marks::LINE_START);
        self.paragraph_separation(current, last, self.last_line_start);
        self.last_line_start = Some(current);
        if !self.mark(current).has(Marks::PARAGRAPH_START) {
            self.writer.text.push('\n');
            return;
        }
        let previous = self.mark(last);
        if previous.has(Marks::ARTICLE_START) {
            if previous.has(Marks::LINE_START) {
                self.writer.text.push('\n');
            }
            self.writer.paragraph_start();
        } else {
            self.writer.text.push('\n');
            self.writer.paragraph_end();
            self.writer.paragraph_start();
        }
    }

    pub(super) fn flush_line(&mut self) {
        let items = std::mem::take(&mut self.line);
        let words = normalize(&items, self.positions);
        self.writer.line(words);
    }

    pub(super) fn take(&mut self, at: usize) {
        let positions = self.positions;
        let Some(p) = positions.get(at) else {
            return;
        };
        if let Some(last) = self.last
            && let Some(previous) = positions.get(last)
            && changed_font(p, previous)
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
            let spacings = word_spacing + self.last_word_spacing;
            spacings / 2.0 * 0.5
        };
        let characters = Approx::<f32>::approx(p.widths);
        let average = if self.previous_average < 0.0 {
            width / characters
        } else {
            let averages = self.previous_average + width / characters;
            averages / 2.0
        };
        let delta_char_width = average * 0.3;
        let mut expected = RESET_EXPECTED_X;
        if self.end_of_last_text_x != RESET_END_X {
            expected = self.end_of_last_text_x + delta_space.min(delta_char_width);
        }
        if let Some(last) = self.last {
            self.continue_line(at, last, p, expected, delta_space);
        }
        if y >= self.max_y_for_line {
            self.max_y_for_line = y;
        }
        self.end_of_last_text_x = x + width;
        if self.at_page_start && self.last.is_none() {
            self.writer.paragraph_start();
        }
        self.line.push(Item::Glyph(at));
        self.max_height_for_line = self.max_height_for_line.max(height);
        self.last = Some(at);
        if self.at_page_start {
            self.set(at, Marks::PARAGRAPH_START | Marks::LINE_START);
            self.last_line_start = Some(at);
            self.at_page_start = false;
        }
        self.last_word_spacing = word_spacing;
        self.previous_average = average;
    }

    fn continue_line(&mut self, at: usize, last: usize, p: &Position, expected: f32, delta_space: f32) {
        if self.start_of_article {
            self.set(last, Marks::ARTICLE_START);
            self.start_of_article = false;
        }
        let mut expected = expected;
        if !overlap(p.y_dir_adj, p.height, self.max_y_for_line, self.max_height_for_line) {
            self.flush_line();
            self.line_separation(at, last);
            expected = RESET_EXPECTED_X;
            self.max_y_for_line = RESET_MAX_Y;
            self.max_height_for_line = -1.0;
        }
        let Some(previous) = self.positions.get(last) else {
            return;
        };
        if expected != RESET_EXPECTED_X && expected < p.x_dir_adj && !previous.text.ends_with(' ') {
            self.line.push(Item::Separator);
        }
        if (p.x - previous.x).abs() > p.space + delta_space {
            self.max_y_for_line = RESET_MAX_Y;
            self.max_height_for_line = -1.0;
        }
    }
}

pub(super) fn changed_font(a: &Position, b: &Position) -> bool {
    a.font_size.partial_cmp(&b.font_size) != Some(Ordering::Equal) || a.font != b.font
}
