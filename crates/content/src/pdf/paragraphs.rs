use wordperch_core::utf16;

use super::PARAGRAPH;
use crate::java::text::collapse_whitespace;

pub fn is_page_number(line: &str) -> bool {
    fn spaces(s: &str) -> (usize, &str) {
        let rest = s.trim_start_matches(crate::java::text::is_regex_space);
        (s.len() - rest.len(), rest)
    }
    fn digits(s: &str, most: usize) -> Option<&str> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (1..=most).contains(&n).then(|| &s[n..])
    }
    fn tail(s: &str) -> bool {
        if s.is_empty() {
            return true;
        }
        let (n, rest) = spaces(s);
        n > 0 && rest.get(..2).is_some_and(|of| of.eq_ignore_ascii_case("of")) && {
            let (m, rest) = spaces(&rest[2..]);
            m > 0 && digits(rest, 5) == Some("")
        }
    }
    fn number(s: &str) -> bool {
        if let Some(rest) = digits(s, 5) {
            return tail(rest);
        }
        let n = s.bytes().take_while(|b| b"ivxlcdmIVXLCDM".contains(b)).count();
        (1..=7).contains(&n) && tail(&s[n..])
    }
    if number(line) {
        return true;
    }
    line.get(..4).is_some_and(|page| page.eq_ignore_ascii_case("page")) && {
        let (n, rest) = spaces(&line[4..]);
        n > 0 && number(rest)
    }
}

fn blank(line: &str) -> bool {
    line.chars().all(|c| c == PARAGRAPH || utf16::is_whitespace(c))
}

fn lone(line: Option<&String>) -> bool {
    line.is_some_and(|l| is_page_number(utf16::trim(&l.replace(PARAGRAPH, " "))))
}

pub fn paragraphs(page_text: &str) -> Vec<String> {
    let mut kept: Vec<String> = page_text
        .split('\n')
        .map(|l| l.trim_end_matches('\r').to_owned())
        .collect();
    while kept.last().is_some_and(|l| blank(l)) {
        kept.pop();
    }
    if lone(kept.last()) {
        kept.pop();
    }
    while kept.first().is_some_and(|l| blank(l)) {
        kept.remove(0);
    }
    if lone(kept.first()) {
        kept.remove(0);
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut flush = |current: &mut String| {
        let cleaned = collapse_whitespace(current);
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
        current.clear();
    };
    for raw in &kept {
        for (i, piece) in raw.split(PARAGRAPH).enumerate() {
            if i > 0 {
                flush(&mut current);
            }
            let line = utf16::trim(piece);
            if line.is_empty() {
                continue;
            }
            if current.is_empty() {
                current.push_str(line);
            } else if broken_word(&current, line) {
                current.pop();
                current.push_str(line);
            } else {
                current.push(' ');
                current.push_str(line);
            }
        }
    }
    flush(&mut current);
    out
}

fn broken_word(text: &str, line: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    let unit_char = |u: u16| char::from_u32(u32::from(u));
    let [.., before, last] = units.as_slice() else {
        return false;
    };
    *last == u16::from(b'-')
        && unit_char(*before).is_some_and(utf16::is_letter)
        && line
            .encode_utf16()
            .next()
            .and_then(unit_char)
            .is_some_and(char::is_lowercase)
}

fn equals_ignore_case(a: &[u16], b: &[u16]) -> bool {
    use crate::java::chars::{to_lower, to_upper};
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            let (x, y) = (u32::from(*x), u32::from(*y));
            x == y || to_upper(x) == to_upper(y) || to_lower(x) == to_lower(y)
        })
}

fn starts_with_ignore_case(text: &[u16], prefix: &[u16]) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| equals_ignore_case(head, prefix))
}

fn with_title(blocks: Vec<String>, title: Option<&str>) -> (Vec<String>, usize) {
    let Some(title) = title else {
        return (blocks, 0);
    };
    let Some(first) = blocks.first() else {
        return (vec![title.to_owned()], 1);
    };
    let first_units: Vec<u16> = first.encode_utf16().collect();
    let title_units: Vec<u16> = title.encode_utf16().collect();
    let mut with_space = title_units.clone();
    with_space.push(u16::from(b' '));
    if equals_ignore_case(&first_units, &title_units) {
        (blocks, 0)
    } else if starts_with_ignore_case(&first_units, &with_space)
        && let Some((head, rest)) = first_units.split_at_checked(title_units.len())
        && let Some(rest) = rest.get(1..)
    {
        let mut out = vec![utf16::from_units(head), utf16::from_units(rest)];
        out.extend(blocks.into_iter().skip(1));
        (out, 1)
    } else {
        let mut out = vec![title.to_owned()];
        out.extend(blocks);
        (out, 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub text: String,
    pub starts: Vec<usize>,
    pub words: Vec<usize>,
}

pub fn chapter<'a>(pages: impl IntoIterator<Item = &'a str>, title: Option<&str>) -> Chapter {
    let mut raw: Vec<String> = Vec::new();
    let mut first_block = Vec::new();
    for page in pages {
        first_block.push(raw.len());
        raw.extend(paragraphs(page));
    }
    let raw_first_starts_with_title = match (raw.first(), title) {
        (Some(first), Some(title)) => starts_with_ignore_case(
            &first.encode_utf16().collect::<Vec<_>>(),
            &title.encode_utf16().collect::<Vec<_>>(),
        ),
        (Some(_), None) => true,
        (None, _) => false,
    };
    let (blocks, added) = with_title(raw, title);
    let text = blocks.join("\n\n");
    let length = utf16::utf16_len(&text);
    let mut offsets = vec![0usize];
    for block in &blocks {
        offsets.push(offsets.last().copied().unwrap_or(0) + utf16::utf16_len(block) + 2);
    }
    let at = |index: usize| {
        if index < blocks.len() {
            offsets.get(index).copied().unwrap_or(length)
        } else {
            length
        }
    };
    let starts = first_block
        .iter()
        .enumerate()
        .map(|(i, block)| at(if i == 0 { 0 } else { block + added }))
        .collect();
    let inserted = added == 1 && !raw_first_starts_with_title;
    let words = first_block
        .iter()
        .enumerate()
        .map(|(i, block)| at(if i == 0 { usize::from(inserted) } else { block + added }))
        .collect();
    Chapter { text, starts, words }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_page_numbers_are_recognised() {
        for yes in ["12", "page 3", "Page 4 of 10", "xiv", "IV", "PAGE  vii", "3 OF 9"] {
            assert!(is_page_number(yes), "{yes}");
        }
        for no in ["", "page", "123456", "12a", "chapter 1", "ivxlcdmi", "3 of", "page3"] {
            assert!(!is_page_number(no), "{no}");
        }
    }

    #[test]
    fn a_line_end_hyphen_joins_a_broken_word_and_page_numbers_drop() {
        let page = "2\nThe light-\nhouse stood\u{2029}\nNext one\u{2029}\n7\n";
        assert_eq!(paragraphs(page), ["The lighthouse stood", "Next one"]);
    }

    #[test]
    fn a_title_the_page_begins_with_is_split_off() {
        let chapter = chapter(["The Keeper Mara wound the clock.\u{2029}\n"], Some("The Keeper"));
        assert_eq!(chapter.text, "The Keeper\n\nMara wound the clock.");
        assert_eq!((chapter.starts, chapter.words), (vec![0], vec![0]));
        let inserted = chapter_of("Mara wound the clock.\u{2029}\n", "The Keeper");
        assert_eq!(inserted.text, "The Keeper\n\nMara wound the clock.");
        assert_eq!((inserted.starts, inserted.words), (vec![0], vec![12]));
    }

    fn chapter_of(page: &str, title: &str) -> Chapter {
        chapter([page], Some(title))
    }
}
