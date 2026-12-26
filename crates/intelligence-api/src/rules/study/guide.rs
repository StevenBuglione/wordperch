use std::collections::BTreeSet;

use super::super::ask::quiz::{Standing, computed, pick};
use super::super::ask::search::{echoes_instructions, ends_in_fragment, grounded, loosely_grounded};
use super::super::ask::{ask_subjects, ask_terms};
use super::super::pattern::{Regex, contains_ignoring_case, index_ignoring_case, same_ignoring_case};
use super::super::text::{index_of, lower, string, take, trim, trim_by, trim_end_by, u, unit_is_control};
use super::patterns::{
    custody, direction, explicit_cause, name_token, negative, purpose, quantity, reasoning, sentence_break,
    subject_word, time_words, transfer, uncertain,
};
use super::{Challenge, StudyBlock, StudyDraft, StudyLine, StudyPage, StudyRecord, StudyRequest, StudySource};
use wordperch_core::utf16;

pub type Compose = fn(&[&str], &[&str]) -> Option<(Vec<usize>, Vec<usize>)>;

fn split(r: &Regex, text: &[u16], limit: usize) -> Vec<Vec<u16>> {
    let mut found = r.find_all(text);
    if limit > 0 {
        found.truncate(limit - 1);
    }
    let mut out = Vec::with_capacity(found.len() + 1);
    let mut last = 0;
    for f in found {
        out.push(text.get(last..f.start).unwrap_or_default().to_vec());
        last = f.end;
    }
    out.push(text.get(last..).unwrap_or_default().to_vec());
    out
}

fn values(r: &Regex, text: &[u16]) -> Vec<Vec<u16>> {
    r.find_all(text)
        .into_iter()
        .map(|f| text.get(f.start..f.end).unwrap_or_default().to_vec())
        .collect()
}

fn equal_ignoring_case(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| same_ignoring_case(x, y))
}

fn custody_preserved(source: &[u16], answer: &[u16]) -> bool {
    if !custody().contains(source) {
        return true;
    }
    let held = values(transfer(), source);
    values(transfer(), answer)
        .iter()
        .all(|claim| held.iter().any(|h| equal_ignoring_case(h, claim)))
}

pub fn source_only_question(request: &StudyRequest, sources: &[StudySource]) -> Option<&'static str> {
    let last = sources.last()?;
    if request.mode != "explain" {
        return None;
    }
    let text = u(&last.quote);
    let cause = || explicit_cause().contains(&text);
    if direction().contains(&text) {
        Some("What is the text asking someone to do?")
    } else if request.lens == "context" && sources.len() == 1 {
        Some("There’s no earlier passage here. What does this one establish?")
    } else if request.lens == "people" && !cause() && !purpose().contains(&text) {
        Some("Which actions can you see? What would you need to know to explain them?")
    } else if request.lens == "reason" && !cause() && !reasoning().contains(&text) {
        Some("What does the passage tell you, and what does it leave unexplained?")
    } else {
        None
    }
}

fn preserves_details(line: &[u16], quote: &[u16]) -> bool {
    if direction().contains(line) || !custody_preserved(quote, line) {
        return false;
    }
    let quantities = values(quantity(), quote);
    if values(quantity(), line).iter().any(|q| !quantities.contains(q)) {
        return false;
    }
    if line.last() == Some(&u16::from(b'?')) {
        let why = line.get(..4).is_some_and(|head| equal_ignoring_case(head, &u("why ")));
        return !why || explicit_cause().contains(quote);
    }
    if negative().contains(line) != negative().contains(quote) {
        return false;
    }
    if !sentence_break(false).contains(quote) {
        if uncertain().contains(quote) && !uncertain().contains(line) {
            return false;
        }
        if time_words().contains(quote) && !time_words().contains(line) {
            return false;
        }
    }
    let names = values(name_token(), quote);
    let mut ordered: Vec<Vec<u16>> = Vec::new();
    for n in values(name_token(), line) {
        if names.contains(&n) && !ordered.contains(&n) {
            ordered.push(n);
        }
    }
    if ordered.len() < 2 {
        return true;
    }
    let mut mentioned: Vec<Vec<u16>> = Vec::new();
    for n in names {
        if ordered.contains(&n) && !mentioned.contains(&n) {
            mentioned.push(n);
        }
    }
    ordered == mentioned
}

const SUBJECT_WORDS: [&str; 9] = ["In", "This", "Here", "Which", "What", "Why", "How", "The", "A"];

pub fn supported_study_text(line: &str, quote: &str) -> bool {
    let (l, q) = (u(line), u(quote));
    let question = l.last() == Some(&u16::from(b'?'));
    if !(5..=420).contains(&l.len())
        || l.iter().any(|&c| unit_is_control(c))
        || echoes_instructions(&l)
        || !(if question {
            loosely_grounded(&l, &q)
        } else {
            grounded(&l, &q)
        })
        || ends_in_fragment(&l, &q)
        || index_of(&l, &u("://")).is_some()
    {
        return false;
    }
    if values(time_words(), &l).iter().any(|t| !contains_ignoring_case(&q, t)) {
        return false;
    }
    if !preserves_details(&l, &q) {
        return false;
    }
    let words: BTreeSet<Vec<u16>> = values(subject_word(), &q).iter().map(|w| lower(w)).collect();
    ask_subjects(line).iter().all(|name| {
        name.split(' ')
            .all(|w| words.contains(&lower(&u(w))) || SUBJECT_WORDS.contains(&w))
    })
}

fn quote_marks(c: u16) -> bool {
    matches!(c, 0x22 | 0x201C | 0x201D | 0x2E | 0x2C)
}

const TRAILING: [&str; 16] = [
    "of", "the", "a", "an", "to", "and", "on", "with", "by", "in", "for", "was", "were", "before", "after", "until",
];

fn quoted_detail(suggestion: &str, quote: &str) -> Option<String> {
    let q = u(quote);
    if direction().contains(&q) {
        return None;
    }
    let trimmed = u(utf16::trim(suggestion));
    let words = split(super::patterns::spaces_run(), take(&trimmed, 148), 0);
    if let [only] = words.as_slice() {
        let term = trim_by(only, quote_marks);
        if term.len() < 4 || ask_terms(&string(term)).is_empty() {
            return None;
        }
        let sentences = split(sentence_break(false), &q, 0);
        if sentences.len() < 2 {
            return None;
        }
        let mut hits = sentences
            .iter()
            .filter(|s| values(subject_word(), s).iter().any(|w| equal_ignoring_case(w, term)));
        let (Some(single), None) = (hits.next(), hits.next()) else {
            return None;
        };
        return ((12..=100).contains(&single.len()) && ask_terms(&string(single)).len() >= 2).then(|| string(single));
    }
    let end = trim_end_by(&q, |c| matches!(c, 0x2E | 0x21 | 0x3F)).len();
    for length in (2..=words.len().min(6)).rev() {
        for part in words.windows(length) {
            let joined: Vec<&[u16]> = part.iter().map(Vec::as_slice).collect();
            let whole = super::super::text::join(&joined, " ");
            let needle = trim_by(&whole, quote_marks);
            let terms = ask_terms(&string(needle));
            if !(4..=100).contains(&needle.len())
                || needle.len() >= end
                || terms.len() < 2
                || !terms.iter().any(|t| utf16::utf16_len(t) >= 4 && t != "chapter")
            {
                continue;
            }
            let last = needle
                .iter()
                .rposition(|&c| c == u16::from(b' '))
                .map_or(needle, |i| needle.get(i + 1..).unwrap_or_default());
            if TRAILING.iter().any(|w| u(w) == lower(last)) {
                continue;
            }
            let Some(i) = index_ignoring_case(&q, needle, 0) else {
                continue;
            };
            let edge = |at: Option<usize>| {
                at.and_then(|a| q.get(a))
                    .is_some_and(|&c| utf16::unit_is_letter_or_digit(c))
            };
            if edge(i.checked_sub(1)) || edge(Some(i + needle.len())) {
                continue;
            }
            return q.get(i..i + needle.len()).map(string);
        }
    }
    None
}

#[derive(Debug, Clone, Copy)]
pub struct Progress<'a> {
    pub record: &'a StudyRecord,
    pub rotation: i32,
    pub numbered: bool,
}

impl<'a> Progress<'a> {
    #[inline]
    pub const fn new(record: &'a StudyRecord, rotation: i32) -> Self {
        Self {
            record,
            rotation,
            numbered: true,
        }
    }

    #[must_use]
    pub const fn numbered(self, numbered: bool) -> Self {
        Self { numbered, ..self }
    }
}

pub fn build_study_page(
    request: &StudyRequest,
    up_to: Option<i32>,
    sources: &[StudySource],
    draft: Option<&StudyDraft>,
    progress: Progress<'_>,
    compose: Compose,
) -> StudyPage {
    let build = |d: Option<&StudyDraft>| compose_study_page(request, up_to, sources, d, progress, compose);
    let Some(draft) = draft else {
        return build(None);
    };
    let usable = |items: &[StudyLine]| {
        let page = build(Some(&StudyDraft { items: items.to_vec() }));
        (page.generated() && super::passed(&page)).then_some(page)
    };
    let offered = draft.items.get(..12).unwrap_or(&draft.items);
    let mut kept: Vec<StudyLine> = offered
        .iter()
        .filter(|line| usable(std::slice::from_ref(*line)).is_some())
        .cloned()
        .collect();
    let mut written = usable(&kept);
    while written.is_none() && kept.pop().is_some() {
        written = usable(&kept);
    }
    let accepted = written.is_some();
    let mut shown = written.unwrap_or_else(|| build(Some(&StudyDraft::default())));
    if request.mode != "recap" {
        return shown;
    }
    let withheld = if accepted {
        offered
            .iter()
            .filter(|line| {
                sources
                    .get(line.source)
                    .is_none_or(|r| !supported_study_text(utf16::trim(&line.point), &r.quote))
            })
            .count()
    } else {
        offered.len()
    };
    shown.withheld = i32::try_from(withheld).unwrap_or(i32::MAX);
    shown
}

fn approved_lines(request: &StudyRequest, sources: &[StudySource], items: &[StudyLine]) -> Vec<StudyLine> {
    let quiz = request.mode == "quiz";
    let explain = request.mode == "explain";
    let mut seen: Vec<Vec<u16>> = Vec::new();
    let mut candidates: Vec<StudyLine> = Vec::new();
    for line in items.iter().take(12) {
        let mut line = line.clone();
        if explain {
            let first = split(sentence_break(false), &u(&line.point), 2)
                .into_iter()
                .next()
                .unwrap_or_default();
            line.point = string(trim(&first));
        }
        let Some(r) = sources.get(line.source) else { continue };
        let ok = if quiz {
            supported_study_text(utf16::trim(&line.prompt), &r.quote)
        } else {
            let point = u(&line.point);
            let stripped = trim_end_by(trim(&point), |c| matches!(c, 0x2E | 0x21 | 0x3F));
            !utf16::is_blank(&line.point)
                && super::super::text::trim_end(&point).last() != Some(&u16::from(b'?'))
                && !contains_ignoring_case(&u(&r.quote), stripped)
                && supported_study_text(utf16::trim(&line.point), &r.quote)
        };
        let key = lower(&u(utf16::trim(if quiz { &line.prompt } else { &line.point })));
        if ok && !seen.contains(&key) {
            seen.push(key);
            candidates.push(line);
        }
    }
    if explain && let Some(last) = sources.last() {
        let words: BTreeSet<String> = ask_terms(&last.quote).into_iter().collect();
        let score = |l: &StudyLine| ask_terms(&l.point).iter().filter(|t| words.contains(*t)).count();
        candidates.sort_by_key(|l| std::cmp::Reverse(score(l)));
    }
    let mut by_source: Vec<StudyLine> = Vec::new();
    for line in candidates {
        if by_source.iter().all(|l| l.source != line.source) {
            by_source.push(line);
        }
    }
    if request.mode != "recap" {
        return by_source;
    }
    let mut keys: Vec<BTreeSet<String>> = Vec::new();
    let mut out = Vec::new();
    for line in by_source {
        let key: BTreeSet<String> = ask_terms(&line.point)
            .into_iter()
            .filter(|t| !["again", "still", "then"].contains(&t.as_str()))
            .collect();
        if !keys.contains(&key) {
            keys.push(key);
            out.push(line);
        }
    }
    out
}

fn written_questions(sources: &[StudySource], lines: &[StudyLine]) -> Vec<Challenge> {
    let mut out = Vec::new();
    for line in lines {
        let Some(source) = sources.get(line.source) else {
            continue;
        };
        let question = u(utf16::trim(&line.prompt));
        if !(8..=190).contains(&question.len())
            || question.last() != Some(&u16::from(b'?'))
            || !supported_study_text(&string(&question), &source.quote)
        {
            continue;
        }
        let quote = u(&source.quote);
        let answer = u(utf16::trim(&line.answer));
        let support = trim_by(&answer, |c| matches!(c, 0x201C | 0x201D | 0x22 | 0x2E | 0x20));
        if support.len() < 2 {
            continue;
        }
        let Some(at) = index_ignoring_case(&quote, support, 0) else {
            continue;
        };
        let why = question
            .get(..4)
            .is_some_and(|head| equal_ignoring_case(head, &u("why ")));
        if contains_ignoring_case(&question, support) {
            continue;
        }
        let kind = if !why {
            "Recall"
        } else if line.component == "Motivation" {
            "Motivation"
        } else {
            "Cause"
        };
        out.push(Challenge {
            kind: kind.into(),
            prompt: string(&question),
            options: vec![string(take(quote.get(at..).unwrap_or_default(), support.len()))],
            correct: vec![0],
            source: line.source,
            why: source.quote.clone(),
            ai: true,
        });
    }
    out
}

fn cards(
    request: &StudyRequest,
    sources: &[StudySource],
    items: Option<&[StudyLine]>,
    approved: &[StudyLine],
    asked: Option<&str>,
) -> Vec<StudyBlock> {
    let explain = request.mode == "explain";
    let last = sources.len() - 1;
    let all: Vec<usize> = (0..sources.len()).collect();
    let points: Vec<&StudyLine> = if explain {
        approved.iter().filter(|l| l.source == last).collect()
    } else {
        let mut sorted: Vec<&StudyLine> = approved.iter().collect();
        sorted.sort_by_key(|l| l.source);
        sorted
    };
    let max = match (explain, request.depth.as_str()) {
        (true, _) => 3,
        (false, "quick") => 2,
        (false, "deep") => 10,
        _ => 5,
    };
    let mut cards: Vec<StudyBlock> = Vec::new();
    for item in points.iter().take(max) {
        let kind = if super::EXPLANATORY.contains(&item.component.as_str()) {
            item.component.as_str()
        } else if explain {
            "Meaning"
        } else {
            "Recap"
        };
        cards.push(StudyBlock::new(kind, vec![item.source], utf16::trim(&item.point), true));
    }
    if explain && cards.is_empty() {
        let detail = sources.get(last).and_then(|focus| {
            items
                .unwrap_or_default()
                .iter()
                .filter(|l| l.source == last)
                .find_map(|l| quoted_detail(&l.answer, &focus.quote))
        });
        if let Some(detail) = detail {
            cards.push(StudyBlock::new("Detail", vec![last], &detail, true));
        }
    }
    if cards.is_empty() && items.is_some() {
        return cards;
    }
    if cards.is_empty() {
        let focus = if explain {
            vec![last]
        } else {
            all.get(all.len().saturating_sub(max)..).unwrap_or_default().to_vec()
        };
        for (i, source) in focus.into_iter().filter_map(|i| sources.get(i).map(|s| (i, s))) {
            cards.push(StudyBlock::new("Evidence", vec![i], &source.quote, false));
        }
    }
    let question = (explain && items.is_none()).then(|| asked.unwrap_or_else(|| lens_question(request, sources)));
    supporting(&mut cards, request, sources, &points, question);
    cards
}

fn lens_question(request: &StudyRequest, sources: &[StudySource]) -> &'static str {
    match request.lens.as_str() {
        "context" if sources.len() > 1 => "What changes between these passages?",
        "context" => "What does this passage establish?",
        "terms" => "Which word is most important to the meaning of this passage?",
        "people" => "Whose perspective do these words suggest?",
        "reason" => "Which detail supports the main idea here?",
        "simple" => "How would you put these words in your own words?",
        "analogy" => "What image do these words bring to mind?",
        _ => "Which detail in this passage matters most?",
    }
}

fn supporting(
    cards: &mut Vec<StudyBlock>,
    request: &StudyRequest,
    sources: &[StudySource],
    points: &[&StudyLine],
    asked: Option<&str>,
) {
    let explain = request.mode == "explain";
    let all: Vec<usize> = (0..sources.len()).collect();
    let last = sources.len() - 1;
    if sources.len() > 1 {
        cards.push(if explain {
            StudyBlock::new("Contrast", all.get(..last).unwrap_or_default().to_vec(), "", false)
        } else {
            StudyBlock::new("Timeline", all.clone(), "", false)
        });
    }
    let named: Vec<usize> = indices_where(sources, |s| !s.names.is_empty());
    if !named.is_empty() {
        cards.push(StudyBlock::new("Characters", named, "", false));
    }
    let linked: Vec<usize> = indices_where(sources, |s| s.names.len() >= 2);
    if !linked.is_empty() {
        cards.push(StudyBlock::new("Connections", linked, "", false));
    }
    let marked: Vec<usize> = indices_where(sources, |s| s.highlighted);
    if !marked.is_empty() && !explain {
        cards.push(StudyBlock::new("Highlights", marked, "", false));
    }
    let prompt = points.iter().find(|item| {
        let Some(source) = sources.get(item.source) else {
            return false;
        };
        let quote = &source.quote;
        item.prompt.ends_with('?')
            && supported_study_text(&item.prompt, quote)
            && (!explain
                || (!utf16::is_blank(&item.answer) && contains_ignoring_case(&u(quote), &u(utf16::trim(&item.answer)))))
    });
    if let Some(prompt) = prompt {
        cards.push(StudyBlock::new("Question", vec![prompt.source], &prompt.prompt, true));
    } else if let Some(question) = asked {
        cards.push(StudyBlock::new("Question", vec![last], question, false));
    }
}

fn indices_where(sources: &[StudySource], test: impl Fn(&StudySource) -> bool) -> Vec<usize> {
    sources
        .iter()
        .enumerate()
        .filter(|(_, s)| test(s))
        .map(|(i, _)| i)
        .collect()
}

fn compose_study_page(
    request: &StudyRequest,
    up_to: Option<i32>,
    sources: &[StudySource],
    draft: Option<&StudyDraft>,
    progress: Progress<'_>,
    compose: Compose,
) -> StudyPage {
    let Progress {
        record,
        rotation,
        numbered,
    } = progress;
    let mut page = StudyPage {
        up_to,
        chapter: request.chapter,
        sources: sources.to_vec(),
        record: record.clone(),
        from: request.from,
        person: request.person.clone(),
        ..StudyPage::of(&request.mode)
    };
    if sources.is_empty() {
        page.message = Some(if request.note_id.is_some() {
            "Read through this highlight to explore its context.".to_owned()
        } else if let Some(person) = &request.person {
            format!("Nothing you’ve read so far names {person}. Try the book’s own order.")
        } else {
            "Read a little more to unlock this review.".to_owned()
        });
        return page;
    }
    let asked = source_only_question(request, sources);
    let items = draft.map(|d| d.items.as_slice());
    let approved = approved_lines(request, sources, items.unwrap_or_default());
    let (blocks, questions) = if request.mode == "quiz" {
        let count = usize::try_from(request.count).unwrap_or(0);
        let standing = Standing {
            weak: &record.weak,
            attempts: record.attempts,
            correct: record.correct,
        };
        let made = if items.is_some() {
            pick(written_questions(sources, &approved), count, standing)
        } else {
            let named = |source: &StudySource| StudySource {
                chapter: if numbered { source.chapter } else { 0 },
                ..source.clone()
            };
            let named: Vec<StudySource> = sources.iter().map(named).collect();
            computed(&named, count, standing, rotation)
        };
        (Vec::new(), made)
    } else {
        (cards(request, sources, items, &approved, asked), Vec::new())
    };
    let kinds: Vec<&str> = blocks.iter().map(|b| b.kind.as_str()).collect();
    let asks: Vec<&str> = questions.iter().map(|q| q.kind.as_str()).collect();
    let (block_order, question_order) =
        compose(&kinds, &asks).unwrap_or_else(|| ((0..blocks.len()).collect(), (0..questions.len()).collect()));
    page.blocks = block_order.into_iter().filter_map(|i| blocks.get(i).cloned()).collect();
    page.questions = question_order
        .into_iter()
        .filter_map(|i| questions.get(i).cloned())
        .collect();
    if !page.questions.is_empty() {
        page.requested = Some(request.count);
    } else if page.blocks.is_empty() && items.is_none() {
        page.message = Some("This passage is too short for a useful quiz.".to_owned());
    }
    page
}
