use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Context as _, bail};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::change::Change;
use crate::fetch::{self, CARD};
use crate::github::{OWNER, PROJECT, REPOSITORY, Transport, data};
use crate::model::Card;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Entry {
    pub(crate) id: String,
    #[serde(alias = "title", alias = "login")]
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
struct Field {
    id: Option<String>,
    name: Option<String>,
    options: Option<Vec<Entry>>,
}

pub(crate) struct Desk {
    pub(crate) repository: String,
    pub(crate) project: String,
    pub(crate) viewer: Entry,
    fields: Vec<Field>,
    milestones: Vec<Entry>,
    labels: Vec<Entry>,
    pub(crate) cards: BTreeMap<u64, Card>,
}

fn take<T: serde::de::DeserializeOwned>(reply: &mut Value, path: &str) -> anyhow::Result<T> {
    let found = reply
        .pointer_mut(path)
        .map(Value::take)
        .with_context(|| format!("GitHub's answer has no {path}"))?;
    serde_json::from_value(found).with_context(|| format!("reading {path} from GitHub's answer"))
}

fn named<'a>(entries: &'a [Entry], name: &str, what: &str) -> anyhow::Result<&'a Entry> {
    entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(name))
        .with_context(|| {
            let known: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
            format!("there is no {what} {name}. Known: {}", known.join(", "))
        })
}

impl Desk {
    pub(crate) fn load(github: &impl Transport, wanted: &[u64]) -> anyhow::Result<Self> {
        let mut query = "query($owner: String!, $name: String!, $project: Int!) {
          viewer { id login }
          user(login: $owner) { projectV2(number: $project) { id
            fields(first: 40) { nodes { ... on ProjectV2SingleSelectField { id name options { id name } } } } } }
          repository(owner: $owner, name: $name) { id
            milestones(first: 30, states: OPEN) { nodes { id title } } labels(first: 100) { nodes { id name } }"
            .to_owned();
        let mut wanted = wanted.to_vec();
        wanted.sort_unstable();
        wanted.dedup();
        for number in &wanted {
            write!(query, " i{number}: issue(number: {number}) {{ ...Card }}")?;
        }
        query.push_str(" } }\n");
        if !wanted.is_empty() {
            query.push_str(CARD);
        }
        let variables = json!({ "owner": OWNER, "name": REPOSITORY, "project": PROJECT });
        let mut reply = data(github.send(&query, &variables)?)?;
        let mut cards = BTreeMap::new();
        for number in &wanted {
            let issue: Value = take(&mut reply, &format!("/repository/i{number}"))?;
            if issue.is_null() {
                bail!("there is no issue #{number}");
            }
            cards.insert(*number, fetch::card(issue)?);
        }
        Ok(Self {
            repository: take(&mut reply, "/repository/id")?,
            project: take(&mut reply, "/user/projectV2/id")?,
            viewer: take(&mut reply, "/viewer")?,
            fields: take(&mut reply, "/user/projectV2/fields/nodes")?,
            milestones: take(&mut reply, "/repository/milestones/nodes")?,
            labels: take(&mut reply, "/repository/labels/nodes")?,
            cards,
        })
    }

    pub(crate) fn card(&self, number: u64) -> anyhow::Result<&Card> {
        self.cards
            .get(&number)
            .with_context(|| format!("#{number} was not loaded"))
    }

    pub(crate) fn open(&self, number: u64) -> anyhow::Result<&Card> {
        let card = self.card(number)?;
        anyhow::ensure!(card.open, "#{number} is closed: board reopen {number} --why TEXT first");
        Ok(card)
    }

    pub(crate) fn milestone(&self, name: &str) -> anyhow::Result<&Entry> {
        named(&self.milestones, name, "open milestone")
    }

    pub(crate) fn labels(&self, names: &[String]) -> anyhow::Result<Vec<String>> {
        names
            .iter()
            .map(|name| named(&self.labels, name, "label").map(|e| e.id.clone()))
            .collect()
    }

    pub(crate) fn board(&mut self, github: &impl Transport, number: u64, dry: bool) -> anyhow::Result<()> {
        let card = self.card(number)?;
        if card.item.is_some() {
            return Ok(());
        }
        let item = if dry {
            "not-added".to_owned()
        } else {
            add_to_board(github, &self.project, &card.id)?
        };
        if let Some(card) = self.cards.get_mut(&number) {
            card.item = Some(item);
        }
        Ok(())
    }

    pub(crate) fn field(
        &self,
        change: &mut Change,
        card: &Card,
        (field, to): (&str, &str),
        was: Option<&str>,
    ) -> anyhow::Result<()> {
        if was == Some(to) {
            return Ok(());
        }
        let found = self
            .fields
            .iter()
            .find(|f| f.name.as_deref() == Some(field))
            .with_context(|| format!("the board has no {field} field"))?;
        let option = named(found.options.as_deref().unwrap_or_default(), to, field)?;
        change.add(
            "updateProjectV2ItemFieldValue",
            "UpdateProjectV2ItemFieldValueInput",
            json!({
                "projectId": self.project,
                "itemId": card.item,
                "fieldId": found.id,
                "value": { "singleSelectOptionId": option.id },
            }),
            format!("#{} {field}: {} → {to}", card.number, was.unwrap_or("none")),
        );
        Ok(())
    }
}

pub(crate) fn add_to_board(github: &impl Transport, project: &str, issue: &str) -> anyhow::Result<String> {
    let query = "mutation($input: AddProjectV2ItemByIdInput!) { addProjectV2ItemById(input: $input) { item { id } } }";
    let variables = json!({ "input": { "projectId": project, "contentId": issue } });
    let mut reply = data(github.send(query, &variables)?)?;
    take(&mut reply, "/addProjectV2ItemById/item/id")
}
