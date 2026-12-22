use anyhow::ensure;
use serde_json::json;

use super::{Writer, may_become, set_status};
use crate::change::Change;
use crate::cli::{Fields, Set};
use crate::desk::Desk;
use crate::github::Transport;
use crate::model::{Area, Card, Horizon, Priority, Status};
use crate::private;

impl<T: Transport> Writer<'_, T> {
    pub(crate) fn set(&self, set: &Set) -> anyhow::Result<String> {
        let mut wanted = set.issues.clone();
        wanted.extend(set.fields.parent);
        ensure!(
            set.title.is_none() || set.issues.len() == 1,
            "a title belongs to one issue"
        );
        private::refuse(set.title.as_deref().unwrap_or_default())?;
        private::refuse(set.why.as_deref().unwrap_or_default())?;
        let mut desk = Desk::load(self.github, &wanted)?;
        let mut change = Change::default();
        for number in &set.issues {
            let finishing = set.fields.status == Some(Status::Done) && !desk.card(*number)?.open;
            if !finishing {
                desk.open(*number)?;
            }
            if let Some(to) = set.fields.status {
                may_become(desk.card(*number)?, to, set.why.as_deref())?;
            }
        }
        for number in &set.issues {
            desk.board(self.github, *number, self.dry)?;
            let card = desk.card(*number)?;
            issue_text(&desk, &mut change, card, set)?;
            relations(&desk, &mut change, card, set)?;
            board_fields(&desk, &mut change, card, &set.fields)?;
            if let Some(why) = &set.why {
                change.comment(&card.id, card.number, why);
            }
        }
        self.finish(&change, &[])
    }
}

fn issue_text(desk: &Desk, change: &mut Change, card: &Card, set: &Set) -> anyhow::Result<()> {
    if let Some(title) = set.title.as_ref().filter(|title| **title != card.title) {
        change.add(
            "updateIssue",
            "UpdateIssueInput",
            json!({ "id": card.id, "title": title }),
            format!("#{} title: {title}", card.number),
        );
    }
    if let Some(name) = &set.fields.milestone {
        let id = if name.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(desk.milestone(name)?.id.clone())
        };
        change.add(
            "updateIssue",
            "UpdateIssueInput",
            json!({ "id": card.id, "milestoneId": id }),
            format!("#{} milestone: {name}", card.number),
        );
    }
    let add: Vec<String> = set
        .fields
        .label
        .iter()
        .filter(|l| !card.labels.contains(l))
        .cloned()
        .collect();
    let remove: Vec<String> = set
        .unlabel
        .iter()
        .filter(|l| card.labels.contains(l))
        .cloned()
        .collect();
    for (names, mutation, input, sign) in [
        (add, "addLabelsToLabelable", "AddLabelsToLabelableInput", "+"),
        (
            remove,
            "removeLabelsFromLabelable",
            "RemoveLabelsFromLabelableInput",
            "-",
        ),
    ] {
        if !names.is_empty() {
            change.add(
                mutation,
                input,
                json!({ "labelableId": card.id, "labelIds": desk.labels(&names)? }),
                format!("#{} labels: {sign}{}", card.number, names.join(", ")),
            );
        }
    }
    Ok(())
}

fn relations(desk: &Desk, change: &mut Change, card: &Card, set: &Set) -> anyhow::Result<()> {
    let current = card.parent.as_ref().map(|p| p.number);
    if let Some(number) = set.fields.parent.filter(|n| Some(*n) != current) {
        ensure!(number != card.number, "#{number} can't be its own parent");
        change.add(
            "addSubIssue",
            "AddSubIssueInput",
            json!({ "issueId": desk.open(number)?.id, "subIssueId": card.id, "replaceParent": true }),
            format!("#{} is under #{number}", card.number),
        );
    }
    if set.no_parent
        && let Some(number) = current
    {
        let parent = card.parent.as_ref().and_then(|p| p.id.clone());
        change.add(
            "removeSubIssue",
            "RemoveSubIssueInput",
            json!({ "issueId": parent, "subIssueId": card.id }),
            format!("#{} is no longer under #{number}", card.number),
        );
    }
    Ok(())
}

pub(super) fn board_fields(desk: &Desk, change: &mut Change, card: &Card, fields: &Fields) -> anyhow::Result<()> {
    if let Some(to) = fields.status {
        set_status(desk, change, card, to)?;
    }
    if let Some(to) = fields.priority {
        desk.field(
            change,
            card,
            ("Priority", to.label()),
            card.priority.map(Priority::label),
        )?;
    }
    if let Some(to) = fields.horizon {
        desk.field(change, card, ("Horizon", to.label()), card.horizon.map(Horizon::label))?;
    }
    if let Some(to) = fields.area {
        desk.field(change, card, ("Workstream", to.label()), card.area.map(Area::label))?;
    }
    Ok(())
}
