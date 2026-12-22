use anyhow::{Context as _, bail, ensure};
use serde_json::{Value, json};

use super::set::board_fields;
use super::{Writer, text};
use crate::body::criteria;
use crate::change::Change;
use crate::cli::{Fields, New};
use crate::desk::{Desk, add_to_board};
use crate::github::{OWNER, REPOSITORY, Transport, data};
use crate::model::{Card, Status};
use crate::private;

impl<T: Transport> Writer<'_, T> {
    pub(crate) fn file(&self, new: &New, similar: &[&Card]) -> anyhow::Result<String> {
        let text = text(&new.text)?;
        private::refuse(&new.title)?;
        private::refuse(&text)?;
        ensure!(!text.trim().is_empty(), "describe the outcome and how to check it");
        if !similar.is_empty() && !new.distinct {
            let found: Vec<String> = similar.iter().map(|c| format!("  #{} {}", c.number, c.title)).collect();
            bail!(
                "open issues with similar titles:\n{}\nUpdate one of those, or add --distinct",
                found.join("\n")
            );
        }
        let wanted: Vec<u64> = new.fields.parent.into_iter().collect();
        let desk = Desk::load(self.github, &wanted)?;
        let mut labels = new.fields.label.clone();
        if new.fields.priority.is_none() && !labels.iter().any(|l| l == "triage") {
            labels.push("triage".to_owned());
        }
        let status = new.fields.status.unwrap_or(Status::Backlog);
        ensure!(
            matches!(status, Status::Backlog | Status::Ready),
            "a new issue starts in Backlog or Ready"
        );
        let milestone = match &new.fields.milestone {
            Some(name) => Some(desk.milestone(name)?.id.clone()),
            None => None,
        };
        let parent = match new.fields.parent {
            Some(number) => Some(desk.open(number)?.id.clone()),
            None => None,
        };
        let input = json!({
            "repositoryId": desk.repository,
            "title": new.title,
            "body": text,
            "labelIds": desk.labels(&labels)?,
            "milestoneId": milestone,
            "parentIssueId": parent,
        });
        if self.dry {
            return Ok(format!("Would file: {} [{}]\n", new.title, labels.join(", ")));
        }
        let mut card = self.create(&input)?;
        self.cache.forget();
        card.item = Some(
            add_to_board(self.github, &desk.project, &card.id)
                .with_context(|| format!("#{} was filed, but isn't on the board yet", card.number))?,
        );
        let mut change = Change::default();
        let fields = Fields {
            status: Some(status),
            priority: new.fields.priority,
            horizon: new.fields.horizon,
            area: new.fields.area,
            milestone: None,
            label: Vec::new(),
            parent: None,
        };
        board_fields(&desk, &mut change, &card, &fields)?;
        let mut notes = vec![format!(
            "Filed #{0}: https://github.com/{OWNER}/{REPOSITORY}/issues/{0}",
            card.number
        )];
        if criteria(&text).is_empty() {
            notes.push("It has no acceptance criteria. Add them as \"- [ ] ...\" lines before it is Ready.".to_owned());
        }
        self.finish(&change, &notes)
            .with_context(|| format!("#{} was filed, but its fields weren't set", card.number))
    }

    fn create(&self, input: &Value) -> anyhow::Result<Card> {
        let query = "mutation($input: CreateIssueInput!) { createIssue(input: $input) { issue { id number title } } }";
        let reply = data(self.github.send(query, &json!({ "input": input }))?)?;
        let issue = reply.pointer("/createIssue/issue").context("GitHub filed no issue")?;
        let text = |key: &str| issue.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        Ok(Card {
            id: text("id"),
            title: text("title"),
            number: issue
                .get("number")
                .and_then(Value::as_u64)
                .context("the new issue has no number")?,
            open: true,
            ..Card::default()
        })
    }
}
