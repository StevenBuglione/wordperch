use super::position::Position;
use super::words::normalize;
use super::{Item, PARAGRAPH, Word};

#[expect(clippy::struct_excessive_bools, reason = "PositionWrapper's four flags")]
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Marks {
    pub(super) line_start: bool,
    pub(super) paragraph_start: bool,
    pub(super) article_start: bool,
    pub(super) hanging_indent: bool,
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

#[expect(clippy::struct_field_names, reason = "writePage's local variables, named as there")]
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
    pub(super) start_of_page: bool,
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
            start_of_page: true,
            start_of_article: true,
            previous_average: -1.0,
        }
    }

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

    pub(super) fn flush_line(&mut self) {
        let items = std::mem::take(&mut self.line);
        let words = normalize(&items, self.positions);
        self.writer.line(words);
    }

    pub(super) fn take(&mut self, at: usize) {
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

pub(super) fn changed_font(a: &Position, b: &Position) -> bool {
    a.font_size != b.font_size || a.font != b.font
}
