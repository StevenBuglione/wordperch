//! A small backtracking matcher with the semantics of `java.util.regex.Pattern`, over UTF-16 code units: ordered
//! alternation, greedy repetition that gives back one step at a time, captures, Java's `\b`, `^` without
//! `MULTILINE`, and one-class look-arounds as `Pattern` reads them (a look-behind looks one unit back).
//! Case-insensitive matching always has `UNICODE_CASE`, so a case-insensitive literal matches as `SliceU` does: a
//! unit matches when the pattern's folded unit equals it or its fold, `toLowerCase(toUpperCase(c))`.
//!
//! Patterns are built in code ([`P`]), not parsed: each one says which Java pattern it stands for.

#![allow(
    clippy::many_single_char_names,
    reason = "a matcher's pattern, text, position, groups and continuation"
)]

use super::text::{boundary, cp_at};

/// One code point's class.
pub(crate) type Class = fn(u32) -> bool;

/// A pattern.
#[derive(Debug, Clone)]
pub(crate) enum P {
    /// A literal, in UTF-16 units.
    Lit(Vec<u16>),
    /// One code point of a class.
    One(Class),
    Seq(Vec<P>),
    /// Alternatives, tried in order.
    Alt(Vec<P>),
    /// Greedy repetition, `min` to `max` times.
    Rep(Box<P>, usize, usize),
    /// Capturing group `n` (from 1).
    Cap(usize, Box<P>),
    /// Java's `\b`.
    Bound,
    /// `^` without `MULTILINE`.
    Begin,
    /// `(?<![class])`: the unit before is not of the class (a surrogate never is).
    NotAfter(Class),
    /// `(?<=[class])`.
    After(Class),
    /// `(?![class])`.
    NotBefore(Class),
}

/// A literal.
pub(crate) fn lit(text: &str) -> P {
    P::Lit(text.encode_utf16().collect())
}

/// Alternatives of literals, in order.
pub(crate) fn alt(words: &[&str]) -> P {
    P::Alt(words.iter().map(|w| lit(w)).collect())
}

pub(crate) fn opt(p: P) -> P {
    P::Rep(Box::new(p), 0, 1)
}

pub(crate) fn star(p: P) -> P {
    P::Rep(Box::new(p), 0, usize::MAX)
}

pub(crate) fn plus(p: P) -> P {
    P::Rep(Box::new(p), 1, usize::MAX)
}

/// `\s`: ASCII whitespace only.
pub(crate) fn space(cp: u32) -> bool {
    matches!(cp, 0x20 | 0x09..=0x0D)
}

/// `\d`: ASCII digits only.
pub(crate) fn digit(cp: u32) -> bool {
    (0x30..=0x39).contains(&cp)
}

/// `\s*`, `\s+`.
pub(crate) fn spaces(min: usize) -> P {
    P::Rep(Box::new(P::One(space)), min, usize::MAX)
}

/// One match: where, and each group's span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub start: usize,
    pub end: usize,
    pub groups: Vec<Option<(usize, usize)>>,
}

impl Found {
    /// Group `n`'s units, or empty when it took no part.
    pub(crate) fn group<'a>(&self, text: &'a [u16], n: usize) -> &'a [u16] {
        self.groups
            .get(n)
            .copied()
            .flatten()
            .map_or(&[][..], |(a, b)| &text[a..b])
    }
}

type Groups = Vec<Option<(usize, usize)>>;
type Next<'k> = &'k mut dyn FnMut(usize, &mut Groups) -> bool;

/// How a pattern's literals match case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Case {
    Exact,
    /// `(?i)` written in the pattern: ASCII letters only, as `Pattern.compile` with no flags reads it.
    Ascii,
    /// `CASE_INSENSITIVE | UNICODE_CASE`.
    Unicode,
}

/// A compiled pattern.
#[derive(Debug, Clone)]
pub(crate) struct Regex {
    p: P,
    case: Case,
    groups: usize,
}

/// `Character.toUpperCase` and `toLowerCase` on one code point: the one-to-one mappings.
fn simple_upper(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

fn simple_lower(c: char) -> char {
    if c == '\u{130}' {
        return 'i';
    }
    let mut low = c.to_lowercase();
    match (low.next(), low.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// `Character.toLowerCase(Character.toUpperCase(c))` on one unit; a surrogate is its own.
pub(crate) fn fold(unit: u16) -> u16 {
    char::from_u32(u32::from(unit)).map_or(unit, |c| {
        let folded = simple_lower(simple_upper(c));
        u16::try_from(u32::from(folded)).unwrap_or(unit)
    })
}

/// Two units equal ignoring case: equal, or equal upper-cased, or equal lower-cased after that.
pub(crate) fn same_ignoring_case(a: u16, b: u16) -> bool {
    if a == b {
        return true;
    }
    let up =
        |u: u16| char::from_u32(u32::from(u)).map_or(u, |c| u16::try_from(u32::from(simple_upper(c))).unwrap_or(u));
    let low =
        |u: u16| char::from_u32(u32::from(u)).map_or(u, |c| u16::try_from(u32::from(simple_lower(c))).unwrap_or(u));
    let (ua, ub) = (up(a), up(b));
    ua == ub || low(ua) == low(ub)
}

/// The first index from `from` where `other` starts, units compared by [`same_ignoring_case`].
pub(crate) fn index_ignoring_case(text: &[u16], other: &[u16], from: usize) -> Option<usize> {
    if other.len() > text.len() {
        return None;
    }
    (from..=text.len() - other.len()).find(|&i| {
        text[i..i + other.len()]
            .iter()
            .zip(other)
            .all(|(&a, &b)| same_ignoring_case(a, b))
    })
}

/// Whether `other` is in `text`, units compared by [`same_ignoring_case`].
pub(crate) fn contains_ignoring_case(text: &[u16], other: &[u16]) -> bool {
    index_ignoring_case(text, other, 0).is_some()
}

impl Regex {
    /// A pattern with `groups` capturing groups.
    pub(crate) fn new(p: P, groups: usize, case: Case) -> Self {
        Self { p, case, groups }
    }

    fn lit(&self, u: &[u16], t: &[u16], i: usize) -> bool {
        t.get(i..i + u.len()).is_some_and(|here| {
            here.iter().zip(u).all(|(&c, &p)| match self.case {
                Case::Exact => p == c,
                Case::Ascii => {
                    p == c
                        || matches!((u8::try_from(p), u8::try_from(c)), (Ok(p), Ok(c)) if p.is_ascii() && p.eq_ignore_ascii_case(&c))
                }
                Case::Unicode => {
                    let fp = fold(p);
                    fp == c || fp == fold(c)
                }
            })
        })
    }

    fn m(&self, p: &P, t: &[u16], i: usize, g: &mut Groups, k: Next<'_>) -> bool {
        match p {
            P::Lit(u) => self.lit(u, t, i) && k(i + u.len(), g),
            P::One(class) => {
                if i >= t.len() {
                    return false;
                }
                let (cp, width) = cp_at(t, i);
                class(cp) && k(i + width, g)
            }
            P::Seq(list) => self.seq(list, t, i, g, k),
            P::Alt(list) => list.iter().any(|a| self.m(a, t, i, g, k)),
            P::Rep(inner, min, max) => match inner.as_ref() {
                P::One(class) => Self::run(*class, *min, *max, t, i, g, k),
                _ => self.rep(inner, *min, *max, 0, t, i, g, k),
            },
            P::Cap(n, inner) => {
                let n = *n;
                self.m(inner, t, i, g, &mut |end, g: &mut Groups| {
                    let before = g[n];
                    g[n] = Some((i, end));
                    if k(end, g) {
                        true
                    } else {
                        g[n] = before;
                        false
                    }
                })
            }
            P::Bound => boundary(t, i) && k(i, g),
            P::Begin => i == 0 && k(i, g),
            P::NotAfter(class) => !after(t, i, *class) && k(i, g),
            P::After(class) => after(t, i, *class) && k(i, g),
            P::NotBefore(class) => !(i < t.len() && class(cp_at(t, i).0)) && k(i, g),
        }
    }

    fn seq(&self, list: &[P], t: &[u16], i: usize, g: &mut Groups, k: Next<'_>) -> bool {
        match list.split_first() {
            None => k(i, g),
            Some((first, rest)) => self.m(first, t, i, g, &mut |j, g: &mut Groups| self.seq(rest, t, j, g, k)),
        }
    }

    #[allow(clippy::too_many_arguments, reason = "the repetition's state")]
    fn rep(&self, p: &P, min: usize, max: usize, n: usize, t: &[u16], i: usize, g: &mut Groups, k: Next<'_>) -> bool {
        if n < max
            && self.m(p, t, i, g, &mut |j, g: &mut Groups| {
                (j != i || n < min) && self.rep(p, min, max, n + 1, t, j, g, k)
            })
        {
            return true;
        }
        n >= min && k(i, g)
    }

    /// A class repeated: as many as it takes, then one fewer at a time.
    fn run(class: Class, min: usize, max: usize, t: &[u16], i: usize, g: &mut Groups, k: Next<'_>) -> bool {
        let mut ends = vec![i];
        let mut at = i;
        while ends.len() <= max && at < t.len() {
            let (cp, width) = cp_at(t, at);
            if !class(cp) {
                break;
            }
            at += width;
            ends.push(at);
        }
        ends.iter().enumerate().rev().any(|(n, &end)| n >= min && k(end, g))
    }

    /// The match starting at `i`, if any.
    pub(crate) fn at(&self, t: &[u16], i: usize) -> Option<Found> {
        let mut g: Groups = vec![None; self.groups + 1];
        let mut end = None;
        let mut found: Groups = Vec::new();
        if self.m(&self.p, t, i, &mut g, &mut |e, g: &mut Groups| {
            end = Some(e);
            found.clone_from(g);
            true
        }) {
            end.map(|end| Found {
                start: i,
                end,
                groups: found,
            })
        } else {
            None
        }
    }

    /// `find` from `from`: the leftmost match.
    pub(crate) fn find(&self, t: &[u16], from: usize) -> Option<Found> {
        (from..=t.len()).find_map(|i| self.at(t, i))
    }

    /// `containsMatchIn`.
    pub(crate) fn contains(&self, t: &[u16]) -> bool {
        self.find(t, 0).is_some()
    }

    /// `findAll`: each match, the next searched from its end (one further after an empty one).
    pub(crate) fn find_all(&self, t: &[u16]) -> Vec<Found> {
        let mut out = Vec::new();
        let mut from = 0;
        while from <= t.len() {
            let Some(found) = self.find(t, from) else { break };
            from = if found.end == found.start {
                found.end + 1
            } else {
                found.end
            };
            out.push(found);
        }
        out
    }

    /// `replace(text) { … }`.
    pub(crate) fn replace(&self, t: &[u16], mut with: impl FnMut(&Found) -> Vec<u16>) -> Vec<u16> {
        let mut out = Vec::with_capacity(t.len());
        let mut last = 0;
        for found in self.find_all(t) {
            out.extend_from_slice(&t[last..found.start]);
            out.extend(with(&found));
            last = found.end;
        }
        out.extend_from_slice(&t[last..]);
        out
    }
}

/// A one-class look-behind as `Pattern` makes it: the unit before `i`, read as a code point from there.
fn after(t: &[u16], i: usize, class: Class) -> bool {
    if i == 0 {
        return false;
    }
    let (cp, width) = cp_at(t, i - 1);
    width == 1 && class(cp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::units;

    fn letter(cp: u32) -> bool {
        super::super::text::is_letter(cp)
    }

    #[test]
    fn alternation_and_repetition_backtrack_as_java_does() {
        // `\b(?:seven|seventeen)\b` finds "seventeen" by backtracking past "seven".
        let r = Regex::new(
            P::Seq(vec![
                P::Bound,
                P::Cap(1, Box::new(alt(&["seven", "seventeen"]))),
                P::Bound,
            ]),
            1,
            Case::Exact,
        );
        let text = units("chapter seventeen");
        let found = r.find(&text, 0).unwrap();
        assert_eq!(found.group(&text, 1), units("seventeen").as_slice());
        // `\b\d{1,4}\b` never matches inside a longer number.
        let d = Regex::new(
            P::Seq(vec![P::Bound, P::Rep(Box::new(P::One(digit)), 1, 4), P::Bound]),
            0,
            Case::Exact,
        );
        assert!(d.find(&units("12345"), 0).is_none());
        assert_eq!(d.find(&units("x 123"), 0).map(|f| (f.start, f.end)), Some((2, 5)));
        let words = Regex::new(plus(P::One(letter)), 0, Case::Exact);
        assert_eq!(words.find_all(&units("ab c")).len(), 2);
    }

    #[test]
    fn case_folds_as_slice_u() {
        let r = Regex::new(lit("strasse"), 0, Case::Unicode);
        assert!(r.contains(&units("STRASSE")) && r.contains(&units("ſtrasse")) && !r.contains(&units("straße")));
        assert_eq!(fold(0x130), u16::from(b'i'));
        assert!(same_ignoring_case(u16::from(b'k'), 0x212A));
    }
}
