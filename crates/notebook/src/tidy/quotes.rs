use wordperch_core::utf16;
use wordperch_notebook_api::Passage;

const SHORTEST: usize = 3;
const LONGEST: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) href: String,
    pub(super) chapter: i64,
    pub(super) start: i64,
    pub(super) end: i64,
    pub(super) text: String,
}

#[derive(Clone, Copy)]
struct At {
    byte: usize,
    passage: usize,
    unit: i64,
    whole: char,
}

fn folded(c: char) -> &'static str {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{201b}' | '\u{2032}' => "'",
        '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => "\"",
        '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
        '\u{2026}' => "...",
        _ => "",
    }
}

fn push(into: &mut String, c: char) {
    match folded(c) {
        "" => into.extend(c.to_lowercase()),
        plain => into.push_str(plain),
    }
}

fn spaced(into: &str) -> bool {
    into.is_empty() || into.ends_with(' ')
}

pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|c| *c != '\u{ad}') {
        if !c.is_whitespace() {
            push(&mut out, c);
        } else if !spaced(&out) {
            out.push(' ');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

fn laid_out(passages: &[&Passage]) -> (String, Vec<At>) {
    let (mut text, mut marks) = (String::new(), Vec::new());
    for (passage, held) in passages.iter().enumerate() {
        let mut unit = held.start;
        for c in held.text.chars().chain([' ']) {
            let at = At {
                byte: text.len(),
                passage,
                unit,
                whole: if c.is_whitespace() { ' ' } else { c },
            };
            unit += i64::try_from(c.len_utf16()).unwrap_or(1);
            if c == '\u{ad}' {
                continue;
            }
            if !c.is_whitespace() {
                push(&mut text, c);
            } else if spaced(&text) {
                continue;
            } else {
                text.push(' ');
            }
            marks.push(at);
        }
    }
    (text, marks)
}

fn bare(quote: &str) -> &str {
    let quote = quote.trim();
    let marks = [
        ('"', '"'),
        ('\u{201c}', '\u{201d}'),
        ('\u{ab}', '\u{bb}'),
        ('\u{2018}', '\u{2019}'),
    ];
    let inside = marks
        .iter()
        .find_map(|(open, close)| quote.strip_prefix(*open)?.strip_suffix(*close));
    inside.unwrap_or(quote).trim()
}

pub(super) fn find(read: &[Passage], quote: &str) -> Option<Found> {
    let quote = bare(quote);
    let wanted = plain(quote);
    if !(SHORTEST..=LONGEST).contains(&utf16::utf16_len(quote)) || wanted.is_empty() {
        return None;
    }
    let mut from = 0;
    while let Some(first) = read.get(from) {
        let alike = |passage: &&Passage| passage.href == first.href;
        let section: Vec<&Passage> = read.get(from..)?.iter().take_while(alike).collect();
        from += section.len();
        let whole = section.iter().map(|passage| plain(&passage.text)).collect::<Vec<_>>();
        if whole.join(" ").contains(&wanted)
            && let Some(found) = within(&section, &wanted)
        {
            return Some(found);
        }
    }
    None
}

fn within(section: &[&Passage], wanted: &str) -> Option<Found> {
    let (text, marks) = laid_out(section);
    let start = text.find(wanted)?;
    let end = start + wanted.len();
    let held: Vec<&At> = marks.iter().filter(|at| (start..end).contains(&at.byte)).collect();
    let (first, last) = (held.first()?, held.last()?);
    let passage = section.get(first.passage)?;
    Some(Found {
        href: passage.href.clone(),
        chapter: passage.chapter,
        start: first.unit,
        end: last.unit + i64::try_from(last.whole.len_utf16()).unwrap_or(1),
        text: held.iter().map(|at| at.whole).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(href: &str, start: i64, text: &str) -> Passage {
        Passage {
            chapter: 2,
            href: href.to_owned(),
            start,
            end: start + i64::try_from(utf16::utf16_len(text)).unwrap_or(0),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_quote_is_found_whatever_its_marks_and_spaces_and_comes_back_in_the_books_own_words() {
        let read = [
            passage("one", 0, "Nothing here."),
            passage(
                "two",
                40,
                "She said, \u{201c}It\u{2019}s the lamp\u{201d} \u{2014} and\n left.",
            ),
        ];
        let found = find(&read, "\"it's  the lamp\" - and left.");
        let found = found.map(|found| (found.href, found.start, found.end, found.text));
        let words = "\u{201c}It\u{2019}s the lamp\u{201d} \u{2014} and left.";
        assert_eq!(found, Some(("two".to_owned(), 50, 78, words.to_owned())));
    }

    #[test]
    fn a_quote_may_run_from_one_paragraph_into_the_next_but_not_into_another_section() {
        let read = [
            passage("one", 0, "The door shut."),
            passage("one", 16, "Then it rained."),
            passage("two", 0, "Morning came."),
        ];
        let found = find(&read, "shut. Then it").map(|found| (found.start, found.end, found.text));
        assert_eq!(found, Some((9, 23, "shut. Then it".to_owned())));
        assert_eq!(find(&read, "rained. Morning"), None);
    }

    #[test]
    fn a_quote_with_a_changed_word_or_nothing_in_it_is_not_found() {
        let read = [passage("one", 0, "The door shut, slowly.")];
        for quote in ["The door closed", "", "\"\"", "  ", "The door ... slowly", "T"] {
            assert_eq!(find(&read, quote), None, "{quote}");
        }
    }
}
