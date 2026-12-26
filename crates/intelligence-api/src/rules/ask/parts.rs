use std::collections::HashMap;

use serde::Serialize;

use super::super::book_names::BookNames;
use super::super::pattern::{Case, P, Regex, digit, lit, plus};
use super::super::random::{Random, hash_code};
use super::super::scope::{Note, Scope};
use super::super::text::{contains, lower, string, u};
use super::AskNote;
use super::plan::{QuizItem, plan_quiz, plan_reading};
use super::terms::ask_subjects;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskTab {
    pub name: String,
    pub entries: Vec<AskEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskEntry {
    pub term: String,
    pub detail: String,
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskBar {
    pub label: String,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskPart {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub caption: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub tabs: Vec<AskTab>,
    pub bars: Vec<AskBar>,
    pub notes: Vec<AskNote>,
    pub quiz: Vec<QuizItem>,
}

impl AskPart {
    pub fn new(id: &str, kind: &str, title: impl Into<String>, caption: impl Into<String>) -> Self {
        Self {
            id: id.to_owned(),
            kind: kind.to_owned(),
            title: title.into(),
            caption: Some(caption.into()),
            columns: Vec::new(),
            rows: Vec::new(),
            tabs: Vec::new(),
            bars: Vec::new(),
            notes: Vec::new(),
            quiz: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameStat {
    pub name: String,
    pub kind: &'static str,
    pub total: i32,
    pub first_chapter: i32,
    pub per_chapter: Vec<(i32, i32)>,
}

impl NameStat {
    fn in_chapter(&self, chapter: i32) -> Option<i32> {
        self.per_chapter.iter().find(|&&(c, _)| c == chapter).map(|&(_, n)| n)
    }
}

pub fn name_stats(scope: &Scope) -> Vec<NameStat> {
    if scope.up_to.is_none() {
        return Vec::new();
    }
    let book = BookNames::new(scope);
    let mut order: Vec<&str> = Vec::new();
    let mut chapters: HashMap<&str, Vec<i32>> = HashMap::new();
    for h in &book.hits {
        let Some(p) = scope.passages.get(h.passage) else {
            continue;
        };
        let list = chapters.entry(h.name.as_str()).or_insert_with(|| {
            order.push(h.name.as_str());
            Vec::new()
        });
        list.push(p.chapter);
    }
    let mut out: Vec<NameStat> = order
        .into_iter()
        .filter_map(|name| Some((name, chapters.get(name)?)))
        .map(|(name, list)| {
            let mut per: Vec<(i32, i32)> = Vec::new();
            for &c in list {
                match per.iter_mut().find(|(k, _)| *k == c) {
                    Some((_, n)) => *n += 1,
                    None => per.push((c, 1)),
                }
            }
            NameStat {
                name: name.to_owned(),
                kind: book.kind(name),
                total: super::super::text::int(list.len()),
                first_chapter: list.iter().copied().min().unwrap_or(1),
                per_chapter: per,
            }
        })
        .collect();
    out.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| utf16::compare(&a.name, &b.name)));
    out
}

fn times(n: i32) -> String {
    if n == 1 {
        "once".to_owned()
    } else {
        format!("{n} times")
    }
}

fn refinements() -> &'static (Regex, Regex) {
    static PATTERNS: std::sync::OnceLock<(Regex, Regex)> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let number = || P::Cap(1, Box::new(plus(P::One(digit))));
        let only = P::Seq(vec![
            P::Bound,
            super::super::pattern::alt(&["in", "from", "for", "only", "just"]),
            lit(" chapter "),
            number(),
        ]);
        let top = P::Seq(vec![P::Bound, lit("top "), number(), P::Bound]);
        (Regex::new(only, 1, Case::Exact), Regex::new(top, 1, Case::Exact))
    })
}

fn number_in(r: &Regex, q: &[u16]) -> Option<i32> {
    r.find(q, 0).and_then(|m| string(m.group(q, 1)).parse().ok())
}

pub fn built_parts(question: &str, scope: &Scope) -> Vec<AskPart> {
    let Some(up_to) = scope.up_to else { return Vec::new() };
    let q = lower(&u(question));
    let has = |words: &[&str]| words.iter().any(|w| contains(&q, &u(w)));
    let (only_pattern, top_pattern) = refinements();
    let only = number_in(only_pattern, &q).filter(|n| scope.numbered && (1..=up_to).contains(n));
    let top = number_in(top_pattern, &q).map(|n| n.clamp(1, 40));
    let only_kind = if has(&["only people", "just people"]) {
        Some("person")
    } else if has(&["only places", "just places"]) {
        Some("place")
    } else {
        None
    };
    let mut so = match (only, scope.reached()) {
        (Some(only), _) => format!("Chapter {only} only"),
        (None, Some(reached)) => format!("Up to Chapter {reached}"),
        (None, None) => "So far".to_owned(),
    };
    if let Some(top) = top {
        so = format!("{so}, top {top}");
    }
    let stats = stats_in(scope, only);
    let ask = Asking {
        question,
        q: &q,
        scope,
        stats: &stats,
        up_to,
        only,
        so: &so,
        top,
    };
    let people: Vec<&NameStat> = stats.iter().filter(|s| s.kind == "person").collect();
    let places: Vec<&NameStat> = stats.iter().filter(|s| s.kind == "place").collect();
    let caption = |found: bool| ask.caption(found);
    let take = |n: usize| ask.take(n);
    let row = |s: &&NameStat| {
        vec![
            s.name.clone(),
            scope.says(s.first_chapter).unwrap_or_default(),
            s.total.to_string(),
        ]
    };
    let mut parts: Vec<AskPart> = Vec::new();
    if has(&["character", "who's who", "whos who", "cast", "people", "table"]) && (!people.is_empty() || only.is_some())
    {
        parts.push(AskPart {
            columns: vec!["Name".into(), "First seen".into(), "Mentions".into()],
            rows: people.iter().take(take(30)).map(row).collect(),
            ..AskPart::new("people", "table", "People so far", caption(!people.is_empty()))
        });
    }
    if has(&["places", "locations", "settings", "where does it take place"])
        && !has(&["glossary"])
        && (!places.is_empty() || only.is_some())
    {
        parts.push(AskPart {
            columns: vec!["Place".into(), "First seen".into(), "Mentions".into()],
            rows: places.iter().take(take(30)).map(row).collect(),
            ..AskPart::new("places", "table", "Places so far", caption(!places.is_empty()))
        });
    }
    if has(&["glossary", "terms", "names", "who and where"]) && (!stats.is_empty() || only.is_some()) {
        let tabs = glossary(ask, &people, &places, only_kind);
        parts.push(AskPart {
            tabs,
            ..AskPart::new("glossary", "glossary", "Glossary", caption(!stats.is_empty()))
        });
    }
    chart(ask, &mut parts);
    if has(&["chapter by chapter", "timeline", "slider", "each chapter", "recap"]) && scope.numbered {
        parts.push(chapters_part(ask));
    }
    if has(&["my notes", "my highlights", "highlights", "notes"]) {
        parts.push(notes_part(scope, &so));
    }
    if has(&["quiz", "test me", "test my"]) {
        quiz(ask, &mut parts);
    }
    parts
}

#[derive(Clone, Copy)]
struct Asking<'a> {
    question: &'a str,
    q: &'a [u16],
    scope: &'a Scope,
    stats: &'a [NameStat],
    up_to: i32,
    only: Option<i32>,
    so: &'a str,
    top: Option<i32>,
}

impl Asking<'_> {
    fn caption(&self, found: bool) -> String {
        match self.only {
            Some(c) if !found && c == self.up_to => {
                format!("No one is named yet in the part of Chapter {c} you've read.")
            }
            Some(c) if !found => format!("No one is named in Chapter {c}."),
            _ => self.so.to_owned(),
        }
    }

    fn take(&self, n: usize) -> usize {
        self.top.map_or(n, |t| usize::try_from(t).unwrap_or(n))
    }
}

fn stats_in(scope: &Scope, only: Option<i32>) -> Vec<NameStat> {
    let Some(c) = only else {
        return name_stats(scope);
    };
    let mut list: Vec<NameStat> = name_stats(scope)
        .into_iter()
        .filter_map(|s| s.in_chapter(c).filter(|&n| n > 0).map(|n| NameStat { total: n, ..s }))
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.total));
    list
}

fn chapters_part(ask: Asking<'_>) -> AskPart {
    let entries = (1..=ask.up_to).map(|ch| chapter_entry(ask.stats, ch)).collect();
    AskPart {
        tabs: vec![AskTab {
            name: "Chapters".into(),
            entries,
        }],
        ..AskPart::new("chapters", "chapters", "Chapter by chapter", ask.so)
    }
}

fn glossary(ask: Asking<'_>, people: &[&NameStat], places: &[&NameStat], only_kind: Option<&str>) -> Vec<AskTab> {
    let entries = |list: &[&NameStat]| -> Vec<AskEntry> {
        list.iter()
            .take(ask.take(40))
            .map(|s| AskEntry {
                term: s.name.clone(),
                detail: match ask.scope.says(s.first_chapter) {
                    Some(first) => format!("First in {first}. Mentioned {}.", times(s.total)),
                    None => format!("Mentioned {}.", times(s.total)),
                },
                chapter: Some(s.first_chapter).filter(|&first| ask.scope.prints(first)),
            })
            .collect()
    };
    let mut tabs = Vec::new();
    if !people.is_empty() && only_kind != Some("place") {
        tabs.push(AskTab {
            name: "People".into(),
            entries: entries(people),
        });
    }
    if !places.is_empty() && only_kind != Some("person") {
        tabs.push(AskTab {
            name: "Places".into(),
            entries: entries(places),
        });
    }
    tabs
}

fn notes_part(scope: &Scope, so: &str) -> AskPart {
    let mut notes: Vec<_> = scope.notes.iter().collect();
    let at = |note: &Note| scope.passages.iter().position(|passage| passage.href == note.href);
    notes.sort_by_key(|note| (at(note), note.start));
    let notes: Vec<AskNote> = notes
        .into_iter()
        .take(20)
        .map(|n| AskNote {
            chapter: n.chapter,
            body: n.body.clone(),
            quote: n.quote.clone(),
        })
        .collect();
    let caption = if notes.is_empty() {
        "You haven't written any notes in this book yet.".to_owned()
    } else {
        so.to_owned()
    };
    AskPart {
        notes,
        ..AskPart::new("notes", "notes", "Your notes", caption)
    }
}

fn chart(ask: Asking<'_>, parts: &mut Vec<AskPart>) {
    let Asking {
        question,
        q,
        stats,
        up_to,
        only,
        so,
        ..
    } = ask;
    let has = |words: &[&str]| words.iter().any(|w| contains(q, &u(w)));
    if !has(&["chart", "graph", "how often", "how many times", "mentions", "most"]) {
        return;
    }
    let same = |a: &str, b: &str| {
        let (a, b) = (u(a), u(b));
        a.len() == b.len()
            && a.iter()
                .zip(&b)
                .all(|(&x, &y)| super::super::pattern::same_ignoring_case(x, y))
    };
    let named = ask_subjects(question).iter().find_map(|s| {
        stats
            .iter()
            .find(|n| same(&n.name, s) || n.name.split(' ').any(|w| same(w, s)))
    });
    if let Some(named) = named.filter(|_| ask.scope.numbered) {
        let bars = (1..=up_to)
            .map(|c| AskBar {
                label: format!("Ch {c}"),
                value: named.in_chapter(c).unwrap_or(0),
            })
            .collect();
        parts.push(AskPart {
            bars,
            ..AskPart::new(
                &format!("chart-{}", named.name),
                "chart",
                format!("{}, chapter by chapter", named.name),
                so,
            )
        });
    } else if !stats.is_empty() || only.is_some() {
        let bars = stats
            .iter()
            .take(ask.take(8))
            .map(|s| AskBar {
                label: s.name.clone(),
                value: s.total,
            })
            .collect();
        parts.push(AskPart {
            bars,
            ..AskPart::new(
                "chart",
                "chart",
                "Most mentioned so far",
                ask.caption(!stats.is_empty()),
            )
        });
    }
}

fn chapter_entry(stats: &[NameStat], ch: i32) -> AskEntry {
    let people = || stats.iter().filter(|s| s.kind == "person");
    let met: Vec<&str> = people()
        .filter(|s| s.first_chapter == ch)
        .map(|s| s.name.as_str())
        .collect();
    let mut here: Vec<&NameStat> = people().filter(|s| s.in_chapter(ch).unwrap_or(0) > 0).collect();
    here.sort_by_key(|s| std::cmp::Reverse(s.in_chapter(ch)));
    let busiest: Vec<&str> = here
        .iter()
        .take(3)
        .map(|s| s.name.as_str())
        .filter(|n| !met.contains(n))
        .collect();
    let mut lines: Vec<String> = Vec::new();
    if !met.is_empty() {
        lines.push(format!("You first met {} here.", met.join(", ")));
    }
    if !busiest.is_empty() {
        let verb = if busiest.len() == 1 { "appears" } else { "appear" };
        lines.push(format!("{} {verb} again.", busiest.join(", ")));
    }
    let detail = if lines.is_empty() {
        "No names found on the pages you’ve read here.".to_owned()
    } else {
        lines.join(" ")
    };
    AskEntry {
        term: format!("Chapter {ch}"),
        detail,
        chapter: Some(ch),
    }
}

fn quiz(ask: Asking<'_>, parts: &mut Vec<AskPart>) {
    let Asking {
        question,
        scope,
        stats,
        up_to,
        so,
        ..
    } = ask;
    let Some(plan) = plan_reading(scope, question) else {
        return;
    };
    if plan.ahead.is_some() {
        return;
    }
    if let Some(planned) = plan_quiz(scope, &plan) {
        let title = format!("A quiz on {}", planned.about());
        parts.push(AskPart {
            quiz: planned.questions,
            ..AskPart::new(
                "quiz",
                "quiz",
                title,
                "From the book's own words, as far as you've read",
            )
        });
        return;
    }
    let placed = |s: &&NameStat| s.total >= 3 && scope.prints(s.first_chapter);
    let pool: Vec<&NameStat> = stats.iter().filter(placed).take(12).collect();
    let mut items: Vec<QuizItem> = Vec::new();
    for (i, s) in pool.iter().take(4).enumerate() {
        let right = format!("Chapter {}", s.first_chapter);
        let all: Vec<String> = (1..=up_to)
            .map(|c| format!("Chapter {c}"))
            .filter(|c| *c != right)
            .collect();
        let others: Vec<String> = Random::new(hash_code(&u(&s.name)))
            .shuffled(&all)
            .into_iter()
            .take(2)
            .collect();
        if others.is_empty() {
            continue;
        }
        let mut choices = others;
        choices.push(right.clone());
        let seed = i32::try_from(i).unwrap_or(0).wrapping_add(up_to);
        let choices = Random::new(seed).shuffled(&choices);
        let answer = choices
            .iter()
            .position(|c| *c == right)
            .map_or(-1, super::super::text::int);
        items.push(QuizItem {
            question: format!("Where does {} first appear?", s.name),
            choices,
            answer,
            explain: format!("{} first appears in {right}.", s.name),
        });
    }
    if !items.is_empty() {
        parts.push(AskPart {
            quiz: items,
            ..AskPart::new("quiz", "quiz", "A quick quiz", so)
        });
    }
}
