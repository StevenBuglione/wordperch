use anyhow::ensure;
use serde_json::json;

use super::{Writer, set_status};
use crate::body::{add, criteria};
use crate::change::Change;
use crate::cli::{Close, Outcome};
use crate::desk::Desk;
use crate::github::Transport;
use crate::model::{Card, Status};
use crate::private;
use crate::view::numbers;

impl<T: Transport> Writer<'_, T> {
    pub(crate) fn close(&self, close: &Close) -> anyhow::Result<String> {
        private::refuse(&close.why)?;
        ensure!(!close.why.trim().is_empty(), "say why with --why");
        let mut wanted = vec![close.issue];
        wanted.extend(close.moved_to);
        let mut desk = Desk::load(self.github, &wanted)?;
        may_close(&desk, close)?;
        desk.board(self.github, close.issue, self.dry)?;
        let card = desk.card(close.issue)?;
        let mut why = close.why.trim().to_owned();
        if let Some(moved) = close.moved_to {
            add(&mut why, format_args!("\n\nWhat's left is tracked in #{moved}."));
        }
        let (reason, says) = match close.outcome {
            Outcome::Done => ("COMPLETED", "done"),
            Outcome::NotPlanned => ("NOT_PLANNED", "not planned"),
        };
        let mut change = Change::default();
        change.comment(&card.id, card.number, &why);
        change.add(
            "closeIssue",
            "CloseIssueInput",
            json!({ "issueId": card.id, "stateReason": reason }),
            format!("#{} closed as {says}", card.number),
        );
        set_status(&desk, &mut change, card, Status::Done)?;
        self.finish(&change, &self.after_closing(card)?)
    }

    fn after_closing(&self, card: &Card) -> anyhow::Result<Vec<String>> {
        let mut near: Vec<u64> = card.blocking.iter().filter(|l| l.open).map(|l| l.number).collect();
        let parent = card.parent.as_ref().filter(|p| p.open).map(|p| p.number);
        near.extend(parent);
        if near.is_empty() {
            return Ok(Vec::new());
        }
        let desk = Desk::load(self.github, &near)?;
        let mut notes = Vec::new();
        for link in card.blocking.iter().filter(|l| l.open) {
            let waits: Vec<u64> = desk
                .card(link.number)?
                .waits_for()
                .into_iter()
                .filter(|n| *n != card.number)
                .collect();
            notes.push(if waits.is_empty() {
                format!("#{0} is free to start: board set {0} --status ready", link.number)
            } else {
                format!("#{} still waits for {}", link.number, numbers(&waits))
            });
        }
        if let Some(parent) = parent {
            let tally = desk.card(parent)?.children;
            if tally.done + 1 >= tally.total {
                notes.push(format!(
                    "That was the last open sub-issue of #{parent}. Review it: board show {parent}"
                ));
            }
        }
        Ok(notes)
    }
}

fn may_close(desk: &Desk, close: &Close) -> anyhow::Result<()> {
    let card = desk.card(close.issue)?;
    let number = card.number;
    ensure!(card.open, "#{number} is already closed");
    if let Some(moved) = close.moved_to {
        ensure!(moved != number, "#{number} can't take over from itself");
        desk.open(moved)?;
    }
    ensure!(
        card.children.done == card.children.total,
        "#{number} has {} open sub-issues: board tree {number}",
        card.children.total - card.children.done
    );
    let open = criteria(&card.body).iter().filter(|c| !c.done).count();
    ensure!(
        close.outcome == Outcome::NotPlanned || open == 0 || close.moved_to.is_some(),
        "#{number} has {open} open criteria. Tick what is proven (board tick {number} N), or name the issue that takes over the rest with --moved-to"
    );
    Ok(())
}
