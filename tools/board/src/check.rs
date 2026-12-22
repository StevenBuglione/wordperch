use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::body::{add, criteria};
use crate::cache::now;
use crate::model::{Card, Status};
use crate::view::numbers;

const QUIET_DAYS: u64 = 14;
const TOP: [&str; 15] = [
    "apps/",
    "contracts/",
    "crates/",
    "deploy/",
    "design/",
    "docs/",
    "plugins/",
    "services/",
    "shared/",
    "tests/",
    "tools/",
    "ui/",
    "xtask/",
    "server/",
    "gradle/",
];

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Finding {
    pub(crate) problem: &'static str,
    pub(crate) fix: &'static str,
    pub(crate) issues: Vec<u64>,
}

type Rule = (&'static str, &'static str, fn(&Card) -> bool);

const RULES: [Rule; 8] = [
    ("Not on the board", "board set N --status backlog", |c| c.item.is_none()),
    (
        "Ready or In progress, but an open issue blocks it",
        "board set N --status blocked, or board unblock N --by M",
        |c| matches!(c.status, Some(Status::Ready | Status::InProgress)) && !c.waits_for().is_empty(),
    ),
    (
        "Blocked, but no open issue blocks it",
        "board set N --status ready, unless its text names an outside decision",
        |c| c.status == Some(Status::Blocked) && c.waits_for().is_empty(),
    ),
    (
        "In progress with nobody assigned",
        "board release N, or have its owner claim it again",
        |c| c.status == Some(Status::InProgress) && c.assignees.is_empty() && !c.is_objective(),
    ),
    (
        "In progress and quiet for two weeks",
        "ask its owner, or board release N",
        |c| c.status == Some(Status::InProgress) && days_since(&c.updated).is_some_and(|days| days >= QUIET_DAYS),
    ),
    (
        "Missing a priority, horizon or workstream",
        "board set N --priority p2 --horizon next --area reader",
        |c| {
            let triaged = !c.labels.iter().any(|l| l == "triage");
            c.item.is_some() && triaged && (c.priority.is_none() || c.horizon.is_none() || c.area.is_none())
        },
    ),
    ("Under a closed parent", "board set N --parent M, or --no-parent", |c| {
        c.parent.as_ref().is_some_and(|p| !p.open)
    }),
    (
        "No criterion or sub-issue is left open",
        "review it, then board close N",
        nothing_left,
    ),
];

fn nothing_left(card: &Card) -> bool {
    let boxes = criteria(&card.body);
    let counted = !boxes.is_empty() || card.children.total > 0;
    counted && card.children.done == card.children.total && boxes.iter().all(|b| b.done)
}

pub(crate) fn open(cards: &BTreeMap<u64, Card>) -> Vec<Finding> {
    RULES
        .iter()
        .map(|(problem, fix, wrong)| Finding {
            problem,
            fix,
            issues: cards.values().filter(|c| wrong(c)).map(|c| c.number).collect(),
        })
        .filter(|finding| !finding.issues.is_empty())
        .collect()
}

pub(crate) fn closed(cards: &BTreeMap<u64, Card>) -> Option<Finding> {
    let issues: Vec<u64> = cards
        .values()
        .filter(|c| c.item.is_some() && c.status != Some(Status::Done))
        .map(|c| c.number)
        .collect();
    (!issues.is_empty()).then_some(Finding {
        problem: "Closed, but not Done on the board",
        fix: "board set N --status done",
        issues,
    })
}

pub(crate) fn report(findings: &[Finding], missing: &BTreeMap<u64, Vec<String>>) -> String {
    let mut out = String::new();
    for finding in findings {
        add(
            &mut out,
            format_args!(
                "{} ({})\n  {}\n  Fix: {}\n",
                finding.problem,
                finding.issues.len(),
                numbers(&finding.issues),
                finding.fix
            ),
        );
    }
    if !missing.is_empty() {
        add(
            &mut out,
            format_args!(
                "Names files that aren't in this checkout, so check whether they moved, went away or are planned ({})\n",
                missing.len()
            ),
        );
        for (number, paths) in missing {
            let shown: Vec<&str> = paths.iter().take(4).map(String::as_str).collect();
            let more = paths.len().saturating_sub(shown.len());
            let more = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            add(&mut out, format_args!("  #{number} {}{more}\n", shown.join(", ")));
        }
    }
    if out.is_empty() {
        out.push_str("The board is consistent.\n");
    }
    out
}

pub(crate) fn missing_paths(cards: &BTreeMap<u64, Card>, root: &Path) -> BTreeMap<u64, Vec<String>> {
    cards
        .values()
        .filter_map(|card| {
            let gone: Vec<String> = paths(&card.body)
                .into_iter()
                .filter(|path| !root.join(path).exists())
                .collect();
            (!gone.is_empty()).then_some((card.number, gone))
        })
        .collect()
}

fn paths(body: &str) -> BTreeSet<String> {
    let mut code = false;
    let mut found = BTreeSet::new();
    for part in body.split('`') {
        let path = part.split(':').next().unwrap_or_default();
        let exact = path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'));
        if code && exact && !path.contains("...") && TOP.iter().any(|top| path.starts_with(top)) {
            found.insert(path.trim_end_matches('/').to_owned());
        }
        code = !code;
    }
    found
}

fn days_since(date: &str) -> Option<u64> {
    let part = |from: usize, to: usize| date.get(from..to)?.parse::<i64>().ok();
    let then = days_from_civil(part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let today = i64::try_from(now() / 86_400).ok()?;
    u64::try_from(today - then).ok()
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

#[cfg(test)]
mod tests {
    use super::{days_from_civil, paths};

    #[test]
    fn dates_become_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 22), 20_809);
    }

    #[test]
    fn only_exact_repository_paths_are_checked() {
        let body =
            "See `crates/http/src/api/failure.rs:44` and `services/server/.../content/`, `ui/kit/`, `a/b` or crates/x.";
        let found: Vec<String> = paths(body).into_iter().collect();
        assert_eq!(found, ["crates/http/src/api/failure.rs", "ui/kit"]);
    }
}
