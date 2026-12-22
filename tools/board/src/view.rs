use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::body::{add, clip, criteria};
use crate::cache::{Snapshot, now};
use crate::cli::{Filter, List};
use crate::model::{Card, Horizon, Priority, Status};

const TITLE: usize = 96;

pub(crate) fn matches(card: &Card, filter: &Filter) -> bool {
    fn any<T: PartialEq>(wanted: &[T], actual: Option<&T>) -> bool {
        wanted.is_empty() || actual.is_some_and(|a| wanted.contains(a))
    }
    any(&filter.status, card.status.as_ref())
        && any(&filter.priority, card.priority.as_ref())
        && any(&filter.horizon, card.horizon.as_ref())
        && any(&filter.area, card.area.as_ref())
        && filter.label.as_ref().is_none_or(|label| card.labels.contains(label))
        && filter
            .parent
            .is_none_or(|parent| card.parent.as_ref().is_some_and(|p| p.number == parent))
        && filter
            .milestone
            .as_ref()
            .is_none_or(|wanted| card.milestone.as_ref().is_some_and(|m| m.eq_ignore_ascii_case(wanted)))
        && (!filter.unassigned || card.assignees.is_empty())
}

fn contains(card: &Card, words: &[String], text: bool) -> bool {
    let mut hay = card.title.to_lowercase();
    if text {
        hay.push_str(&card.body.to_lowercase());
    }
    words.iter().all(|word| hay.contains(&word.to_lowercase()))
}

pub(crate) fn numbers(all: &[u64]) -> String {
    all.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(" ")
}

pub(crate) fn line(card: &Card, status: bool) -> String {
    let mut out = format!("#{}", card.number);
    let fields = [
        card.priority.map(Priority::label),
        card.horizon.map(Horizon::label),
        card.status.filter(|_| status).map(Status::label),
        card.area.map(crate::model::Area::label),
    ];
    for field in fields.into_iter().flatten() {
        out.push(' ');
        out.push_str(field);
    }
    out.push_str(" · ");
    out.push_str(&clip(&card.title, TITLE));
    let boxes = criteria(&card.body);
    if !boxes.is_empty() {
        let done = boxes.iter().filter(|c| c.done).count();
        add(&mut out, format_args!(" [{done}/{}]", boxes.len()));
    }
    let waits = card.waits_for();
    if !waits.is_empty() {
        out.push_str(" · waits for ");
        out.push_str(&numbers(&waits));
    }
    out
}

fn ranked<'a>(cards: impl Iterator<Item = &'a Card>) -> Vec<&'a Card> {
    let mut found: Vec<&Card> = cards.collect();
    found.sort_by_key(|card| card.rank());
    found
}

fn age(snapshot: &Snapshot) -> String {
    let seconds = now().saturating_sub(snapshot.taken);
    let when = match seconds {
        0..=5 => "just now".to_owned(),
        6..=119 => format!("{seconds} s ago"),
        120..=7199 => format!("{} min ago", seconds / 60),
        _ => format!("{} h ago", seconds / 3600),
    };
    match &snapshot.unreachable {
        Some(problem) => format!("{when}, because GitHub can't be reached: {}", clip(problem, 160)),
        None => when,
    }
}

fn block(out: &mut String, title: &str, cards: &[&Card], most: usize, more: &str) {
    if cards.is_empty() {
        return;
    }
    add(out, format_args!("\n{title} ({})\n", cards.len()));
    for card in cards.iter().take(most) {
        add(out, format_args!("  {}\n", line(card, false)));
    }
    if cards.len() > most {
        add(out, format_args!("  … {} more: {more}\n", cards.len() - most));
    }
}

pub(crate) fn overview(snapshot: &Snapshot, findings: usize) -> String {
    let cards = &snapshot.cards;
    let with = |status: Status| ranked(cards.values().filter(move |c| c.status == Some(status)));
    let mut out = format!("WordPerch board · {} open · read {}\n", cards.len(), age(snapshot));
    let counts: Vec<String> = [
        Status::InProgress,
        Status::InReview,
        Status::Blocked,
        Status::Ready,
        Status::Backlog,
    ]
    .into_iter()
    .map(|status| format!("{} {}", status.label(), with(status).len()))
    .collect();
    out.push_str(&counts.join(" · "));
    out.push('\n');
    let urgent = ranked(cards.values().filter(|c| c.priority == Some(Priority::P0)));
    block(&mut out, "Release blockers", &urgent, 20, "list --priority p0");
    block(
        &mut out,
        "In progress",
        &with(Status::InProgress),
        15,
        "list --status in-progress",
    );
    block(&mut out, "Blocked", &with(Status::Blocked), 10, "list --status blocked");
    block(
        &mut out,
        "In review",
        &with(Status::InReview),
        6,
        "list --status in-review",
    );
    block(&mut out, "Ready to pick up", &ready(snapshot, &[]), 6, "next -n 40");
    let objectives = ranked(cards.values().filter(|c| c.is_objective() && c.parent.is_none()));
    if !objectives.is_empty() {
        add(
            &mut out,
            format_args!("\nObjectives ({}), by sub-issues done\n", objectives.len()),
        );
        for card in objectives {
            add(
                &mut out,
                format_args!(
                    "  #{} {}/{} · {}\n",
                    card.number,
                    card.children.done,
                    card.children.total,
                    clip(&card.title, TITLE)
                ),
            );
        }
    }
    if findings > 0 {
        add(&mut out, format_args!("\n{findings} things to tidy: board check\n"));
    }
    out
}

pub(crate) fn ready<'a>(snapshot: &'a Snapshot, area: &[crate::model::Area]) -> Vec<&'a Card> {
    let filter = Filter {
        area: area.to_vec(),
        unassigned: true,
        ..Filter::default()
    };
    ranked(snapshot.cards.values().filter(|card| {
        let startable = card.status == Some(Status::Ready) && card.waits_for().is_empty();
        startable && matches(card, &filter)
    }))
}

pub(crate) fn next(cards: &[&Card], limit: usize) -> String {
    let mut out = String::new();
    for card in cards.iter().take(limit) {
        let parent = card
            .parent
            .as_ref()
            .map_or_default(|p| format!(" · under #{}", p.number));
        add(&mut out, format_args!("{}{parent}\n", line(card, false)));
    }
    if cards.is_empty() {
        out.push_str("Nothing is Ready and unassigned here.\n");
    } else if cards.len() > limit {
        add(
            &mut out,
            format_args!("… {} more: -n {}\n", cards.len() - limit, cards.len()),
        );
    }
    out
}

pub(crate) fn listed<'a>(snapshot: &'a Snapshot, list: &List) -> Vec<&'a Card> {
    ranked(
        snapshot
            .cards
            .values()
            .filter(|card| matches(card, &list.filter) && contains(card, &list.words, list.text)),
    )
}

pub(crate) fn list(cards: &[&Card], limit: usize) -> String {
    let mut out: String = cards
        .iter()
        .take(limit)
        .flat_map(|card| [line(card, true), "\n".to_owned()])
        .collect();
    if cards.is_empty() {
        out.push_str("No open issue matches.\n");
    } else if cards.len() > limit {
        add(
            &mut out,
            format_args!("… {} more: -n {}\n", cards.len() - limit, cards.len()),
        );
    }
    out
}

pub(crate) fn json(cards: &[&Card], limit: usize) -> anyhow::Result<String> {
    let rows: Vec<Value> = cards
        .iter()
        .take(limit)
        .map(|card| {
            let boxes = criteria(&card.body);
            json!({
                "number": card.number,
                "title": card.title,
                "status": card.status,
                "priority": card.priority,
                "horizon": card.horizon,
                "area": card.area,
                "assignees": card.assignees,
                "labels": card.labels,
                "milestone": card.milestone,
                "parent": card.parent.as_ref().map(|p| p.number),
                "waits_for": card.waits_for(),
                "criteria": { "done": boxes.iter().filter(|c| c.done).count(), "total": boxes.len() },
            })
        })
        .collect();
    Ok(format!("{}\n", serde_json::to_string(&rows)?))
}

pub(crate) fn tree(snapshot: &Snapshot, root: Option<u64>) -> anyhow::Result<String> {
    let mut children: BTreeMap<u64, Vec<&Card>> = BTreeMap::new();
    for card in snapshot.cards.values() {
        if let Some(parent) = &card.parent {
            children.entry(parent.number).or_default().push(card);
        }
    }
    let roots = match root {
        Some(number) => vec![
            snapshot
                .cards
                .get(&number)
                .ok_or_else(|| anyhow::anyhow!("#{number} is not an open issue"))?,
        ],
        None => ranked(
            snapshot
                .cards
                .values()
                .filter(|c| c.is_objective() && c.parent.is_none()),
        ),
    };
    let depth = if root.is_some() { 8 } else { 1 };
    let mut out = String::new();
    for card in roots {
        branch(&mut out, card, &children, 0, depth)?;
    }
    Ok(out)
}

fn branch(
    out: &mut String,
    card: &Card,
    children: &BTreeMap<u64, Vec<&Card>>,
    level: usize,
    deepest: usize,
) -> anyhow::Result<()> {
    let below = children.get(&card.number).map_or_default(Vec::as_slice);
    let tally = if card.children.total > 0 {
        format!(" ({} of {} sub-issues done)", card.children.done, card.children.total)
    } else {
        String::new()
    };
    writeln!(out, "{}{}{tally}", "  ".repeat(level), line(card, true))?;
    if level < deepest {
        for child in ranked(below.iter().copied()) {
            branch(out, child, children, level + 1, deepest)?;
        }
    }
    Ok(())
}
