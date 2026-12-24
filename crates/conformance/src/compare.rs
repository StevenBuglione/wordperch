mod identity;
mod masked;
mod normalize;
#[cfg(test)]
mod tests;
mod windows;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::Value;

pub use identity::{Ids, RANDOM, RANDOM_QUERY, identifiers, is_time_name};
pub use masked::{daily_picks, open_backup};
use normalize::{chosen_by_id, headers, mask_cursor};
pub use normalize::{mask_secret, normalize, normalize_header, normalize_text};
use windows::{REMAINING, Windows};

use crate::client::Exchange;
use crate::database;
use crate::golden::Recording;

#[derive(Debug)]
pub struct Difference {
    pub scenario: String,
    pub what: String,
}

pub fn recordings(a: &Recording, b: &Recording, rows: usize) -> Vec<Difference> {
    let seen = |run: &Recording| {
        let mut out = HashSet::new();
        for e in &run.exchanges {
            identifiers(&Value::String(e.target.clone()), &mut out);
            if let Some(body) = &e.body {
                identifiers(body, &mut out);
            }
        }
        database::identifiers(&run.database, &mut out);
        out
    };
    let shared: Arc<HashSet<String>> = Arc::new(seen(a).intersection(&seen(b)).cloned().collect());
    let (mut ids_a, mut ids_b) = (Ids::new(Arc::clone(&shared)), Ids::new(shared));
    let mut differences = exchanges(&a.exchanges, &b.exchanges, &mut ids_a, &mut ids_b);
    differences.extend(database::compare(
        &a.database,
        &b.database,
        &mut ids_a,
        &mut ids_b,
        rows,
    ));
    differences
}

pub fn exchanges(a: &[Exchange], b: &[Exchange], ids_a: &mut Ids, ids_b: &mut Ids) -> Vec<Difference> {
    let mut scenarios: Vec<&str> = Vec::new();
    for e in a.iter().chain(b) {
        if !scenarios.contains(&e.scenario.as_str()) {
            scenarios.push(&e.scenario);
        }
    }
    let mut found = Vec::new();
    let mut windows = Windows::default();
    for scenario in scenarios {
        let x: Vec<&Exchange> = a.iter().filter(|e| e.scenario == scenario).collect();
        let y: Vec<&Exchange> = b.iter().filter(|e| e.scenario == scenario).collect();
        scenario_exchanges(scenario, [&x, &y], [&mut *ids_a, &mut *ids_b], &mut windows, &mut found);
    }
    found
}

fn scenario_exchanges(
    scenario: &str,
    [a, b]: [&[&Exchange]; 2],
    [ids_a, ids_b]: [&mut Ids; 2],
    windows: &mut Windows,
    found: &mut Vec<Difference>,
) {
    let mut note = |what: String| {
        found.push(Difference {
            scenario: scenario.to_owned(),
            what,
        });
    };
    let backup = scenario.starts_with(crate::suite::jobs::BACKUP);
    let home = scenario.starts_with(crate::suite::home::DAILY);
    let masked = |e: &&Exchange| {
        if backup {
            open_backup(e)
        } else if home {
            daily_picks(e)
        } else {
            (*e).clone()
        }
    };
    let (a, b): (Vec<Exchange>, Vec<Exchange>) = (a.iter().map(masked).collect(), b.iter().map(masked).collect());
    for (x, y) in a.iter().zip(&b) {
        let marks = (ids_a.mark(), ids_b.mark());
        let compared = exchange([x, y], [&mut *ids_a, &mut *ids_b], windows);
        if !compared.differences.is_empty() {
            ids_a.forget_since(marks.0);
            ids_b.forget_since(marks.1);
        }
        compared.differences.into_iter().for_each(&mut note);
        if !compared.same_request {
            return;
        }
    }
    if a.len() != b.len() {
        note(format!("{} requests vs {}", a.len(), b.len()));
    }
}

struct Compared {
    same_request: bool,
    differences: Vec<String>,
}

fn exchange([x, y]: [&Exchange; 2], [ids_a, ids_b]: [&mut Ids; 2], windows: &mut Windows) -> Compared {
    let target_a = normalize_text(&mask_cursor(&x.target), ids_a);
    let target_b = normalize_text(&mask_cursor(&y.target), ids_b);
    let label = format!("{} {}", x.method, target_a);
    if (x.method.as_str(), &target_a) != (y.method.as_str(), &target_b) {
        return Compared {
            same_request: false,
            differences: vec![format!("requests differ: {label} vs {} {target_b}", y.method)],
        };
    }
    let mut differences = Vec::new();
    if x.status == y.status {
        replies(&label, [x, y], [ids_a, ids_b], windows, &mut differences);
    } else {
        differences.push(format!("{label}: HTTP {} vs {}", x.status, y.status));
    }
    Compared {
        same_request: true,
        differences,
    }
}

fn replies(
    label: &str,
    [x, y]: [&Exchange; 2],
    [ids_a, ids_b]: [&mut Ids; 2],
    windows: &mut Windows,
    found: &mut Vec<String>,
) {
    let (mut headers_a, mut headers_b) = (headers(x, ids_a), headers(y, ids_b));
    match windows.agree(x, y) {
        Some(true) => {
            headers_a.retain(|(name, _)| name != REMAINING);
            headers_b.retain(|(name, _)| name != REMAINING);
        }
        Some(false) => found.push(format!("{label}: the requests left don't follow from the last reply's")),
        None => {}
    }
    if headers_a != headers_b {
        header_differences(label, &headers_a, &headers_b, &mut |what| found.push(what));
    }
    if x.raw != y.raw {
        let shown =
            |raw: Option<(usize, u64)>| raw.map_or_else(|| "none".to_owned(), |(n, h)| format!("{n} bytes {h:016x}"));
        found.push(format!(
            "{label}: non-JSON bodies differ ({} vs {})",
            shown(x.raw),
            shown(y.raw)
        ));
    }
    let body = |e: &Exchange, ids: &mut Ids| {
        e.body
            .as_ref()
            .map(|v| normalize(&chosen_by_id(&e.target, v), None, ids))
    };
    let (body_a, body_b) = (body(x, ids_a), body(y, ids_b));
    if body_a != body_b {
        found.push(format!(
            "{label}: replies differ at {}",
            first_difference(body_a.as_ref(), body_b.as_ref(), String::new())
        ));
    }
}

type Headers = [(String, Vec<String>)];

fn header_differences(label: &str, headers_a: &Headers, headers_b: &Headers, note: &mut impl FnMut(String)) {
    let mut names: Vec<&String> = headers_a.iter().chain(headers_b).map(|(n, _)| n).collect();
    names.sort();
    names.dedup();
    for name in names {
        let find = |h: &Headers| h.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let (a, b) = (find(headers_a), find(headers_b));
        if a != b {
            let show = |v: Option<Vec<String>>| v.map_or_else(|| "absent".to_owned(), |v| format!("{v:?}"));
            note(format!(
                "{label}: header {name}: {} vs {}",
                clip(&show(a), 200),
                clip(&show(b), 200)
            ));
        }
    }
}

pub fn first_difference(a: Option<&Value>, b: Option<&Value>, at: String) -> String {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                if x.get(k) != y.get(k) {
                    return first_difference(x.get(k), y.get(k), format!("{at}/{k}"));
                }
            }
            at
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if p != q {
                    return first_difference(Some(p), Some(q), format!("{at}/{i}"));
                }
            }
            at
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) => format!(
            "{} ({} items vs {}{})",
            if at.is_empty() { "/" } else { &at },
            x.len(),
            y.len(),
            one_sided(x, y)
        ),
        (x, y) => format!(
            "{} ({} vs {})",
            if at.is_empty() { "/" } else { &at },
            short(x),
            short(y)
        ),
    }
}

fn one_sided(a: &[Value], b: &[Value]) -> String {
    let forms = |items: &[Value]| items.iter().map(|v| unnumbered(&v.to_string())).collect::<Vec<_>>();
    let (a, b) = (forms(a), forms(b));
    [("first", unmatched(&a, &b), &a), ("second", unmatched(&b, &a), &b)]
        .into_iter()
        .filter_map(|(side, only, items)| {
            let item = items.get(*only.first()?)?;
            Some(format!("; only the {side} has {}", clip(item, 300)))
        })
        .collect()
}

fn unnumbered(text: &str) -> String {
    let mut parts = text.split("<id");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str("<id");
        out.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    out
}

pub(crate) fn unmatched(items: &[String], counterparts: &[String]) -> Vec<usize> {
    let mut left: HashMap<&str, usize> = HashMap::new();
    for text in counterparts {
        *left.entry(text).or_default() += 1;
    }
    let mut only = Vec::new();
    for (index, text) in items.iter().enumerate() {
        match left.get_mut(text.as_str()) {
            Some(count) if *count > 0 => *count -= 1,
            _ => only.push(index),
        }
    }
    only
}

fn short(value: Option<&Value>) -> String {
    clip(&value.map_or_else(|| "absent".to_owned(), Value::to_string), 80)
}

pub fn clip(text: &str, limit: usize) -> String {
    if text.len() > limit {
        format!("{}...", &text[..text.floor_char_boundary(limit)])
    } else {
        text.to_owned()
    }
}
