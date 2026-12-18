//! What a question names (Kotlin `assistant/Ask.kt`): its subjects, its search terms, the chapters it points at by the
//! reader's place, and a term as a whole word in its common forms.

use super::super::pattern::{Case, P, Regex, alt, lit, opt, spaces};
use super::super::text::{
    boundary, cp_at, is_letter, is_number, lower, remove_suffix, string, trim_by, u, unit_is_upper,
};

pub(crate) const STOPWORDS: &[&str] = &[
    "the",
    "who",
    "whom",
    "whose",
    "what",
    "when",
    "where",
    "why",
    "how",
    "about",
    "does",
    "did",
    "was",
    "were",
    "are",
    "and",
    "for",
    "from",
    "with",
    "that",
    "this",
    "these",
    "those",
    "chapter",
    "tell",
    "again",
    "is",
    "his",
    "her",
    "him",
    "they",
    "them",
    "their",
    "has",
    "have",
    "had",
    "been",
    "into",
    "out",
    "can",
    "could",
    "would",
    "should",
    "will",
    "much",
    "many",
    "some",
    "any",
    "there",
    "here",
    "remind",
    "explain",
    "happened",
    "happen",
    "book",
    "story",
    "so",
    "far",
    "me",
    "you",
    "your",
    "she",
    "he",
    "it",
    "its",
    "of",
    "to",
    "in",
    "on",
    "at",
    "by",
    "an",
    "a",
    "or",
    "but",
    "not",
    "do",
    "review",
    "recall",
    "summarize",
    "describe",
    "compare",
    "trust",
    "still",
    "just",
    "really",
    "one",
    "which",
    "between",
    "relationship",
    "catch",
    "give",
    "show",
    "list",
    "help",
    "walk",
    "refresh",
    "please",
    "quick",
    "quickly",
    "briefly",
    "brief",
    "summarise",
    "sum",
    "recap",
    "quiz",
    "test",
    "outline",
];

/// `askWeakTerms`: words that say where or how much rather than what.
pub(crate) const WEAK: &[&str] = &[
    "last",
    "first",
    "next",
    "previous",
    "prior",
    "latest",
    "recent",
    "recently",
    "current",
    "now",
    "then",
    "before",
    "after",
    "chapters",
    "part",
    "section",
    "page",
    "pages",
    "read",
    "reading",
    "finished",
    "summary",
    "summarise",
    "summarize",
    "recap",
    "whole",
    "everything",
    "anything",
    "something",
    "going",
    "went",
    "come",
    "came",
    "get",
    "got",
    "make",
    "made",
    "thing",
    "things",
    "way",
    "well",
    "like",
    "think",
    "know",
    "mean",
    "means",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "few",
    "couple",
    "time",
    "ago",
    "until",
    "since",
    "all",
    "ended",
    "end",
];

pub(crate) fn is_stopword(word: &[u16]) -> bool {
    STOPWORDS.iter().any(|s| s.encode_utf16().eq(word.iter().copied()))
}

pub(crate) fn is_weak(word: &str) -> bool {
    WEAK.contains(&word)
}

/// `[\p{L}\p{N}]`.
pub(crate) fn letter_or_number(cp: u32) -> bool {
    is_letter(cp) || is_number(cp)
}

/// Runs of code points of `class` at least `min` long, as `Regex("[class]{min,}").findAll` finds them.
pub(crate) fn runs(text: &[u16], class: impl Fn(u32) -> bool, min: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let (start, mut count) = (i, 0);
        while i < text.len() {
            let (cp, width) = cp_at(text, i);
            if !class(cp) {
                break;
            }
            i += width;
            count += 1;
        }
        if count >= min {
            out.push((start, i));
        }
        if count == 0 {
            i += 1;
        }
    }
    out
}

fn subject_char(cp: u32) -> bool {
    is_letter(cp) || cp == u32::from('\'') || cp == 0x2019 || cp == u32::from('-')
}

/// `askSubjects`: capitalised words not opening the question, joined when adjacent ("Duncan Idaho").
pub fn ask_subjects(question: &str) -> Vec<String> {
    let text = u(question);
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<Vec<u16>> = Vec::new();
    let flush = |run: &mut Vec<Vec<u16>>, out: &mut Vec<String>| {
        if !run.is_empty() {
            let joined: Vec<&[u16]> = run.iter().map(Vec::as_slice).collect();
            let name = string(&super::super::text::join(&joined, " "));
            if !out.contains(&name) {
                out.push(name);
            }
            run.clear();
        }
    };
    for (i, (a, b)) in runs(&text, subject_char, 1).into_iter().enumerate() {
        let w = trim_by(&text[a..b], |c| {
            c == u16::from(b'\'') || c == 0x2019 || c == u16::from(b'-')
        });
        let stop = is_stopword(&lower(w));
        let capital = w.len() > 1 && unit_is_upper(w[0]) && !stop && w != u("I").as_slice();
        if capital && !(i == 0 && stop) {
            run.push(remove_suffix(remove_suffix(w, "'s"), "’s").to_vec());
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// `askTerms`: `[\p{L}\p{N}]{3,}` in the lower-cased question, without stopwords, once each.
pub fn ask_terms(question: &str) -> Vec<String> {
    terms_of(&lower(&u(question)))
}

pub(crate) fn terms_of(low: &[u16]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (a, b) in runs(low, letter_or_number, 3) {
        let w = &low[a..b];
        let word = string(w);
        if !is_stopword(w) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// `wholeWord(term, ignoreCase)`: the term with its plural or possessive, and a longer word's common forms.
pub(crate) fn whole_word(term: &str, ignore_case: bool) -> Regex {
    let units = u(term);
    let edge = |word: P, tails: &[&str]| {
        P::Seq(vec![
            P::NotAfter(letter_or_number),
            word,
            opt(alt(tails)),
            P::NotBefore(letter_or_number),
        ])
    };
    if !ignore_case || term.contains(' ') || units.len() < 4 {
        let case = if ignore_case { Case::Unicode } else { Case::Exact };
        return Regex::new(edge(P::Lit(units), &["s", "es", "'s", "’s"]), 0, case);
    }
    let low = lower(&units);
    let ends = |s: &str| low.ends_with(&u(s));
    let mut stem = if ends("ing") && low.len() > 5 {
        low[..low.len() - 3].to_vec()
    } else if ends("ied") && low.len() > 4 {
        let mut s = low[..low.len() - 3].to_vec();
        s.push(u16::from(b'y'));
        s
    } else if ends("ed") && low.len() > 4 {
        low[..low.len() - 2].to_vec()
    } else {
        low.clone()
    };
    if stem.ends_with(&u("e")) && stem.len() > 3 {
        stem.pop();
    }
    Regex::new(
        edge(P::Lit(stem), &["e", "es", "ed", "ing", "s", "'s", "’s"]),
        0,
        Case::Unicode,
    )
}

/// `AskPosition`: the chapters a question points at, never past the reader, or one ahead of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub chapters: Vec<i32>,
    pub ahead: Option<i32>,
}

impl Position {
    pub fn label(&self) -> String {
        chapters_label(&self.chapters)
    }
}

/// "Chapter 3" or "Chapters 3–5", or nothing.
pub(crate) fn chapters_label(chapters: &[i32]) -> String {
    match chapters {
        [] => String::new(),
        [one] => format!("Chapter {one}"),
        [first, .., last] => format!("Chapters {first}–{last}"),
    }
}

const NUMBERS: &[(&str, i32)] = &[
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("few", 3),
    ("couple", 2),
    ("couple of", 2),
];

fn digits(min: usize, max: usize) -> P {
    P::Rep(Box::new(P::One(super::super::pattern::digit)), min, max)
}

fn seq(parts: Vec<P>) -> P {
    P::Seq(parts)
}

fn number(n: usize) -> P {
    P::Cap(
        n,
        Box::new(P::Alt(
            std::iter::once(digits(1, 4))
                .chain(NUMBERS[..20].iter().map(|(w, _)| lit(w)))
                .collect(),
        )),
    )
}

struct Patterns {
    chapter_number: Regex,
    last_few: Regex,
    previous: Regex,
    latest: Regex,
    this: Regex,
    so_far: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: std::sync::OnceLock<Patterns> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let b = || P::Bound;
        let s = || spaces(1);
        let w = lit;
        let exact = |p: P, groups| Regex::new(p, groups, Case::Exact);
        let range = opt(seq(vec![
            spaces(0),
            alt(&["-", "–", "—", "to", "through", "and", "&"]),
            spaces(0),
            number(2),
        ]));
        let few = P::Cap(
            1,
            Box::new(P::Alt(vec![
                digits(1, 3),
                alt(&[
                    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "few",
                ]),
                seq(vec![w("couple"), opt(w(" of"))]),
            ])),
        );
        let i_we = || alt(&["i", "we"]);
        let read = || alt(&["read", "finished"]);
        Patterns {
            chapter_number: exact(
                seq(vec![
                    b(),
                    P::Alt(vec![
                        seq(vec![w("chapter"), opt(w("s"))]),
                        seq(vec![w("ch"), opt(w("."))]),
                    ]),
                    s(),
                    number(1),
                    range,
                    b(),
                ]),
                2,
            ),
            last_few: exact(
                seq(vec![
                    b(),
                    alt(&["last", "past", "previous", "latest", "recent"]),
                    s(),
                    few,
                    s(),
                    w("chapters"),
                    b(),
                ]),
                1,
            ),
            previous: exact(
                P::Alt(vec![
                    seq(vec![
                        b(),
                        alt(&["previous", "prior", "preceding"]),
                        s(),
                        w("chapter"),
                        b(),
                    ]),
                    seq(vec![b(), w("chapter"), s(), w("before"), b()]),
                ]),
                0,
            ),
            latest: exact(
                P::Alt(vec![
                    seq(vec![
                        b(),
                        P::Alt(vec![
                            w("last"),
                            w("latest"),
                            seq(vec![w("most"), s(), w("recent")]),
                            w("recent"),
                        ]),
                        s(),
                        w("chapter"),
                        b(),
                    ]),
                    seq(vec![
                        b(),
                        w("chapter"),
                        s(),
                        i_we(),
                        s(),
                        opt(seq(vec![w("just"), s()])),
                        read(),
                        b(),
                    ]),
                    seq(vec![b(), i_we(), s(), w("just"), s(), read(), b()]),
                ]),
                0,
            ),
            this: exact(
                P::Alt(vec![
                    seq(vec![b(), alt(&["this", "current", "present"]), s(), w("chapter"), b()]),
                    seq(vec![
                        b(),
                        w("chapter"),
                        s(),
                        P::Alt(vec![
                            seq(vec![w("i"), opt(w("'")), w("m")]),
                            seq(vec![w("i"), s(), w("am")]),
                            seq(vec![w("we"), opt(w("'")), w("re")]),
                        ]),
                        s(),
                        alt(&["on", "in", "reading"]),
                        b(),
                    ]),
                ]),
                0,
            ),
            so_far: exact(
                P::Alt(vec![
                    seq(vec![b(), w("so"), s(), w("far"), b()]),
                    seq(vec![
                        b(),
                        w("up"),
                        s(),
                        w("to"),
                        s(),
                        P::Alt(vec![w("now"), w("here"), seq(vec![w("this"), s(), w("point")])]),
                        b(),
                    ]),
                    seq(vec![b(), w("until"), s(), w("now"), b()]),
                    seq(vec![
                        b(),
                        w("everything"),
                        s(),
                        P::Alt(vec![
                            seq(vec![w("i"), opt(w("'")), w("ve")]),
                            seq(vec![w("i"), s(), w("have")]),
                        ]),
                        s(),
                        w("read"),
                        b(),
                    ]),
                    seq(vec![
                        b(),
                        w("from"),
                        s(),
                        w("the"),
                        s(),
                        alt(&["start", "beginning"]),
                        b(),
                    ]),
                ]),
                0,
            ),
        }
    })
}

fn number_of(word: &[u16]) -> Option<i32> {
    if !word.is_empty() && word.iter().all(|&c| (0x30..=0x39).contains(&c)) {
        return string(word).parse().ok();
    }
    NUMBERS
        .iter()
        .find(|(w, _)| w.encode_utf16().eq(word.iter().copied()))
        .map(|&(_, n)| n)
}

/// `askPosition`: the chapters a question names by the reader's place, or `None` when it names none.
pub fn ask_position(question: &str, up_to: i32) -> Option<Position> {
    if up_to < 1 {
        return None;
    }
    let q: Vec<u16> = lower(&u(question))
        .into_iter()
        .map(|c| if c == 0x2019 { u16::from(b'\'') } else { c })
        .collect();
    let span = |from: i32, to: i32| Position {
        chapters: (from.max(1)..=to.min(up_to)).collect(),
        ahead: None,
    };
    let p = patterns();
    if let Some(m) = p.chapter_number.find(&q, 0)
        && let Some(a) = number_of(m.group(&q, 1))
    {
        let second = m.group(&q, 2);
        let b = if second.is_empty() { Some(a) } else { number_of(second) };
        if let Some(b) = b {
            let (from, to) = (a.min(b), a.max(b));
            if from >= 1 {
                if from > up_to {
                    return Some(Position {
                        chapters: Vec::new(),
                        ahead: Some(from),
                    });
                }
                return Some(span(from, to));
            }
        }
    }
    if let Some(m) = p.last_few.find(&q, 0)
        && let Some(n) = number_of(remove_suffix(m.group(&q, 1), " of")).filter(|&n| n >= 1)
    {
        return Some(span(up_to - n + 1, up_to));
    }
    if p.previous.contains(&q) {
        let at = (up_to - 1).max(1);
        return Some(span(at, at));
    }
    if p.latest.contains(&q) {
        return Some(span(up_to - 1, up_to));
    }
    if p.this.contains(&q) {
        return Some(span(up_to, up_to));
    }
    if p.so_far.contains(&q) {
        return Some(span(1, up_to));
    }
    None
}

/// Whether `word` occurs in `text` at a Java `\b` boundary on both sides (`\bword\b`).
pub(crate) fn bounded(text: &[u16], word: &[u16]) -> bool {
    if word.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(i) = super::super::text::index_from(text, word, from) {
        if boundary(text, i) && boundary(text, i + word.len()) {
            return true;
        }
        from = i + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_read_as_kotlin_reads_them() {
        assert_eq!(
            ask_subjects("Who is Duncan Idaho's friend, Mara?"),
            ["Duncan Idaho", "Mara"]
        );
        assert_eq!(ask_terms("Why did Tobin vote?"), ["tobin", "vote"]);
        let p = ask_position("What happened in chapters 3 to 5?", 4).unwrap();
        assert_eq!((p.label(), p.chapters), ("Chapters 3–4".to_owned(), vec![3, 4]));
        assert_eq!(ask_position("chapter seventeen", 20).unwrap().chapters, [17]);
        assert_eq!(ask_position("the last three chapters", 5).unwrap().chapters, [3, 4, 5]);
        assert!(whole_word("vote", true).contains(&u("They were voting.")));
        assert!(!whole_word("last", true).contains(&u("Blast")));
    }
}
