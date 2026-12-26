use wordperch_core::utf16;
use wordperch_notebook_api::Passage;

const SHORTEST: usize = 3;
const LONGEST: usize = 600;
const NEAR: usize = 60;
const WORDS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) href: String,
    pub(crate) chapter: Option<i64>,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) text: String,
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

pub(crate) fn plain(text: &str) -> String {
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

pub(crate) fn find(read: &[Passage], quote: &str) -> Option<Found> {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Opens(char),
    Closes(char),
}

fn mark(before: Option<char>, c: char, after: Option<char>, open: &[(char, usize)]) -> Option<Mark> {
    let worded = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let spaced = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let quoting = open.iter().any(|(kind, _)| *kind == '"');
    let inside_a_word = worded(before) && worded(after);
    let begins = !worded(before) && !spaced(after) && (spaced(before) || worded(after));
    match c {
        '\'' | '\u{2019}' if inside_a_word => None,
        '\u{2018}' => Some(Mark::Opens('\'')),
        '\'' if begins => Some(Mark::Opens('\'')),
        '\'' | '\u{2019}' => Some(Mark::Closes('\'')),
        '\u{201d}' | '\u{bb}' => Some(Mark::Closes('"')),
        '"' if quoting => Some(Mark::Closes('"')),
        '"' | '\u{201c}' | '\u{201e}' | '\u{ab}' => Some(Mark::Opens('"')),
        _ => None,
    }
}

fn spoken(marks: &[At]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let mut open: Vec<(char, usize)> = Vec::new();
    let mut before: Option<&At> = None;
    for (index, at) in marks.iter().enumerate() {
        if before.is_some_and(|before| before.passage != at.passage) {
            open.clear();
        }
        let same = |other: &&At| other.passage == at.passage;
        let after = marks.get(index + 1).filter(same).map(|at| at.whole);
        match mark(before.filter(same).map(|at| at.whole), at.whole, after, &open) {
            Some(Mark::Opens(kind)) => open.push((kind, index)),
            Some(Mark::Closes(kind)) => {
                if let Some(held) = open.iter().rposition(|(opened, _)| *opened == kind) {
                    pairs.extend(open.get(held).map(|(_, opened)| (*opened, index)));
                    open.truncate(held);
                }
            }
            None => {}
        }
        before = Some(at);
    }
    pairs
}

fn worded(marks: &[At]) -> usize {
    let text: String = marks.iter().map(|at| at.whole).collect();
    text.split_whitespace().count()
}

fn longer(marks: &[At], (from, to): (usize, usize), at: usize) -> (usize, usize) {
    let said = |from: usize, to: usize| marks.get(from..to).map_or(0, worded);
    if said(from, at) > said(at + 1, to) {
        (from, at)
    } else {
        (at + 1, to)
    }
}

fn balanced(marks: &[At], (from, to): (usize, usize)) -> (usize, usize) {
    let pairs = spoken(marks);
    let (mut from, mut to) = (from, to);
    for _ in 0..=pairs.len() {
        let cut = pairs
            .iter()
            .find(|(open, close)| (from..to).contains(open) != (from..to).contains(close));
        let Some((open, close)) = cut.copied() else {
            break;
        };
        let (inside, near) = if open < from {
            (close, from - open <= NEAR)
        } else {
            (open, close - to < NEAR)
        };
        let kept = longer(marks, (from, to), inside);
        if near || marks.get(kept.0..kept.1).map_or(0, worded) < WORDS {
            (from, to) = (from.min(open), to.max(close + 1));
        } else {
            (from, to) = kept;
        }
    }
    let blank = |at: usize| marks.get(at).is_some_and(|at| at.whole == ' ');
    while from < to && blank(from) {
        from += 1;
    }
    while from < to && blank(to - 1) {
        to -= 1;
    }
    (from, to)
}

fn within(section: &[&Passage], wanted: &str) -> Option<Found> {
    let (text, marks) = laid_out(section);
    let start = text.find(wanted)?;
    let end = start + wanted.len();
    let from = marks.iter().position(|at| (start..end).contains(&at.byte))?;
    let to = marks.iter().rposition(|at| (start..end).contains(&at.byte))? + 1;
    let (from, to) = balanced(&marks, (from, to));
    let held = marks.get(from..to)?;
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
            chapter: Some(2),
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
    fn a_quote_cut_inside_somebodys_words_gets_its_other_mark_back_or_loses_the_stray_one() {
        let far = format!(
            "'{} he had not begun,' she said, and she left the room.",
            "Because ".repeat(12)
        );
        for (text, quote, shown) in [
            (
                "He stopped. 'If I'd written it down,' he said, 'it would have been so.' Then he left.",
                "If I'd written it down,' he said, 'it would have been so.",
                "'If I'd written it down,' he said, 'it would have been so.'",
            ),
            (
                "\u{201c}You\u{2019}ll want soup,\u{201d} he said.",
                "want soup,\u{201d} he said.",
                "\u{201c}You\u{2019}ll want soup,\u{201d} he said.",
            ),
            (
                "She said, \"It rained.\" He nodded.",
                "said, \"It rained",
                "said, \"It rained.\"",
            ),
            (
                &far,
                "begun,' she said, and she left the room",
                "she said, and she left the room",
            ),
            (
                "The boys' boat isn't there. 'Go,' he said.",
                "The boys' boat isn't there",
                "The boys' boat isn't there",
            ),
            (
                "'You did not get up,' he said.",
                "You did not get up",
                "You did not get up",
            ),
        ] {
            let read = [passage("one", 7, text)];
            let found = find(&read, quote).unwrap();
            assert_eq!(found.text, shown);
            let whole = text.encode_utf16().skip(usize::try_from(found.start - 7).unwrap());
            let whole: Vec<u16> = whole.take(usize::try_from(found.end - found.start).unwrap()).collect();
            assert_eq!(String::from_utf16(&whole).unwrap(), shown);
        }
    }

    #[test]
    fn a_quote_with_a_changed_word_or_nothing_in_it_is_not_found() {
        let read = [passage("one", 0, "The door shut, slowly.")];
        for quote in ["The door closed", "", "\"\"", "  ", "The door ... slowly", "T"] {
            assert_eq!(find(&read, quote), None, "{quote}");
        }
    }
}
