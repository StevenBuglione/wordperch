use wordperch_core::numeric::Approx;

use super::position::Position;
use super::{PARAGRAPH, Stripped, Word};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WordBox {
    pub text: String,
    pub left: f32,
    pub right: f32,
    pub base: f32,
    pub size: f32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WordLine {
    pub text: String,
    pub words: Vec<WordBox>,
}

impl Stripped {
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
            word.glyphs.get(index).and_then(|&at| self.positions.get(at))
        };
        let mut out = Vec::new();
        let mut start: Option<usize> = None;
        for i in 0..=units.len() {
            let space = units.get(i).is_none_or(|&unit| is_split(unit));
            if !space && start.is_none() {
                start = Some(i);
            }
            if let (true, Some(from)) = (space, start) {
                let mut boxes: Vec<&Position> = Vec::with_capacity(i - from);
                boxes.extend((from..i).filter_map(glyph));
                let text = units.get(from..i).unwrap_or_default();
                out.push(word_box(&wordperch_core::utf16::from_units(text), &boxes));
                start = None;
            }
        }
        out
    }
}

pub(super) fn is_split(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(|c| wordperch_core::utf16::is_whitespace(c) || c == PARAGRAPH)
}

pub(super) fn word_box(text: &str, boxes: &[&Position]) -> WordBox {
    let fold = |init: f32, f: &dyn Fn(&Position) -> f32, pick: fn(f32, f32) -> f32| {
        boxes.iter().fold(init, |acc, p| pick(acc, f(p)))
    };
    WordBox {
        text: text.to_owned(),
        left: fold(f32::INFINITY, &|p| p.x, f32::min),
        right: fold(f32::NEG_INFINITY, &|p| p.x + p.width, f32::max),
        base: fold(f32::NEG_INFINITY, &|p| p.y, f32::max),
        size: fold(
            f32::NEG_INFINITY,
            &|p| Approx::<f32>::approx(p.font_pt).max(p.height),
            f32::max,
        ),
    }
}
