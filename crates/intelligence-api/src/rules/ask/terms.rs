use super::super::pattern::{Case, P, Regex, alt, opt};
use super::super::text::{
    boundary, cp_at, is_letter, is_number, lower, remove_suffix, string, trim_by, u, unit_is_upper,
};

mod position;

pub use position::{Position, ask_position};
pub(crate) use position::{chapter_asked, chapters_label};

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

pub(crate) fn letter_or_number(cp: u32) -> bool {
    is_letter(cp) || is_number(cp)
}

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
        let w = trim_by(text.get(a..b).unwrap_or_default(), |c| {
            c == u16::from(b'\'') || c == 0x2019 || c == u16::from(b'-')
        });
        let stop = is_stopword(&lower(w));
        let capital = w.len() > 1 && w.first().is_some_and(|&c| unit_is_upper(c)) && !stop && w != u("I").as_slice();
        if capital && !(i == 0 && stop) {
            run.push(remove_suffix(remove_suffix(w, "'s"), "’s").to_vec());
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

pub fn ask_terms(question: &str) -> Vec<String> {
    terms_of(&lower(&u(question)))
}

pub(crate) fn terms_of(low: &[u16]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (a, b) in runs(low, letter_or_number, 3) {
        let w = low.get(a..b).unwrap_or_default();
        let word = string(w);
        if !is_stopword(w) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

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
    let cut = |n: usize| low.get(..low.len() - n).unwrap_or_default().to_vec();
    let mut stem = if ends("ing") && low.len() > 5 {
        cut(3)
    } else if ends("ied") && low.len() > 4 {
        let mut s = cut(3);
        s.push(u16::from(b'y'));
        s
    } else if ends("ed") && low.len() > 4 {
        cut(2)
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
    fn questions_name_their_subjects_terms_and_chapters() {
        assert_eq!(
            ask_subjects("Who is Duncan Idaho's friend, Mara?"),
            ["Duncan Idaho", "Mara"]
        );
        assert_eq!(ask_terms("Why did Tobin vote?"), ["tobin", "vote"]);
        let p = ask_position("What happened in chapters 3 to 5?", 4).unwrap();
        assert_eq!((p.label(true), p.chapters), ("Chapters 3–4".to_owned(), vec![3, 4]));
        assert_eq!(ask_position("chapter seventeen", 20).unwrap().chapters, [17]);
        assert_eq!(ask_position("the last three chapters", 5).unwrap().chapters, [3, 4, 5]);
        assert!(whole_word("vote", true).contains(&u("They were voting.")));
        assert!(!whole_word("last", true).contains(&u("Blast")));
    }
}
