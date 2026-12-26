use std::collections::{HashMap, HashSet};

use super::{Challenge, StudySource};
use crate::rules::ask::terms::{runs, terms_of};
use crate::rules::pattern::{Case, P, Regex, alt, opt, plus, spaces, star};
use crate::rules::random::{Random, hash_code};
use crate::rules::text::{int, is_letter, is_space, lower, string, take, u};
use wordperch_core::utf16;

const FILLERS: &[&str] = &[
    "before", "after", "until", "while", "because", "again", "upon", "very", "behind", "even", "into", "that", "only",
    "more", "through", "them", "then", "from", "with", "first", "there", "this", "when", "what", "would",
];

fn word_char(cp: u32) -> bool {
    is_letter(cp) || cp == 0x2019 || cp == u32::from('\'') || cp == u32::from('-')
}

fn quiz_words(sources: &[StudySource]) -> Vec<Vec<Vec<u16>>> {
    sources
        .iter()
        .map(|s| {
            let quote = u(&s.quote);
            let terms: HashSet<String> = terms_of(&lower(&quote)).into_iter().collect();
            let mut seen: HashSet<Vec<u16>> = HashSet::new();
            runs(&quote, word_char, 4)
                .into_iter()
                .map(|(a, b)| quote.get(a..b).unwrap_or_default().to_vec())
                .filter(|w| {
                    let low = lower(w);
                    let key = string(&low);
                    terms.contains(&key) && !FILLERS.contains(&key.as_str()) && seen.insert(low)
                })
                .collect()
        })
        .collect()
}

fn contains_ci(text: &[u16], other: &[u16]) -> bool {
    crate::rules::pattern::contains_ignoring_case(text, other)
}

#[derive(Clone, Copy)]
pub(crate) struct Standing<'a> {
    pub(crate) weak: &'a [String],
    pub(crate) attempts: i32,
    pub(crate) correct: i32,
}

#[derive(Clone, Copy)]
struct Ask<'q> {
    kind: &'q str,
    prompt: &'q [u16],
    source: usize,
    why: &'q str,
}

struct Maker<'a> {
    sources: &'a [StudySource],
    rng: Random,
    pool: Vec<Challenge>,
}

impl Maker<'_> {
    fn add(&mut self, ask: Ask<'_>, choices: Vec<Vec<u16>>, right: &[u16]) {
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
            self.pool.push(challenge(
                ask.kind,
                ask.prompt,
                &options,
                vec![int(at)],
                ask.source,
                ask.why,
            ));
        }
    }

    fn gap(&mut self, i: usize, words: &[Vec<Vec<u16>>], frequency: &HashMap<Vec<u16>, usize>) {
        let (Some(s), Some(candidates)) = (self.sources.get(i), words.get(i)) else {
            return;
        };
        let quote = u(&s.quote);
        let shuffled = self.rng.shuffled(candidates);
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
            let prompt = quoted("Which word belongs here?");
            let ask = Ask {
                kind: "Choice",
                prompt: &prompt,
                source: i,
                why: &s.quote,
            };
            self.add(ask, distractors, &key);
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
        let Some(s) = self.sources.get(i) else {
            return;
        };
        let test = if self.rng.next_boolean() {
            s.chapter
        } else {
            let others: Vec<i32> = chapters.iter().copied().filter(|&c| c != s.chapter).collect();
            self.rng.pick(&others).unwrap_or(s.chapter)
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
        let Some(s) = self.sources.get(i) else {
            return;
        };
        let quote = u(&s.quote);
        let Some(speaker) = s.names.iter().find(|n| says(n).contains(&quote)).cloned() else {
            return;
        };
        let after = |d: u16, missing: &[u16]| {
            quote
                .iter()
                .position(|&c| c == d)
                .map_or(missing.to_vec(), |at| quote.get(at + 1..).unwrap_or_default().to_vec())
        };
        let before = |t: Vec<u16>, d: u16| {
            t.iter()
                .position(|&c| c == d)
                .map_or(t.clone(), |at| t.get(..at).unwrap_or_default().to_vec())
        };
        let plain = after(u16::from(b'"'), &quote);
        let line = before(before(after(0x201C, &plain), 0x201D), u16::from(b'"'));
        let prompt = [u("Who says this?\n“"), line, u("”")].concat();
        let others: Vec<String> = names.iter().filter(|n| **n != speaker).cloned().collect();
        let mut choices: Vec<Vec<u16>> = self.rng.shuffled(&others).into_iter().take(3).map(|n| u(&n)).collect();
        choices.push(u(&speaker));
        let ask = Ask {
            kind: "Attribution",
            prompt: &prompt,
            source: i,
            why: &s.quote,
        };
        self.add(ask, choices, &u(&speaker));
    }

    fn order(&mut self, kind: &str, refs: &[usize]) {
        let [first, _, ..] = *refs else {
            return;
        };
        let mut shuffled = self.rng.shuffled(refs);
        if shuffled == refs {
            shuffled.reverse();
        }
        let src = self.sources;
        let task = if kind == "Match" {
            let list: Vec<String> = refs
                .iter()
                .filter_map(|&r| src.get(r))
                .map(|s| format!("Ch. {}", s.chapter))
                .collect();
            format!(
                "Match each line to its chapter, in this order\n{}",
                list.join("   ·   ")
            )
        } else {
            "Choose the passages in reading order.".to_owned()
        };
        let options: Vec<Vec<u16>> = shuffled
            .iter()
            .filter_map(|&r| src.get(r))
            .map(|s| take(&u(&s.quote), 100).to_vec())
            .collect();
        let correct = refs
            .iter()
            .map(|r| int(shuffled.iter().position(|s| s == r).unwrap_or(0)))
            .collect();
        let why: Vec<String> = refs
            .iter()
            .filter_map(|&r| src.get(r))
            .map(|s| {
                let quote = string(take(&u(&s.quote), 38));
                if s.chapter > 0 {
                    format!("Ch. {}  {quote}", s.chapter)
                } else {
                    quote
                }
            })
            .collect();
        self.pool
            .push(challenge(kind, &u(&task), &options, correct, first, &why.join("  →  ")));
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

fn rank(c: &Challenge, out: &[Challenge], standing: Standing<'_>) -> i32 {
    let Standing {
        weak,
        attempts,
        correct,
    } = standing;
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

pub fn challenges(
    sources: &[StudySource],
    count: usize,
    weak: &[String],
    attempts: i32,
    correct: i32,
    rotation: i32,
) -> Vec<Challenge> {
    let standing = Standing {
        weak,
        attempts,
        correct,
    };
    computed(sources, count, standing, rotation)
}

pub(crate) fn computed(sources: &[StudySource], count: usize, standing: Standing<'_>, rotation: i32) -> Vec<Challenge> {
    let Some(first) = sources.first() else {
        return Vec::new();
    };
    let mut m = Maker {
        sources,
        rng: Random::new(hash_code(&u(&first.quote)).wrapping_add(rotation)),
        pool: Vec::new(),
    };
    let mut chapters: Vec<i32> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for s in sources {
        if s.chapter > 0 && !chapters.contains(&s.chapter) {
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
        if sources.get(i).is_none_or(|s| utf16::utf16_len(&s.quote) < 15) {
            continue;
        }
        m.gap(i, &words, &frequency);
        if chapters.len() > 1 && sources.get(i).is_some_and(|s| s.chapter > 0) {
            m.true_false(i, &chapters);
        }
        m.attribution(i, &names);
    }
    let mut seen: HashSet<Vec<u16>> = HashSet::new();
    let unique: Vec<usize> = sources
        .iter()
        .enumerate()
        .filter(|(_, s)| seen.insert(take(&u(&s.quote), 100).to_vec()))
        .map(|(i, _)| i)
        .collect();
    let mut sequence: Vec<usize> = m.rng.shuffled(&unique).into_iter().take(3).collect();
    sequence.sort_unstable();
    m.order("Sequence", &sequence);
    let mut by_chapter: HashSet<i32> = HashSet::new();
    let matched: Vec<usize> = unique
        .iter()
        .copied()
        .filter(|&i| {
            sources
                .get(i)
                .is_some_and(|s| s.chapter > 0 && by_chapter.insert(s.chapter))
        })
        .take(3)
        .collect();
    m.order("Match", &matched);
    pick(m.pool, count, standing)
}

pub(crate) fn pick(pool: Vec<Challenge>, count: usize, standing: Standing<'_>) -> Vec<Challenge> {
    let mut prompts: HashSet<String> = HashSet::new();
    let mut ranked: Vec<Challenge> = pool.into_iter().filter(|c| prompts.insert(c.prompt.clone())).collect();
    let mut out: Vec<Challenge> = Vec::new();
    let gapped = |k: &str| k == "Choice" || k == "Cloze";
    while out.len() < count && !ranked.is_empty() {
        let mut best = 0;
        let mut top = None;
        for (i, c) in ranked.iter().enumerate() {
            let score = rank(c, &out, standing);
            if top.is_none_or(|t| score > t) {
                best = i;
                top = Some(score);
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
