//! Finding the passages a question is about, cutting them to excerpts, and checking a model's lines against them
//! (Kotlin `assistant/Ask.kt`).

use std::collections::{BTreeMap, HashMap, HashSet};

use super::super::pattern::{Case, P, Regex, alt};
use super::super::scope::{Passage, Scope};
use super::super::text::{
    any_of, index_of, index_of_any, int, last_index_of_any, lower, remove_suffix, round, squeeze, take, trim, trim_by,
    trim_end, trim_end_by, u, unit_is_control, words,
};
use super::terms::{ask_subjects, ask_terms, bounded, is_stopword, is_weak, runs, whole_word};
use crate::kotlin;

/// `compareBy({ it.chapter }, { it.href }, { it.start })`.
pub(crate) fn reading_order(a: &Passage, b: &Passage) -> std::cmp::Ordering {
    a.chapter
        .cmp(&b.chapter)
        .then_with(|| kotlin::compare(&a.href, &b.href))
        .then(a.start.cmp(&b.start))
}

/// `askPassages`: indices of the passages most about the question, at most two a chapter, in reading order.
pub fn ask_passages(scope: &Scope, question: &str, limit: usize, within: Option<&[i32]>) -> Vec<usize> {
    let subjects = ask_subjects(question);
    let terms = ask_terms(question);
    let strong: Vec<Regex> = terms
        .iter()
        .filter(|t| !is_weak(t))
        .map(|t| whole_word(t, true))
        .collect();
    let weak: Vec<Regex> = terms
        .iter()
        .filter(|t| is_weak(t))
        .map(|t| whole_word(t, true))
        .collect();
    let inside = |p: &Passage| within.is_none_or(|w| w.contains(&p.chapter));
    let pool: Vec<usize> = (0..scope.passages.len())
        .filter(|&i| inside(&scope.passages[i]))
        .collect();
    let primary = subjects.first();
    if strong.is_empty() && primary.is_none() {
        return if within.is_some() {
            overview(scope, &pool, limit)
        } else {
            Vec::new()
        };
    }
    let primary_whole = primary.map(|p| whole_word(p, false));
    let primary_words: Vec<Regex> = primary.map_or_else(Vec::new, |p| {
        p.split(' ')
            .filter(|w| kotlin::utf16_len(w) >= 3)
            .map(|w| whole_word(w, false))
            .collect()
    });
    let rank = |p: &Passage| {
        let mut s = strong.iter().filter(|r| r.contains(&p.text)).count();
        if let Some(whole) = &primary_whole {
            if whole.contains(&p.text) {
                s += 4;
            } else if primary_words.iter().any(|r| r.contains(&p.text)) {
                s += 2;
            }
        }
        if s > 0 {
            s += weak.iter().filter(|r| r.contains(&p.text)).count();
        }
        s
    };
    let scored: Vec<(usize, usize)> = pool
        .iter()
        .map(|&i| (i, rank(&scope.passages[i])))
        .filter(|&(_, s)| s > 0)
        .collect();
    let needed: Vec<(usize, usize)> = if primary.is_some() {
        scored
            .into_iter()
            .filter(|&(i, _)| primary_words.iter().any(|r| r.contains(&scope.passages[i].text)))
            .collect()
    } else {
        scored
    };
    if needed.is_empty() {
        return if within.is_some() && primary.is_none() {
            overview(scope, &pool, limit)
        } else {
            Vec::new()
        };
    }
    let distinct = within.map(|w| w.iter().collect::<HashSet<_>>().len());
    let cap = distinct.map_or(2, |n| 2.max(limit / n.max(1)));
    let mut ordered = needed.clone();
    ordered.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(scope.passages[a.0].chapter.cmp(&scope.passages[b.0].chapter))
    });
    let firsts = [needed[0].0, needed[needed.len() - 1].0];
    let mut picked: Vec<usize> = Vec::new();
    let mut per_chapter: HashMap<i32, usize> = HashMap::new();
    for i in firsts.into_iter().chain(ordered.iter().map(|&(i, _)| i)) {
        if picked.len() >= limit {
            break;
        }
        if picked.contains(&i) {
            continue;
        }
        let n = per_chapter.entry(scope.passages[i].chapter).or_default();
        if *n >= cap {
            continue;
        }
        *n += 1;
        picked.push(i);
    }
    picked.sort_by(|&a, &b| reading_order(&scope.passages[a], &scope.passages[b]));
    picked
}

/// `n` indices spread evenly over `len` items, first to last (`List(n) { i -> all[(i * (len - 1) / (n - 1)).roundToInt()] }`).
fn spread(len: usize, n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for i in 0..n {
        #[allow(clippy::cast_precision_loss, reason = "small counts")]
        let at = round(i as f64 * (len - 1) as f64 / (n.saturating_sub(1).max(1)) as f64);
        if !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

/// `askOverview`: an even spread through the pool's chapters.
fn overview(scope: &Scope, pool: &[usize], limit: usize) -> Vec<usize> {
    let mut by_chapter: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for &i in pool {
        by_chapter.entry(scope.passages[i].chapter).or_default().push(i);
    }
    if by_chapter.is_empty() || limit < 1 {
        return Vec::new();
    }
    let all: Vec<i32> = by_chapter.keys().copied().collect();
    let chosen: Vec<i32> = if all.len() <= limit {
        all.clone()
    } else {
        spread(all.len(), limit).into_iter().map(|i| all[i]).collect()
    };
    let per = (limit / chosen.len()).max(1);
    let mut out: Vec<usize> = Vec::new();
    for chapter in chosen {
        let list = &by_chapter[&chapter];
        let long: Vec<usize> = list
            .iter()
            .copied()
            .filter(|&i| scope.passages[i].text.len() >= 60)
            .collect();
        let body = if long.is_empty() { list.clone() } else { long };
        if body.len() <= per {
            out.extend(body);
        } else {
            out.extend(spread(body.len(), per).into_iter().map(|i| body[i]));
        }
    }
    out.sort_by(|&a, &b| reading_order(&scope.passages[a], &scope.passages[b]));
    out
}

/// The first place any of `focus` occurs in `text`, or 0.
fn hit(text: &[u16], focus: &[Vec<u16>]) -> usize {
    focus.iter().find_map(|f| index_of(text, f)).unwrap_or(0)
}

fn is_unit_whitespace(c: u16) -> bool {
    crate::reading::unit_is_whitespace(c)
}

/// `excerptOf`: a passage cut to the sentence or two around the subject, with where the cut starts.
pub(crate) fn excerpt_of(text: &[u16], focus: &[Vec<u16>]) -> (Vec<u16>, usize) {
    const MAX: usize = 360;
    if text.len() <= MAX {
        return (text.to_vec(), 0);
    }
    let hit = hit(text, focus);
    let mut from = hit.saturating_sub(MAX / 3);
    let sentence = match last_index_of_any(text, ".!?", from) {
        Some(i) if i < hit => i + 1,
        _ => from,
    };
    // `sentence` is never past `hit`.
    if hit - sentence < MAX / 2 {
        from = sentence;
    }
    while from < text.len() && is_unit_whitespace(text[from]) {
        from += 1;
    }
    let end = (from + MAX).min(text.len());
    (trim_end(&text[from.min(end)..end]).to_vec(), from)
}

/// `sentenceWith`: the sentence holding the subject, at most 110 units.
pub(crate) fn sentence_with(text: &[u16], focus: &[Vec<u16>]) -> Vec<u16> {
    let hit = hit(text, focus);
    let start = match last_index_of_any(text, ".!?\n", hit.saturating_sub(1)) {
        Some(i) if i < hit => i + 1,
        _ => 0,
    };
    let end = index_of_any(text, ".!?\n", hit).map_or(text.len(), |i| i + 1);
    let s = trim_by(trim(&text[start..end.max(start)]), any_of("\"“”"));
    ellipsis(s, 110)
}

/// `s` itself, or its first `max - 3` units trimmed with "…".
pub(crate) fn ellipsis(s: &[u16], max: usize) -> Vec<u16> {
    if s.len() <= max {
        s.to_vec()
    } else {
        let mut cut = trim_end(take(s, max - 3)).to_vec();
        cut.push(0x2026);
        cut
    }
}

/// Where a moment's quote sits in its passage: `indexOf(quote.removeSuffix("…").take(40)).coerceAtLeast(0)`.
pub(crate) fn placed(p: &Passage, quote: &[u16]) -> (i32, i32) {
    let bare = remove_suffix(quote, "…");
    let at = index_of(&p.text, take(bare, 40)).unwrap_or(0);
    let start = p.start + int(at);
    (start, (start + int(bare.len())).min(p.end))
}

const NOT_CONTENT: &[&str] = &[
    "because", "before", "after", "first", "later", "while", "trusts", "earned", "enough",
];

/// `contentWords`: the words of a written line the passages must hold for it to stand.
fn content_words(s: &[u16]) -> Vec<Vec<u16>> {
    let low = lower(s);
    runs(&low, super::super::text::is_letter, 4)
        .into_iter()
        .map(|(a, b)| low[a..b].to_vec())
        .filter(|w| !is_stopword(w) && !NOT_CONTENT.iter().any(|n| n.encode_utf16().eq(w.iter().copied())))
        .collect()
}

/// `grounded`: most of a line's content words are in the passages.
pub(crate) fn grounded(line: &[u16], source: &[u16]) -> bool {
    let words = content_words(line);
    if words.is_empty() {
        return true;
    }
    let low = lower(source);
    let has = |w: &[u16]| index_of(&low, w).is_some();
    let found = words
        .iter()
        .filter(|w| has(w) || has(remove_suffix(w, "s")) || has(remove_suffix(w, "ed")) || has(remove_suffix(w, "ing")))
        .count();
    found * 3 >= words.len() * 2
}

const ECHOES: &[&str] = &[
    "asked about",
    "being asked",
    "the name or thing",
    "who or what it is",
    "in a few words",
    "plain fact",
    "the passages",
    "passage number",
    "the reader might ask",
    "the question",
];

/// `echoesInstructions`.
pub(crate) fn echoes_instructions(line: &[u16]) -> bool {
    let low = lower(line);
    ECHOES.iter().any(|e| index_of(&low, &u(e)).is_some())
}

const COMMON: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "and", "or", "but", "her", "his", "him", "she", "he",
    "it", "its", "you", "we", "us", "our", "my", "me", "was", "is", "are", "be", "had", "has", "did", "do", "not",
    "now", "one", "two", "all", "out", "up", "off", "too", "yet", "new", "old", "day", "way", "sea", "end", "who",
    "why", "how",
];

/// `endsInFragment`: a short last word that is neither common nor a word of the passages.
pub(crate) fn ends_in_fragment(line: &[u16], source: &[u16]) -> bool {
    let end = trim_end_by(trim_end(line), any_of(".,;!?…"));
    let after = end
        .iter()
        .rposition(|&c| c == u16::from(b' '))
        .map_or(end, |i| &end[i + 1..]);
    let last = lower(after);
    if last.len() > 3 || last.is_empty() || last.iter().any(|&c| !kotlin::unit_is_letter(c)) {
        return false;
    }
    if COMMON.iter().any(|w| w.encode_utf16().eq(last.iter().copied())) {
        return false;
    }
    !bounded(&lower(source), &last)
}

/// `looselyGrounded`: half a label's content words start a word of its passage.
pub(crate) fn loosely_grounded(line: &[u16], source: &[u16]) -> bool {
    let words = content_words(line);
    if words.is_empty() {
        return true;
    }
    let low = lower(source);
    words.iter().filter(|w| index_of(&low, take(w, 5)).is_some()).count() * 2 >= words.len()
}

fn about_pattern() -> &'static Regex {
    static PATTERN: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| {
        let words = alt(&[
            "novel",
            "the story",
            "this book",
            "the book",
            "author",
            "character in",
            "written by",
            "series by",
        ]);
        Regex::new(
            P::Seq(vec![P::Bound, P::Cap(1, Box::new(words)), P::Bound]),
            1,
            Case::Ascii,
        )
    })
}

/// `aboutTheBook`: lines about the book rather than in it.
pub(crate) fn about_the_book(line: &[u16]) -> bool {
    about_pattern().contains(line)
}

/// `wholeSentences`: the text up to its last full stop.
pub(crate) fn whole_sentences(text: &[u16]) -> Vec<u16> {
    let t = trim(text);
    if t.last().is_none_or(|&c| any_of(".!?\"”")(c)) {
        return t.to_vec();
    }
    match last_index_of_any(t, ".!?", t.len()) {
        Some(end) if end > 20 => t[..=end].to_vec(),
        _ => t.to_vec(),
    }
}

fn pronouns() -> &'static (Regex, Regex) {
    static PATTERNS: std::sync::OnceLock<(Regex, Regex)> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let of = |w: &[&str]| {
            Regex::new(
                P::Seq(vec![P::Bound, P::Cap(1, Box::new(alt(w))), P::Bound]),
                1,
                Case::Unicode,
            )
        };
        (of(&["he", "him", "his"]), of(&["she", "her", "hers"]))
    })
}

/// `pronounFor`.
pub(crate) fn pronoun_for(passages: &[Passage], subject: Option<&str>) -> &'static str {
    if subject.is_none() {
        return "Moments so far";
    }
    let texts: Vec<&[u16]> = passages.iter().map(|p| p.text.as_slice()).collect();
    let near = super::super::text::join(&texts, " ");
    let (he, she) = pronouns();
    let (he, she) = (he.find_all(&near).len(), she.find_all(&near).len());
    if he > she * 2 && he >= 3 {
        "His moments so far"
    } else if she > he * 2 && she >= 3 {
        "Her moments so far"
    } else {
        "Moments so far"
    }
}

const TRAILING_SMALL: &[&str] = &[
    "a", "an", "the", "in", "on", "at", "of", "to", "and", "or", "with", "for", "from", "by", "his", "her", "their",
    "its",
];

/// `shortLabel`: a moment's label kept to whole words, never ending on "in the".
pub(crate) fn short_label(label: &[u16], max: usize) -> Vec<u16> {
    let text = trim_end_by(label, any_of(". "));
    if text.len() <= max {
        return text.to_vec();
    }
    let cut = take(text, max + 1);
    let mut list = words(cut);
    list.pop();
    while list.len() > 1 {
        let tail = lower(trim_by(list[list.len() - 1], any_of(",;")));
        if !TRAILING_SMALL.iter().any(|w| w.encode_utf16().eq(tail.iter().copied())) {
            break;
        }
        list.pop();
    }
    trim_end_by(&super::super::text::join(&list, " "), any_of(",;")).to_vec()
}

/// `clean`: one line of a model's words, or `None` when it is empty or holds control characters.
pub(crate) fn clean(s: &[u16], max: usize) -> Option<Vec<u16>> {
    let squeezed = squeeze(s);
    let t = trim_by(trim(&squeezed), |c| c == u16::from(b'"'));
    if t.is_empty() || t.iter().any(|&c| unit_is_control(c)) {
        return None;
    }
    Some(ellipsis_one(t, max))
}

/// `if (it.length <= max) it else it.take(max - 1).trimEnd() + "…"`.
pub(crate) fn ellipsis_one(t: &[u16], max: usize) -> Vec<u16> {
    if t.len() <= max {
        t.to_vec()
    } else {
        let mut cut = trim_end(take(t, max - 1)).to_vec();
        cut.push(0x2026);
        cut
    }
}
