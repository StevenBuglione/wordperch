use super::Item;
use super::Word;
use super::diacritics::java_trim;
use super::position::Position;

pub(super) fn normalize(items: &[Item], positions: &[Position]) -> Vec<Word> {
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
                if let Some(position) = positions.get(*at) {
                    text.push_str(&position.text);
                }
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

pub(super) fn normalize_word(word: &str) -> String {
    let units: Vec<char> = word.chars().collect();
    if !units.iter().any(|c| is_presentation_form(*c)) {
        return handle_direction(word);
    }
    let mut out = String::with_capacity(word.len() * 2);
    let mut previous = None;
    for &c in &units {
        if !is_presentation_form(c) {
            out.push(c);
        } else if c == '\u{FDF2}' && matches!(previous, Some('\u{627}' | '\u{FE8D}')) {
            out.push_str("\u{644}\u{644}\u{647}");
        } else {
            let normal: String = unicode_normalization::UnicodeNormalization::nfkc(c.to_string().as_str()).collect();
            out.push_str(java_trim(&normal));
        }
        previous = Some(c);
    }
    handle_direction(&out)
}

pub(super) fn is_presentation_form(c: char) -> bool {
    ('\u{FB00}'..='\u{FDFF}').contains(&c) || ('\u{FE70}'..='\u{FEFF}').contains(&c)
}

pub(super) const MIRRORED: &[(char, char)] = &[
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

pub(super) fn mirror(c: char) -> char {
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

pub(super) fn handle_direction(word: &str) -> String {
    use unicode_bidi::{BidiInfo, Level};
    let info = BidiInfo::new(word, None);
    let Some(paragraph) = info.paragraphs.first() else {
        return word.to_owned();
    };
    let mixed = info.levels.iter().any(Level::is_ltr) && info.levels.iter().any(Level::is_rtl);
    if !mixed && paragraph.level == Level::ltr() {
        return word.to_owned();
    }
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    let mut out = String::with_capacity(word.len());
    for run in runs {
        let (Some(level), Some(text)) = (levels.get(run.start), word.get(run)) else {
            continue;
        };
        if level.is_rtl() {
            out.extend(text.chars().rev().map(mirror));
        } else {
            out.push_str(text);
        }
    }
    out
}
