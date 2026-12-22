mod close;
mod file;
mod set;

use std::io::Read as _;
use std::path::Path;

use anyhow::{Context as _, bail, ensure};
use serde_json::json;

use crate::body::{criteria, mark};
use crate::cache::Cache;
use crate::change::Change;
use crate::cli::{Blockers, Edit, Text};
use crate::desk::Desk;
use crate::github::Transport;
use crate::model::{Card, Status};
use crate::private;
use crate::view::numbers;

pub(crate) struct Writer<'a, T> {
    pub(crate) github: &'a T,
    pub(crate) cache: &'a Cache,
    pub(crate) dry: bool,
}

pub(crate) fn text(source: &Text) -> anyhow::Result<String> {
    match (&source.message, &source.file) {
        (Some(message), _) => Ok(message.clone()),
        (None, Some(file)) => read(file),
        (None, None) => bail!("give the text with -m or -F"),
    }
}

fn read(file: &Path) -> anyhow::Result<String> {
    if file == Path::new("-") {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))
}

fn set_status(desk: &Desk, change: &mut Change, card: &Card, to: Status) -> anyhow::Result<()> {
    desk.field(change, card, ("Status", to.label()), card.status.map(Status::label))
}

fn body(change: &mut Change, card: &Card, text: &str, says: String) {
    change.add(
        "updateIssue",
        "UpdateIssueInput",
        json!({ "id": card.id, "body": text }),
        says,
    );
}

fn may_become(card: &Card, to: Status, reason: Option<&str>) -> anyhow::Result<()> {
    let waits = card.waits_for();
    let number = card.number;
    match to {
        Status::Done if card.open => {
            bail!("Done closes an issue: board close {number} --as done|not-planned --why TEXT")
        }
        Status::Ready | Status::InProgress if !waits.is_empty() => bail!(
            "#{number} still waits for {}. Close or unblock those first",
            numbers(&waits)
        ),
        Status::Blocked if waits.is_empty() && reason.is_none() => {
            bail!("say what #{number} waits for: board block {number} --by M, or --why TEXT for an outside decision")
        }
        Status::Backlog | Status::Ready | Status::InProgress | Status::Blocked | Status::InReview | Status::Done => {
            Ok(())
        }
    }
}

impl<T: Transport> Writer<'_, T> {
    fn finish(&self, change: &Change, notes: &[String]) -> anyhow::Result<String> {
        let mut out = String::new();
        if change.is_empty() {
            out.push_str("Nothing to change.\n");
        } else if self.dry {
            out.push_str("Would change:\n");
        } else {
            change.send(self.github)?;
            self.cache.forget();
        }
        for line in change.says().into_iter().chain(notes.iter().map(String::as_str)) {
            out.push_str(line);
            out.push('\n');
        }
        Ok(out)
    }

    pub(crate) fn claim(&self, number: u64) -> anyhow::Result<String> {
        let desk = Desk::load(self.github, &[number])?;
        let card = desk.open(number)?;
        match card.status {
            Some(Status::Ready) => {}
            Some(Status::InProgress) => bail!(
                "#{number} is already In progress{}. Pick another with: board next",
                if card.assignees.is_empty() {
                    String::new()
                } else {
                    format!(" with {}", card.assignees.join(", "))
                }
            ),
            other => bail!(
                "#{number} is {}, not Ready. If its scope is clear: board set {number} --status ready",
                other.map_or("not on the board", Status::label)
            ),
        }
        may_become(card, Status::InProgress, None)?;
        let others: Vec<&String> = card.assignees.iter().filter(|a| **a != desk.viewer.name).collect();
        if let Some(other) = others.first() {
            bail!("#{number} is assigned to {other}");
        }
        let mut change = Change::default();
        change.add(
            "addAssigneesToAssignable",
            "AddAssigneesToAssignableInput",
            json!({ "assignableId": card.id, "assigneeIds": [desk.viewer.id] }),
            format!("#{number} assigned to {}", desk.viewer.name),
        );
        set_status(&desk, &mut change, card, Status::InProgress)?;
        self.finish(&change, &[])
    }

    pub(crate) fn release(&self, number: u64, why: Option<&str>) -> anyhow::Result<String> {
        private::refuse(why.unwrap_or_default())?;
        let desk = Desk::load(self.github, &[number])?;
        let card = desk.open(number)?;
        ensure!(card.status == Some(Status::InProgress), "#{number} is not In progress");
        let mut change = Change::default();
        if card.assignees.contains(&desk.viewer.name) {
            change.add(
                "removeAssigneesFromAssignable",
                "RemoveAssigneesFromAssignableInput",
                json!({ "assignableId": card.id, "assigneeIds": [desk.viewer.id] }),
                format!("#{number} no longer assigned to {}", desk.viewer.name),
            );
        }
        let to = if card.waits_for().is_empty() {
            Status::Ready
        } else {
            Status::Blocked
        };
        set_status(&desk, &mut change, card, to)?;
        if let Some(why) = why {
            change.comment(&card.id, number, why);
        }
        self.finish(&change, &[])
    }

    pub(crate) fn block(&self, blockers: &Blockers) -> anyhow::Result<String> {
        let mut wanted = blockers.by.clone();
        wanted.push(blockers.issue);
        let mut desk = Desk::load(self.github, &wanted)?;
        desk.open(blockers.issue)?;
        desk.board(self.github, blockers.issue, self.dry)?;
        let card = desk.card(blockers.issue)?;
        let mut change = Change::default();
        for by in &blockers.by {
            let blocker = desk.open(*by)?;
            ensure!(*by != card.number, "#{by} can't block itself");
            ensure!(
                !blocker.waits_for().contains(&card.number),
                "#{by} already waits for #{}",
                card.number
            );
            if !card.blocked_by.iter().any(|l| l.number == *by) {
                change.add(
                    "addBlockedBy",
                    "AddBlockedByInput",
                    json!({ "issueId": card.id, "blockingIssueId": blocker.id }),
                    format!("#{} waits for #{by}", card.number),
                );
            }
        }
        set_status(&desk, &mut change, card, Status::Blocked)?;
        self.finish(&change, &[])
    }

    pub(crate) fn unblock(&self, blockers: &Blockers) -> anyhow::Result<String> {
        let mut wanted = blockers.by.clone();
        wanted.push(blockers.issue);
        let desk = Desk::load(self.github, &wanted)?;
        let card = desk.card(blockers.issue)?;
        let mut change = Change::default();
        for by in &blockers.by {
            ensure!(
                card.blocked_by.iter().any(|l| l.number == *by),
                "#{by} doesn't block #{}",
                card.number
            );
            change.add(
                "removeBlockedBy",
                "RemoveBlockedByInput",
                json!({ "issueId": card.id, "blockingIssueId": desk.card(*by)?.id }),
                format!("#{} no longer waits for #{by}", card.number),
            );
        }
        let left: Vec<u64> = card
            .waits_for()
            .into_iter()
            .filter(|n| !blockers.by.contains(n))
            .collect();
        let mut notes = Vec::new();
        if card.status == Some(Status::Blocked) {
            notes.push(if left.is_empty() {
                format!(
                    "Nothing else blocks it. If the next step is clear: board set {} --status ready",
                    card.number
                )
            } else {
                format!("Still waits for {}", numbers(&left))
            });
        }
        self.finish(&change, &notes)
    }

    pub(crate) fn tick(&self, number: u64, picked: &[usize], done: bool) -> anyhow::Result<String> {
        let desk = Desk::load(self.github, &[number])?;
        let card = desk.open(number)?;
        let text = mark(&card.body, picked, done)?;
        let mut change = Change::default();
        let boxes = criteria(&text);
        let finished = boxes.iter().filter(|c| c.done).count();
        if text != card.body {
            body(
                &mut change,
                card,
                &text,
                format!("#{number} criteria: {finished} of {} done", boxes.len()),
            );
        }
        let notes: Vec<String> = (finished == boxes.len())
            .then(|| format!("All done. If the evidence is recorded: board close {number} --as done --why TEXT"))
            .into_iter()
            .collect();
        self.finish(&change, &notes)
    }

    pub(crate) fn edit(&self, edit: &Edit) -> anyhow::Result<String> {
        let desk = Desk::load(self.github, &[edit.issue])?;
        let card = desk.open(edit.issue)?;
        let (added, text) = match (&edit.old, &edit.append, &edit.body) {
            (Some(old), _, _) => {
                let new = edit.new.clone().unwrap_or_default();
                let count = card.body.matches(old.as_str()).count();
                ensure!(
                    count == 1,
                    "the old text occurs {count} times in #{}; it must occur once",
                    card.number
                );
                let text = card.body.replacen(old.as_str(), &new, 1);
                (new, text)
            }
            (None, Some(file), _) => {
                let new = read(file)?;
                let text = format!("{}\n\n{}\n", card.body.trim_end(), new.trim());
                (new, text)
            }
            (None, None, Some(file)) => {
                let new = read(file)?;
                (new.clone(), new)
            }
            (None, None, None) => bail!("give --old and --new, --append or --body"),
        };
        private::refuse(&added)?;
        ensure!(!text.trim().is_empty(), "that would leave #{} empty", card.number);
        let mut change = Change::default();
        if text != card.body {
            let says = format!(
                "#{} text: {} → {} characters",
                card.number,
                card.body.chars().count(),
                text.chars().count()
            );
            body(&mut change, card, &text, says);
        }
        self.finish(&change, &[])
    }

    pub(crate) fn comment(&self, number: u64, text: &str) -> anyhow::Result<String> {
        private::refuse(text)?;
        ensure!(!text.trim().is_empty(), "the comment is empty");
        let desk = Desk::load(self.github, &[number])?;
        let mut change = Change::default();
        change.comment(&desk.card(number)?.id, number, text);
        self.finish(&change, &[])
    }

    pub(crate) fn reopen(&self, number: u64, why: &str) -> anyhow::Result<String> {
        private::refuse(why)?;
        let mut desk = Desk::load(self.github, &[number])?;
        ensure!(!desk.card(number)?.open, "#{number} is already open");
        desk.board(self.github, number, self.dry)?;
        let card = desk.card(number)?;
        let mut change = Change::default();
        change.add(
            "reopenIssue",
            "ReopenIssueInput",
            json!({ "issueId": card.id }),
            format!("#{number} reopened"),
        );
        set_status(&desk, &mut change, card, Status::Backlog)?;
        change.comment(&card.id, number, why);
        self.finish(&change, &[])
    }
}
