//! The passages a study page or quiz is made from (Kotlin `StudyGuide.kt`'s `studySources`) and the questions made
//! from their own words without a model (`Challenges.kt`'s `challenges` with no model lines), drawn with Kotlin's
//! seeded `Random` so both servers make the same quiz.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::super::names::NameIndex;
use super::super::pattern::{Case, P, Regex, alt, opt, plus, spaces, star};
use super::super::random::{Random, hash_code};
use super::super::scope::{Passage, Scope};
use super::super::text::{index_of, int, is_letter, is_space, lower, string, take, trim_end, u};
use super::cites;
use super::terms::{letter_or_number, runs, terms_of};
use crate::kotlin;

/// `StudySource`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySource {
    pub chapter: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub highlighted: bool,
}

/// `Challenge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub kind: String,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: Vec<i32>,
    pub source: usize,
    pub why: String,
    #[serde(default)]
    pub ai: bool,
}

/// The parts of a `StudyRequest` that choose its sources.
#[derive(Debug, Clone, Default)]
pub struct SourceRequest {
    pub mode: String,
    pub chapter: Option<i32>,
    pub depth: String,
    pub note_id: Option<String>,
    pub from: Option<i32>,
    pub person: Option<String>,
}

fn stop(cp: u32) -> bool {
    matches!(cp, 0x2E | 0x21 | 0x3F | 0x2026)
}

fn windows_pattern() -> &'static Regex {
    static PATTERN: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| {
        let newline = |cp: u32| cp == 0x0A;
        Regex::new(
            P::Alt(vec![P::Seq(vec![P::After(stop), spaces(1)]), plus(P::One(newline))]),
            0,
            Case::Exact,
        )
    })
}

/// `excerptWindows`: a long block cut at sentence ends into windows of at most 325 units.
fn excerpt_windows(p: &Passage) -> Vec<Passage> {
    let text = &p.text;
    if text.len() <= 155 {
        return vec![p.clone()];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let stop = text.len().min(start + 325);
        let window = &text[start..stop];
        let end = if window.len() < 155 {
            stop
        } else {
            let cut = windows_pattern()
                .find_all(window)
                .into_iter()
                .find(|f| f.start >= 56)
                .map(|f| f.start);
            start
                + cut.unwrap_or_else(|| {
                    if stop == text.len() {
                        window.len()
                    } else {
                        match window.iter().rposition(|&c| c == u16::from(b' ')) {
                            Some(i) if i > 0 => i,
                            _ => window.len() - usize::from((0xD800..=0xDBFF).contains(&window[window.len() - 1])),
                        }
                    }
                })
        };
        let piece = trim_end(&text[start..end]);
        if !piece.is_empty() {
            let from = p.start + int(start);
            out.push(Passage {
                chapter: p.chapter,
                href: p.href.clone(),
                start: from,
                end: p.end.min(from + int(piece.len())),
                text: piece.to_vec(),
            });
        }
        start = end;
        while start < text.len() && crate::reading::unit_is_whitespace(text[start]) {
            start += 1;
        }
    }
    out
}

/// A highlight the reader made inside `p`.
fn marked(notes: &HashMap<&str, Vec<(i32, i32)>>, p: &Passage) -> bool {
    notes
        .get(p.href.as_str())
        .is_some_and(|list| list.iter().any(|&(s, e)| s >= p.start && e <= p.end))
}

/// `studySources`' anchor: a highlight, the passages before it that share its words, and the highlight itself.
fn anchored(scope: &Scope, passages: &[Passage], id: &str) -> Option<Vec<Passage>> {
    let note = scope.notes.iter().find(|n| n.id == id && n.placement.is_none())?;
    let quote = u(&note.quote);
    let location = passages
        .iter()
        .position(|p| cites(p, &note.href, note.start, note.end, &quote))?;
    let terms: Vec<Vec<u16>> = terms_of(&lower(&quote))
        .into_iter()
        .map(|t| u(&t))
        .filter(|t| t.len() >= 4)
        .take(10)
        .collect();
    let prior: Vec<&Passage> = passages[..location].iter().filter(|p| p.text.len() >= 32).collect();
    let prior = &prior[prior.len().saturating_sub(3000)..];
    let count = |p: &Passage| {
        let low = lower(&p.text);
        terms.iter().filter(|t| index_of(&low, t).is_some()).count()
    };
    let mut linked: Vec<&Passage> = prior.to_vec();
    linked.sort_by_key(|p| std::cmp::Reverse(count(p)));
    let mut chosen: Vec<&Passage> = linked.into_iter().filter(|p| count(p) > 0).take(3).collect();
    if let Some(last) = prior.last()
        && !chosen.contains(last)
    {
        chosen.push(last);
    }
    let at = |p: &Passage| passages.iter().position(|q| q == p).unwrap_or(usize::MAX);
    chosen.sort_by_key(|p| at(p));
    let mut out: Vec<Passage> = chosen.into_iter().cloned().collect();
    out.push(Passage {
        chapter: passages[location].chapter,
        href: note.href.clone(),
        start: note.start,
        end: note.end,
        text: quote,
    });
    Some(out)
}

fn named(person: &str) -> Regex {
    Regex::new(
        P::Seq(vec![
            P::NotAfter(letter_or_number),
            P::Lit(u(person)),
            P::NotBefore(letter_or_number),
        ]),
        0,
        Case::Exact,
    )
}

/// `studySources`: the passages a study page or quiz quotes, spread over the window asked for.
pub fn study_sources(scope: &Scope, request: &SourceRequest) -> Vec<StudySource> {
    let Some(up_to) = scope.up_to else { return Vec::new() };
    if request.chapter.is_some_and(|c| !(1..=up_to).contains(&c)) {
        return Vec::new();
    }
    let from = request.from.unwrap_or(1);
    if !(1..=up_to).contains(&from) {
        return Vec::new();
    }
    let passages: Vec<Passage> = scope
        .passages
        .iter()
        .filter(|p| (from..=up_to).contains(&p.chapter) && request.chapter.is_none_or(|c| p.chapter == c))
        .cloned()
        .collect();
    let mut notes: HashMap<&str, Vec<(i32, i32)>> = HashMap::new();
    for n in scope.notes.iter().filter(|n| n.placement.is_none()) {
        notes.entry(n.href.as_str()).or_default().push((n.start, n.end));
    }
    let anchor = match &request.note_id {
        Some(id) => match anchored(scope, &passages, id) {
            Some(a) => Some(a),
            None => return Vec::new(),
        },
        None => None,
    };
    let windows = anchor.clone().unwrap_or_else(|| {
        let w: Vec<Passage> = passages
            .iter()
            .flat_map(excerpt_windows)
            .filter(|p| p.text.len() >= 28)
            .collect();
        if w.is_empty() { passages.clone() } else { w }
    });
    let pool: Vec<Passage> = match &request.person {
        Some(person) => {
            let r = named(person);
            windows.into_iter().filter(|p| r.contains(take(&p.text, 450))).collect()
        }
        None => windows,
    };
    if pool.is_empty() {
        return Vec::new();
    }
    let limit = match (request.mode.as_str(), request.depth.as_str()) {
        ("quiz", _) => 12,
        (_, "quick") => 4,
        (_, "deep") => 16,
        _ => 9,
    };
    let chosen = anchor.clone().unwrap_or_else(|| {
        if pool.len() <= limit {
            return pool.clone();
        }
        let mut indices: Vec<usize> = (0..limit).map(|i| i * (pool.len() - 1) / (limit - 1)).collect();
        let last_marked = pool.iter().rposition(|p| marked(&notes, p));
        if let Some(m) = last_marked
            && m > 0
            && !indices.contains(&m)
        {
            indices[1] = m;
        }
        indices.sort_unstable();
        indices.into_iter().map(|i| pool[i].clone()).collect()
    });
    sources_of(&chosen, anchor.is_some(), &notes)
}

fn sources_of(chosen: &[Passage], anchored: bool, notes: &HashMap<&str, Vec<(i32, i32)>>) -> Vec<StudySource> {
    let index = NameIndex::new(chosen);
    let mut out: Vec<StudySource> = Vec::new();
    for (i, p) in chosen.iter().enumerate() {
        let whole = anchored && i == chosen.len() - 1;
        let quote: Vec<u16> = if whole || p.text.len() <= 450 {
            p.text.clone()
        } else {
            let cut = take(&p.text, 450);
            let mut q = cut
                .iter()
                .rposition(|&c| c == u16::from(b' '))
                .map_or(cut, |at| &cut[..at])
                .to_vec();
            while q.last().is_some_and(|c| (0xD800..=0xDBFF).contains(c)) {
                q.pop();
            }
            q
        };
        let mut names: Vec<String> = Vec::new();
        for h in index.hits.iter().filter(|h| h.passage == i) {
            if !names.contains(&h.name) {
                names.push(h.name.clone());
            }
        }
        let names = names
            .into_iter()
            .filter(|n| index_of(&quote, &u(n)).is_some())
            .take(5)
            .collect();
        let source = StudySource {
            chapter: p.chapter,
            href: p.href.clone(),
            start: p.start,
            end: p.end.min(p.start + int(quote.len())),
            quote: string(&quote),
            names,
            highlighted: marked(notes, p),
        };
        if !out
            .iter()
            .any(|s| s.href == source.href && s.start == source.start && s.end == source.end)
        {
            out.push(source);
        }
    }
    out
}

const FILLERS: &[&str] = &[
    "before", "after", "until", "while", "because", "again", "upon", "very", "behind", "even", "into", "that", "only",
    "more", "through", "them", "then", "from", "with", "first", "there", "this", "when", "what", "would",
];

fn word_char(cp: u32) -> bool {
    is_letter(cp) || cp == 0x2019 || cp == u32::from('\'') || cp == u32::from('-')
}

/// Each source's quiz words: its terms of four letters or more, once each.
fn quiz_words(sources: &[StudySource]) -> Vec<Vec<Vec<u16>>> {
    sources
        .iter()
        .map(|s| {
            let quote = u(&s.quote);
            let terms: HashSet<String> = terms_of(&lower(&quote)).into_iter().collect();
            let mut seen: HashSet<Vec<u16>> = HashSet::new();
            runs(&quote, word_char, 4)
                .into_iter()
                .map(|(a, b)| quote[a..b].to_vec())
                .filter(|w| {
                    let low = lower(w);
                    let key = string(&low);
                    terms.contains(&key) && !FILLERS.contains(&key.as_str()) && seen.insert(low)
                })
                .collect()
        })
        .collect()
}

/// `contains(other, ignoreCase = true)`.
fn contains_ci(text: &[u16], other: &[u16]) -> bool {
    super::super::pattern::contains_ignoring_case(text, other)
}

struct Maker<'a> {
    sources: &'a [StudySource],
    rng: Random,
    pool: Vec<Challenge>,
}

impl Maker<'_> {
    fn add(&mut self, kind: &str, prompt: &[u16], choices: Vec<Vec<u16>>, right: &[u16], i: usize, why: &str) {
        let mut distinct: Vec<Vec<u16>> = Vec::new();
        for c in choices {
            if !distinct.contains(&c) {
                distinct.push(c);
            }
        }
        let options = self.rng.shuffled(&distinct);
        if let Some(at) = options.iter().position(|o| o == right)
            && options.len() >= 2
        {
            self.pool.push(challenge(kind, prompt, &options, vec![int(at)], i, why));
        }
    }

    fn gap(&mut self, i: usize, words: &[Vec<Vec<u16>>], frequency: &HashMap<Vec<u16>, usize>) {
        let s = &self.sources[i];
        let quote = u(&s.quote);
        let shuffled = self.rng.shuffled(&words[i]);
        let score = |w: &Vec<u16>| {
            usize::from(s.names.contains(&string(w))) * 6 + frequency.get(&lower(w)).copied().unwrap_or(0).min(4)
        };
        let mut key: Option<&Vec<u16>> = None;
        for w in &shuffled {
            if key.is_none_or(|k| score(w) > score(k)) {
                key = Some(w);
            }
        }
        let Some(key) = key.cloned() else { return };
        let edge = |cp: u32| word_char(cp);
        let gap = Regex::new(
            P::Seq(vec![P::NotAfter(edge), P::Lit(key.clone()), P::NotBefore(edge)]),
            0,
            Case::Ascii,
        )
        .replace(&quote, |_| u("_____"));
        let mut seen: HashSet<Vec<u16>> = HashSet::new();
        let others: Vec<Vec<u16>> = words
            .iter()
            .flatten()
            .filter(|w| !contains_ci(&quote, w) && seen.insert(lower(w)))
            .cloned()
            .collect();
        let mut distractors = self.rng.shuffled(&others);
        distractors.truncate(3);
        let quoted = |lead: &str| [u(lead), u("\n“"), gap.clone(), u("”")].concat();
        if distractors.len() >= 2 {
            distractors.push(key.clone());
            self.add(
                "Choice",
                &quoted("Which word belongs here?"),
                distractors,
                &key,
                i,
                &s.quote,
            );
        } else {
            self.pool.push(challenge(
                "Cloze",
                &quoted("Complete the passage"),
                &[key],
                vec![0],
                i,
                &s.quote,
            ));
        }
    }

    fn true_false(&mut self, i: usize, chapters: &[i32]) {
        let s = &self.sources[i];
        let test = if self.rng.next_boolean() {
            s.chapter
        } else {
            let others: Vec<i32> = chapters.iter().copied().filter(|&c| c != s.chapter).collect();
            self.rng.pick(&others)
        };
        let prompt = u(&format!("Is this excerpt from Chapter {test}?\n“{}”", s.quote));
        let why = format!("This passage comes from Chapter {}.", s.chapter);
        let right = i32::from(test != s.chapter);
        self.pool.push(challenge(
            "TrueFalse",
            &prompt,
            &[u("Yes"), u("No")],
            vec![right],
            i,
            &why,
        ));
    }

    fn attribution(&mut self, i: usize, names: &[String]) {
        let s = &self.sources[i];
        let quote = u(&s.quote);
        let Some(speaker) = s.names.iter().find(|n| says(n).contains(&quote)).cloned() else {
            return;
        };
        let after = |d: u16, missing: &[u16]| {
            quote
                .iter()
                .position(|&c| c == d)
                .map_or(missing.to_vec(), |at| quote[at + 1..].to_vec())
        };
        let before = |t: Vec<u16>, d: u16| t.iter().position(|&c| c == d).map_or(t.clone(), |at| t[..at].to_vec());
        let plain = after(u16::from(b'"'), &quote);
        let line = before(before(after(0x201C, &plain), 0x201D), u16::from(b'"'));
        let prompt = [u("Who says this?\n“"), line, u("”")].concat();
        let others: Vec<String> = names.iter().filter(|n| **n != speaker).cloned().collect();
        let mut choices: Vec<Vec<u16>> = self.rng.shuffled(&others).into_iter().take(3).map(|n| u(&n)).collect();
        choices.push(u(&speaker));
        self.add("Attribution", &prompt, choices, &u(&speaker), i, &s.quote);
    }

    fn order(&mut self, kind: &str, refs: &[usize]) {
        if refs.len() < 2 {
            return;
        }
        let mut shuffled = self.rng.shuffled(refs);
        if shuffled == refs {
            shuffled.reverse();
        }
        let src = self.sources;
        let task = if kind == "Match" {
            let list: Vec<String> = refs.iter().map(|&r| format!("Ch. {}", src[r].chapter)).collect();
            format!(
                "Match each line to its chapter, in this order\n{}",
                list.join("   ·   ")
            )
        } else {
            "Choose the passages in reading order.".to_owned()
        };
        let options: Vec<Vec<u16>> = shuffled
            .iter()
            .map(|&r| take(&u(&src[r].quote), 100).to_vec())
            .collect();
        let correct = refs
            .iter()
            .map(|r| int(shuffled.iter().position(|s| s == r).unwrap_or(0)))
            .collect();
        let why: Vec<String> = refs
            .iter()
            .map(|&r| format!("Ch. {}  {}", src[r].chapter, string(take(&u(&src[r].quote), 38))))
            .collect();
        self.pool.push(challenge(
            kind,
            &u(&task),
            &options,
            correct,
            refs[0],
            &why.join("  →  "),
        ));
    }
}

fn challenge(
    kind: &str,
    prompt: &[u16],
    options: &[Vec<u16>],
    correct: Vec<i32>,
    source: usize,
    why: &str,
) -> Challenge {
    Challenge {
        kind: kind.to_owned(),
        prompt: string(prompt),
        options: options.iter().map(|o| string(o)).collect(),
        correct,
        source,
        why: why.to_owned(),
        ai: false,
    }
}

/// `[“"][^”"]+[”"]\s*,?\s*(?:NAME (?:said|asked)|(?:said|asked) NAME)\b`.
fn says(name: &str) -> Regex {
    let open = |cp: u32| cp == 0x201C || cp == 0x22;
    let inside = |cp: u32| cp != 0x201D && cp != 0x22;
    let close = |cp: u32| cp == 0x201D || cp == 0x22;
    let verb = || alt(&["said", "asked"]);
    let name = || P::Lit(u(name));
    let space = || P::Lit(u(" "));
    Regex::new(
        P::Seq(vec![
            P::One(open),
            plus(P::One(inside)),
            P::One(close),
            star(P::One(|cp| u16::try_from(cp).is_ok_and(is_space))),
            opt(P::Lit(u(","))),
            spaces(0),
            P::Alt(vec![
                P::Seq(vec![name(), space(), verb()]),
                P::Seq(vec![verb(), space(), name()]),
            ]),
            P::Bound,
        ]),
        0,
        Case::Exact,
    )
}

/// The score `challenges` ranks a candidate by, against what is already picked.
fn rank(c: &Challenge, out: &[Challenge], weak: &[String], attempts: i32, correct: i32) -> i32 {
    let first = out.iter().all(|o| o.kind != c.kind);
    let mut score = if c.ai { 12 } else { 0 };
    if first && weak.contains(&c.kind) {
        score += 18;
    }
    if first {
        score += 11;
    }
    if out.iter().all(|o| o.source != c.source) {
        score += 7;
    }
    if out.last().is_some_and(|o| o.source == c.source) {
        score -= 7;
    }
    if attempts > 3 && correct * 4 >= attempts * 3 && ["Sequence", "Match", "Recall"].contains(&c.kind.as_str()) {
        score += 6;
    }
    score
}

/// `challenges(sources, emptyList(), count, record, rotation)`: questions from the sources' own words.
pub fn challenges(
    sources: &[StudySource],
    count: usize,
    weak: &[String],
    attempts: i32,
    correct: i32,
    rotation: i32,
) -> Vec<Challenge> {
    challenges_with(sources, Vec::new(), count, weak, attempts, correct, rotation)
}

/// `challenges` with the questions a model's lines made first in the pool: `written` comes before any drawn from
/// the sources' words, and making it uses none of the seeded draws.
pub(crate) fn challenges_with(
    sources: &[StudySource],
    written: Vec<Challenge>,
    count: usize,
    weak: &[String],
    attempts: i32,
    correct: i32,
    rotation: i32,
) -> Vec<Challenge> {
    let Some(first) = sources.first() else {
        return Vec::new();
    };
    let mut m = Maker {
        sources,
        rng: Random::new(hash_code(&u(&first.quote)).wrapping_add(rotation)),
        pool: written,
    };
    let mut chapters: Vec<i32> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for s in sources {
        if !chapters.contains(&s.chapter) {
            chapters.push(s.chapter);
        }
        for n in &s.names {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
    }
    let words = quiz_words(sources);
    let mut frequency: HashMap<Vec<u16>, usize> = HashMap::new();
    for w in words.iter().flatten() {
        *frequency.entry(lower(w)).or_default() += 1;
    }
    let indices: Vec<usize> = (0..sources.len()).collect();
    for i in m.rng.shuffled(&indices) {
        if kotlin::utf16_len(&sources[i].quote) < 15 {
            continue;
        }
        m.gap(i, &words, &frequency);
        if chapters.len() > 1 {
            m.true_false(i, &chapters);
        }
        m.attribution(i, &names);
    }
    let mut seen: HashSet<Vec<u16>> = HashSet::new();
    let unique: Vec<usize> = (0..sources.len())
        .filter(|&i| seen.insert(take(&u(&sources[i].quote), 100).to_vec()))
        .collect();
    let mut sequence: Vec<usize> = m.rng.shuffled(&unique).into_iter().take(3).collect();
    sequence.sort_unstable();
    m.order("Sequence", &sequence);
    let mut by_chapter: HashSet<i32> = HashSet::new();
    let matched: Vec<usize> = unique
        .iter()
        .copied()
        .filter(|&i| by_chapter.insert(sources[i].chapter))
        .take(3)
        .collect();
    m.order("Match", &matched);
    pick(m.pool, count, weak, attempts, correct)
}

/// The best-ranked questions, one at a time, alternating kinds and passages.
fn pick(pool: Vec<Challenge>, count: usize, weak: &[String], attempts: i32, correct: i32) -> Vec<Challenge> {
    let mut prompts: HashSet<String> = HashSet::new();
    let mut ranked: Vec<Challenge> = pool.into_iter().filter(|c| prompts.insert(c.prompt.clone())).collect();
    let mut out: Vec<Challenge> = Vec::new();
    let gapped = |k: &str| k == "Choice" || k == "Cloze";
    while out.len() < count && !ranked.is_empty() {
        let mut best = 0;
        for (i, c) in ranked.iter().enumerate() {
            if rank(c, &out, weak, attempts, correct) > rank(&ranked[best], &out, weak, attempts, correct) {
                best = i;
            }
        }
        let chosen = ranked.remove(best);
        ranked.retain(|c| !(c.source == chosen.source && gapped(&c.kind) && gapped(&chosen.kind)));
        out.push(chosen);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speakers_are_found_by_their_verbs() {
        assert!(says("Mara").contains(&u("“Stay close,” said Mara.")));
        assert!(says("Jory").contains(&u("\"Go\" Jory asked")));
        assert!(!says("Mara").contains(&u("Mara said nothing.")));
    }
}
