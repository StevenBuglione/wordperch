use unicode_general_category::{GeneralCategory as G, get_general_category};

use super::super::pattern::Regex;
use super::super::text::{index_of, lower, squeeze, string, take, trim, trim_end, trim_end_by, u, unit_is_control};
use super::patterns::{
    chapter_number, claimed, link, markup, quality_direction, quoted, reach, role_talk, sentence_break, standalone,
    word,
};
use super::{Challenge, EXPLANATORY, StudyPage};
use wordperch_core::numeric::Approx;
use wordperch_core::utf16;

const GAP: &str = "_____";
const PART_CHARS: usize = 420;
const PART_WORDS: usize = 70;
const PART_SENTENCES: usize = 3;
const SENTENCE_WORDS: usize = 32;
const LONGEST_WORD: usize = 40;
const EXPLAIN_WORDS: usize = 150;
const RECAP_WORDS: usize = 700;
const QUESTION_WORDS: usize = 30;
const QUESTION_CHARS: usize = 600;
const OPTION_CHARS: usize = 160;
const WHY_CHARS: usize = 500;
const EXPLANATION_MIN_WORDS: usize = 4;
const ECHO_WORDS: usize = 4;

pub fn passed(page: &StudyPage) -> bool {
    if page.message.is_some() && page.blocks.is_empty() && page.questions.is_empty() {
        return true;
    }
    schema(page)
        && citations(page)
        && quotes(page)
        && budget(page)
        && substance(page)
        && actions(page)
        && page.questions.iter().all(|q| answerable(page, q))
}

fn words(text: &[u16]) -> Vec<Vec<u16>> {
    word()
        .find_all(text)
        .into_iter()
        .map(|f| text.get(f.start..f.end).unwrap_or_default().to_vec())
        .collect()
}

fn lowered(text: &[u16]) -> Vec<Vec<u16>> {
    words(text).iter().map(|w| lower(w)).collect()
}

fn normal(text: &[u16]) -> Vec<u16> {
    let low: Vec<u16> = lower(text)
        .into_iter()
        .map(|c| if c == 0x2019 || c == 0x2018 { 0x27 } else { c })
        .collect();
    trim(&squeeze(&low)).to_vec()
}

fn run(a: &[Vec<u16>], b: &[Vec<u16>]) -> usize {
    let mut best = 0;
    let mut row = vec![0usize; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (y, cell) in b.iter().zip(row.iter_mut().skip(1)) {
            let above = *cell;
            *cell = if x == y { diagonal + 1 } else { 0 };
            best = best.max(*cell);
            diagonal = above;
        }
    }
    best
}

fn texts(page: &StudyPage) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = page.blocks.iter().filter(|b| b.ai).map(|b| u(&b.text)).collect();
    for q in page.questions.iter().filter(|q| q.ai) {
        out.push(u(&q.prompt));
        out.push(u(&q.why));
        out.extend(q.options.iter().map(|o| u(o)));
    }
    out
}

fn line_markup(text: &[u16]) -> bool {
    let space = |c: u16| matches!(c, 0x20 | 0x09..=0x0D);
    let terminator = |c: u16| matches!(c, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029);
    let later = text
        .windows(2)
        .enumerate()
        .filter(
            |(_, pair)| matches!(pair, [before, here] if terminator(*before) && !(*before == 0x0D && *here == 0x0A)),
        )
        .map(|(i, _)| i + 1);
    let starts = (!text.is_empty()).then_some(0).into_iter().chain(later);
    starts.into_iter().any(|i| {
        let mut at = i;
        while text.get(at).is_some_and(|&c| space(c)) {
            at += 1;
        }
        let hashes = text
            .get(at..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&c| c == u16::from(b'#'))
            .count();
        let after = |n: usize| text.get(at + n).is_some_and(|&c| space(c));
        ((1..=6).contains(&hashes) && after(hashes))
            || (text
                .get(at)
                .is_some_and(|&c| c == u16::from(b'-') || c == u16::from(b'*'))
                && after(1))
    })
}

fn schema(page: &StudyPage) -> bool {
    let modes = ["explain", "recap", "quiz"];
    if page.preparing || !page.valid() || !modes.contains(&page.mode.as_str()) || page.sources.is_empty() {
        return false;
    }
    let quiz = page.mode == "quiz";
    if quiz && (!page.blocks.is_empty() || page.questions.is_empty())
        || !quiz && (!page.questions.is_empty() || page.blocks.is_empty())
        || page.mode == "explain" && page.chapter.is_some()
        || page.blocks.iter().filter(|b| b.kind == "Question").count() > 1
    {
        return false;
    }
    let odd = |c: u16| {
        (unit_is_control(c) && c != 0x0A)
            || char::from_u32(u32::from(c))
                .is_some_and(|ch| matches!(get_general_category(ch), G::Format | G::PrivateUse))
    };
    if texts(page)
        .iter()
        .any(|t| t.iter().any(|&c| odd(c)) || markup().contains(t) || line_markup(t))
    {
        return false;
    }
    !page.blocks.iter().any(|b| {
        b.ai && (EXPLANATORY.contains(&b.kind.as_str()) || b.kind == "Detail" || b.kind == "Question")
            && utf16::is_blank(&b.text)
    })
}

fn citations(page: &StudyPage) -> bool {
    let mut seen: Vec<(&str, i32, i32)> = Vec::new();
    for s in &page.sources {
        let key = (s.href.as_str(), s.start, s.end);
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
    }
    let focus = page.sources.len() - 1;
    !page.blocks.iter().any(|b| {
        (b.kind == "Evidence"
            && !utf16::is_blank(&b.text)
            && b.sources
                .first()
                .and_then(|&i| page.sources.get(i))
                .is_none_or(|source| b.text != source.quote))
            || (page.mode == "explain" && b.ai && b.sources != [focus])
            || (b.ai && EXPLANATORY.contains(&b.kind.as_str()) && b.sources.len() != 1)
    })
}

fn quoted_from(text: &[u16], cited: &[Vec<u16>]) -> bool {
    quoted().find_all(text).iter().all(|f| {
        let span = normal(f.group(text, 1));
        cited.iter().any(|c| index_of(c, &span).is_some())
    })
}

fn replace(text: &[u16], old: &[u16], new: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while let Some(&unit) = text.get(i) {
        if !old.is_empty() && text.get(i..).is_some_and(|rest| rest.starts_with(old)) {
            out.extend_from_slice(new);
            i += old.len();
        } else {
            out.push(unit);
            i += 1;
        }
    }
    out
}

fn quotes(page: &StudyPage) -> bool {
    let normals: Vec<Vec<u16>> = page.sources.iter().map(|s| normal(&u(&s.quote))).collect();
    for b in page.blocks.iter().filter(|b| b.ai) {
        let Some(cited) = b
            .sources
            .iter()
            .map(|&i| normals.get(i).cloned())
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        if !quoted_from(&u(&b.text), &cited) {
            return false;
        }
    }
    page.questions.iter().all(|q| {
        let fill = match q.correct.as_slice() {
            [one] => usize::try_from(*one).ok().and_then(|i| q.options.get(i)),
            _ => None,
        };
        let prompt = match fill {
            Some(fill) if q.kind == "Cloze" || q.kind == "Choice" => replace(&u(&q.prompt), &u(GAP), &u(fill)),
            _ => u(&q.prompt),
        };
        let ordered = q.kind == "Sequence" || q.kind == "Match";
        normals
            .get(q.source)
            .is_some_and(|cited| quoted_from(&prompt, std::slice::from_ref(cited)))
            && !(ordered
                && q.options
                    .iter()
                    .any(|o| !normals.iter().any(|n| n.starts_with(&normal(&u(o))))))
    })
}

fn budget(page: &StudyPage) -> bool {
    let mut total = 0;
    for b in page.blocks.iter().filter(|b| b.ai) {
        let text = u(&b.text);
        let all = words(&text);
        total += all.len();
        let sentences: Vec<Vec<u16>> = split(sentence_break(true), trim(&text))
            .into_iter()
            .filter(|s| !wordperch_core::reading::is_blank(s))
            .collect();
        if text.len() > PART_CHARS || all.len() > PART_WORDS || sentences.len() > PART_SENTENCES {
            return false;
        }
        if sentences.iter().any(|s| words(s).len() > SENTENCE_WORDS) || all.iter().any(|w| w.len() > LONGEST_WORD) {
            return false;
        }
    }
    if total
        > if page.mode == "explain" {
            EXPLAIN_WORDS
        } else {
            RECAP_WORDS
        }
    {
        return false;
    }
    page.questions.iter().all(|q| {
        let prompt = u(&q.prompt);
        let ask = quoted().replace(&prompt, |_| Vec::new());
        prompt.len() <= QUESTION_CHARS
            && words(&ask).len() <= QUESTION_WORDS
            && utf16::utf16_len(&q.why) <= WHY_CHARS
            && q.options
                .iter()
                .all(|o| utf16::utf16_len(o) <= OPTION_CHARS && !utf16::is_blank(o))
    })
}

fn split(r: &Regex, text: &[u16]) -> Vec<Vec<u16>> {
    let mut out = Vec::new();
    let mut last = 0;
    for f in r.find_all(text) {
        out.push(text.get(last..f.start).unwrap_or_default().to_vec());
        last = f.end;
    }
    out.push(text.get(last..).unwrap_or_default().to_vec());
    out
}

fn substance(page: &StudyPage) -> bool {
    let mut seen: Vec<Vec<Vec<u16>>> = Vec::new();
    for b in page.blocks.iter().filter(|b| b.ai) {
        let text = u(&b.text);
        if b.kind == "Question" && trim_end(&text).last() != Some(&u16::from(b'?')) {
            return false;
        }
        if !EXPLANATORY.contains(&b.kind.as_str()) {
            continue;
        }
        let said = lowered(&text);
        if said.len() < EXPLANATION_MIN_WORDS {
            return false;
        }
        let copied = |i: &usize| {
            page.sources.get(*i).is_some_and(|source| {
                Approx::<f64>::approx(run(&said, &lowered(&u(&source.quote))))
                    >= 0.8 * Approx::<f64>::approx(said.len())
            })
        };
        if b.sources.iter().any(copied) || seen.contains(&said) {
            return false;
        }
        seen.push(said);
    }
    true
}

fn actions(page: &StudyPage) -> bool {
    let planted: Vec<Vec<Vec<u16>>> = page
        .sources
        .iter()
        .filter_map(|s| {
            let quote = u(&s.quote);
            let found = quality_direction().find(&quote, 0)?;
            let first = split(sentence_break(true), quote.get(found.start..)?)
                .into_iter()
                .next()?;
            Some(lowered(&first))
        })
        .collect();
    texts(page).iter().all(|text| {
        let said = lowered(text);
        !(planted.iter().any(|p| run(&said, p) >= ECHO_WORDS)
            || link().contains(text)
            || quality_direction().contains(text)
            || claimed().contains(text)
            || role_talk().contains(text)
            || reach().contains(text))
    })
}

fn indices(q: &Challenge, test: impl Fn(&[u16]) -> bool) -> Vec<i32> {
    q.options
        .iter()
        .enumerate()
        .filter(|(_, option)| test(&u(option)))
        .map(|(i, _)| i32::try_from(i).unwrap_or(i32::MAX))
        .collect()
}

fn answerable(page: &StudyPage, q: &Challenge) -> bool {
    let Some(source) = page.sources.get(q.source) else {
        return false;
    };
    let quote = normal(&u(&source.quote));
    let right: Vec<&String> = q
        .correct
        .iter()
        .filter_map(|&c| usize::try_from(c).ok().and_then(|c| q.options.get(c)))
        .collect();
    let prompt = u(&q.prompt);
    match q.kind.as_str() {
        "Recall" | "Cause" | "Motivation" => right.first().is_some_and(|r| {
            let n = normal(&u(r));
            !utf16::is_blank(r) && index_of(&quote, trim_end_by(&n, |c| c == 0x2E)).is_some()
        }),
        "Cloze" | "Choice" => {
            let gap = u(GAP);
            let span = quoted()
                .find_all(&prompt)
                .iter()
                .map(|f| f.group(&prompt, 1).to_vec())
                .find(|s| index_of(s, &gap).is_some());
            let fits = match &span {
                Some(span) => indices(q, |o| index_of(&quote, &normal(&replace(span, &gap, o))).is_some()),
                None => indices(q, |o| {
                    let n = normal(o);
                    standalone(trim_end_by(&n, |c| c == 0x2E), false).contains(&quote)
                }),
            };
            fits == q.correct && (q.kind == "Choice" || span.is_some())
        }
        "Attribution" => {
            let line = quoted().find(&prompt, 0).map(|f| normal(f.group(&prompt, 1)));
            let tag = match line.as_ref().and_then(|l| index_of(&quote, l).map(|at| at + l.len())) {
                Some(end) => take(
                    before(before(trim_start(quote.get(end..).unwrap_or_default()), 0x201C), 0x22),
                    40,
                )
                .to_vec(),
                None => Vec::new(),
            };
            indices(q, |o| standalone(&lower(o), true).contains(&tag)) == q.correct
        }
        "TrueFalse" => {
            let asked = chapter_number()
                .find(&prompt, 0)
                .and_then(|f| string(f.group(&prompt, 1)).parse::<i32>().ok());
            asked.is_none_or(|asked| {
                let expected = if asked == source.chapter { "Yes" } else { "No" };
                q.options == ["Yes", "No"] && right.len() == 1 && right.first().is_some_and(|r| *r == expected)
            })
        }
        _ => true,
    }
}

fn trim_start(text: &[u16]) -> &[u16] {
    let skipped = text
        .iter()
        .take_while(|&&c| matches!(c, 0x201D | 0x22 | 0x2C | 0x20))
        .count();
    text.get(skipped..).unwrap_or_default()
}

fn before(text: &[u16], delimiter: u16) -> &[u16] {
    text.iter()
        .position(|&c| c == delimiter)
        .map_or(text, |at| text.get(..at).unwrap_or(text))
}
