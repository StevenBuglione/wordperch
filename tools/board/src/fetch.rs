use std::collections::BTreeMap;

use anyhow::Context as _;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::github::{OWNER, PROJECT, REPOSITORY, Transport, data};
use crate::model::{Area, Card, Horizon, Link, Priority, Status, Tally};

pub(crate) const CARD: &str = "fragment Card on Issue {
  id number title body state updatedAt authorAssociation author { login }
  labels(first: 20) { nodes { name } } assignees(first: 5) { nodes { login } } milestone { title }
  parent { id number title state } subIssuesSummary { total completed }
  blockedBy(first: 30) { nodes { number title state } } blocking(first: 30) { nodes { number title state } }
  projectItems(first: 5) { nodes { id project { number }
    status: fieldValueByName(name: \"Status\") { ...Choice }
    priority: fieldValueByName(name: \"Priority\") { ...Choice }
    horizon: fieldValueByName(name: \"Horizon\") { ...Choice }
    area: fieldValueByName(name: \"Workstream\") { ...Choice } } }
}
fragment Choice on ProjectV2ItemFieldSingleSelectValue { name }";

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Person {
    login: String,
}

#[derive(Deserialize)]
struct Titled {
    title: String,
}

#[derive(Deserialize)]
struct RawLink {
    id: Option<String>,
    number: u64,
    title: String,
    state: String,
}

#[derive(Deserialize)]
struct Summary {
    total: u64,
    completed: u64,
}

#[derive(Deserialize)]
struct Numbered {
    number: u64,
}

#[derive(Deserialize)]
struct Choice {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    project: Numbered,
    status: Option<Choice>,
    priority: Option<Choice>,
    horizon: Option<Choice>,
    area: Option<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCard {
    id: String,
    number: u64,
    title: String,
    body: String,
    state: String,
    updated_at: String,
    author_association: String,
    author: Option<Person>,
    labels: Nodes<Named>,
    assignees: Nodes<Person>,
    milestone: Option<Titled>,
    parent: Option<RawLink>,
    sub_issues_summary: Summary,
    blocked_by: Nodes<RawLink>,
    blocking: Nodes<RawLink>,
    project_items: Nodes<Item>,
}

impl From<RawLink> for Link {
    fn from(raw: RawLink) -> Self {
        Self {
            id: raw.id,
            number: raw.number,
            title: raw.title,
            open: raw.state == "OPEN",
        }
    }
}

fn chosen<T>(choice: Option<Choice>, named: impl Fn(&str) -> Option<T>) -> Option<T> {
    choice.and_then(|c| c.name).and_then(|name| named(&name))
}

pub(crate) fn outside(association: &str) -> bool {
    !matches!(association, "OWNER" | "MEMBER" | "COLLABORATOR")
}

impl From<RawCard> for Card {
    fn from(raw: RawCard) -> Self {
        let mut card = Self {
            id: raw.id,
            number: raw.number,
            title: raw.title,
            body: raw.body.replace("\r\n", "\n"),
            open: raw.state == "OPEN",
            updated: raw.updated_at,
            author: raw.author.map_or_else(|| "ghost".to_owned(), |a| a.login),
            outside: outside(&raw.author_association),
            labels: raw.labels.nodes.into_iter().map(|l| l.name).collect(),
            assignees: raw.assignees.nodes.into_iter().map(|a| a.login).collect(),
            milestone: raw.milestone.map(|m| m.title),
            parent: raw.parent.map(Link::from),
            children: Tally {
                done: raw.sub_issues_summary.completed,
                total: raw.sub_issues_summary.total,
            },
            blocked_by: raw.blocked_by.nodes.into_iter().map(Link::from).collect(),
            blocking: raw.blocking.nodes.into_iter().map(Link::from).collect(),
            ..Self::default()
        };
        if let Some(item) = raw
            .project_items
            .nodes
            .into_iter()
            .find(|i| i.project.number == PROJECT)
        {
            card.item = Some(item.id);
            card.status = chosen(item.status, Status::named);
            card.priority = chosen(item.priority, Priority::named);
            card.horizon = chosen(item.horizon, Horizon::named);
            card.area = chosen(item.area, Area::named);
        }
        card
    }
}

pub(crate) fn card(value: Value) -> anyhow::Result<Card> {
    let raw: RawCard = serde_json::from_value(value).context("reading an issue from GitHub's answer")?;
    Ok(raw.into())
}

pub(crate) fn cards(github: &impl Transport, state: &str) -> anyhow::Result<BTreeMap<u64, Card>> {
    let query = format!(
        "query($owner: String!, $name: String!, $state: [IssueState!], $after: String) {{
          repository(owner: $owner, name: $name) {{
            issues(first: 100, after: $after, states: $state) {{ pageInfo {{ hasNextPage endCursor }} nodes {{ ...Card }} }}
          }}
        }}
        {CARD}"
    );
    let mut found = BTreeMap::new();
    let mut after = Value::Null;
    loop {
        let variables = json!({ "owner": OWNER, "name": REPOSITORY, "state": [state], "after": after });
        let mut reply = data(github.send(&query, &variables)?)?;
        let page = reply
            .pointer_mut("/repository/issues")
            .map(Value::take)
            .context("GitHub returned no issues")?;
        let nodes = page.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
        for node in nodes {
            let card = card(node)?;
            found.insert(card.number, card);
        }
        if page.pointer("/pageInfo/hasNextPage").and_then(Value::as_bool) != Some(true) {
            return Ok(found);
        }
        after = page.pointer("/pageInfo/endCursor").cloned().unwrap_or_default();
    }
}
