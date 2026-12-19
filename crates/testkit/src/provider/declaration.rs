use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16;

mod models;
mod recipe;

pub use models::{ActionCapability, ModelDiscovery, ModelInfo, ModelSource};
pub use recipe::{Branding, DeviceSignIn, HarnessRecipe, LaunchMode, SignInMethod};

fn pattern(text: &str) -> Option<Regex> {
    Regex::new(&format!("^(?:{text})$")).ok()
}

fn matches(pattern: &LazyLock<Option<Regex>>, text: &str) -> bool {
    pattern.as_ref().is_some_and(|pattern| pattern.is_match(text))
}

static ID: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{1,39}"));
static WORD: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{0,39}"));
const NAME: &str = "[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+";
static HOST: LazyLock<Option<Regex>> = LazyLock::new(|| pattern(&format!("(\\*\\.)?{NAME}")));
static SITE: LazyLock<Option<Regex>> = LazyLock::new(|| pattern(NAME));
static MONOGRAM: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[A-Za-z0-9]{1,2}"));
static MODEL: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[A-Za-z0-9][A-Za-z0-9._:/@+-]{0,127}"));
static PROGRAM: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{0,39}"));
static VERSION: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[0-9A-Za-z][0-9A-Za-z.+-]{0,39}"));
static SHA256: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[0-9a-f]{64}"));
static BASE_IMAGE: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[a-z0-9./_-]+@sha256:[0-9a-f]{64}"));
static TOOL: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("wordperch:[a-z][a-z0-9_]{0,39}|files:/work"));
static SCOPE: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[A-Za-z0-9:/._ -]{1,200}"));
static CLIENT: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("[A-Za-z0-9._~:-]{1,200}"));

pub const TASKS: [&str; 8] = [
    "explain",
    "ask",
    "recap",
    "quiz",
    "xray",
    "word",
    "study_prompt",
    "chapter_summary",
];
pub const SPEECH: &str = "speech";
pub const TRANSCRIPTION: &str = "transcription";
pub const IMAGE_DESCRIPTION: &str = "image_description";
pub const CONVERSATION: &str = "conversation";
pub const MODALITY_TASKS: [&str; 4] = [SPEECH, TRANSCRIPTION, IMAGE_DESCRIPTION, CONVERSATION];
pub const BOOKMARK: &str = "bookmark";

pub fn action_tasks(action: &str) -> Option<&'static [&'static str]> {
    (action == BOOKMARK).then_some(&[CONVERSATION][..])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modality {
    Text,
    Image,
    Voice,
}

pub fn modality_io(task: &str) -> Option<(Vec<Modality>, Vec<Modality>)> {
    use Modality::{Image, Text, Voice};
    match task {
        SPEECH => Some((vec![Text], vec![Voice])),
        TRANSCRIPTION => Some((vec![Voice], vec![Text])),
        IMAGE_DESCRIPTION => Some((vec![Text, Image], vec![Text])),
        CONVERSATION => Some((vec![Voice], vec![Voice])),
        _ => None,
    }
}

fn sorted(list: &[Modality]) -> Vec<Modality> {
    let mut list = list.to_vec();
    list.sort();
    list.dedup();
    list
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Execution {
    InProcess,
    Harness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountModel {
    None,
    HouseholdKey,
    ReaderSignIn,
    ReaderKey,
}

impl AccountModel {
    pub const fn per_reader(self) -> bool {
        matches!(self, Self::ReaderSignIn | Self::ReaderKey)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCapability {
    pub task: String,
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub live: bool,
    pub prose: bool,
}

impl TaskCapability {
    pub fn text(task: &str) -> Self {
        Self {
            task: task.to_owned(),
            input: vec![Modality::Text],
            output: vec![Modality::Text],
            live: false,
            prose: false,
        }
    }

    pub fn modality(task: &str) -> Self {
        let (input, output) = modality_io(task).unwrap_or_default();
        Self {
            task: task.to_owned(),
            input,
            output,
            live: task == CONVERSATION,
            prose: false,
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let task = &self.task;
        let mut out = Vec::new();
        if !TASKS.contains(&task.as_str()) && modality_io(task).is_none() {
            out.push(format!("unknown task '{task}'"));
        }
        if self.input.is_empty() || self.output.is_empty() {
            out.push(format!("task '{task}' needs an input and an output"));
        }
        if self.live && (!self.input.contains(&Modality::Voice) || !self.output.contains(&Modality::Voice)) {
            out.push(format!("a live task '{task}' needs voice both ways"));
        }
        if self.prose && task != "ask" {
            out.push(format!("only Ask answers in prose, not '{task}'"));
        }
        if self.live && task != CONVERSATION {
            out.push(format!("only the conversation is live, not '{task}'"));
        }
        if self.output.contains(&Modality::Image) {
            out.push(format!("task '{task}' can't make images"));
        }
        if let Some((from, to)) = modality_io(task)
            && (sorted(&self.input) != from || sorted(&self.output) != to || self.live != (task == CONVERSATION))
        {
            let live = if task == CONVERSATION { ", live" } else { "" };
            out.push(format!("task '{task}' takes {from:?} and gives {to:?}{live}"));
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disclosure {
    pub cost: String,
    pub data_handling: String,
    pub licensing: String,
    pub sign_in: Option<String>,
}

impl Disclosure {
    pub fn problems(&self, account: AccountModel) -> Vec<String> {
        let mut out = Vec::new();
        let fields = [
            ("cost", Some(&self.cost)),
            ("dataHandling", Some(&self.data_handling)),
            ("licensing", Some(&self.licensing)),
            ("signIn", self.sign_in.as_ref()),
        ];
        for (name, text) in fields {
            if let Some(text) = text
                && (utf16::is_blank(text) || utf16::utf16_len(text) > 400)
            {
                out.push(format!("{name} must be 1 to 400 characters"));
            }
        }
        if account.per_reader() && self.sign_in.is_none() {
            out.push("describe how a reader signs in".to_owned());
        }
        out
    }
}

fn distinct<'a>(items: impl Iterator<Item = &'a String>) -> usize {
    items.collect::<std::collections::BTreeSet<_>>().len()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: String,
    pub label: String,
    pub execution: Execution,
    pub destination: Destination,
    pub recipient: String,
    pub payer: String,
    pub account: AccountModel,
    pub tasks: Vec<TaskCapability>,
    pub disclosure: Disclosure,
    pub recipe: Option<HarnessRecipe>,
    pub device_sign_in: Option<DeviceSignIn>,
    pub hosts: Vec<String>,
    pub branding: Option<Branding>,
    pub models: Option<ModelDiscovery>,
    pub actions: Vec<ActionCapability>,
}

impl Declaration {
    pub fn task_names(&self) -> Vec<String> {
        self.tasks.iter().map(|t| t.task.clone()).collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = self.identity_problems();
        for task in &self.tasks {
            out.extend(task.problems());
        }
        out.extend(self.disclosure.problems(self.account));
        if let Some(device) = &self.device_sign_in {
            if self.account != AccountModel::ReaderSignIn {
                out.push("only a reader sign-in has device sign-in endpoints".to_owned());
            }
            out.extend(device.problems());
        }
        match (self.execution, &self.recipe) {
            (Execution::Harness, Some(recipe)) => out.extend(recipe.problems(self.destination, self.account)),
            (Execution::Harness, None) => out.push("a harness needs a recipe".to_owned()),
            (Execution::InProcess, Some(_)) => out.push("only a harness has a recipe".to_owned()),
            (Execution::InProcess, None) => {}
        }
        if self.destination == Destination::Local && self.account == AccountModel::ReaderSignIn {
            out.push("a local model has no reader sign-in".to_owned());
        }
        out.extend(self.host_problems());
        if let Some(branding) = &self.branding {
            out.extend(branding.problems(self));
        }
        if let Some(models) = &self.models {
            out.extend(models.problems(self));
        }
        let tasks = self.task_names();
        for action in &self.actions {
            out.extend(action.problems(&tasks));
        }
        let actions: std::collections::BTreeSet<_> = self.actions.iter().map(|a| (&a.action, &a.task)).collect();
        if actions.len() != self.actions.len() {
            out.push("actions repeat".to_owned());
        }
        out
    }

    fn identity_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !matches(&ID, &self.id) {
            out.push("id must be a lowercase word, such as openrouter".to_owned());
        }
        if utf16::is_blank(&self.label) || utf16::utf16_len(&self.label) > 40 {
            out.push("label must be 1 to 40 characters".to_owned());
        }
        if !matches(&WORD, &self.recipient) {
            out.push("recipient must be a lowercase word".to_owned());
        }
        if !matches(&WORD, &self.payer) {
            out.push("payer must be a lowercase word".to_owned());
        }
        if self.tasks.is_empty() {
            out.push("declare at least one task".to_owned());
        }
        if distinct(self.tasks.iter().map(|t| &t.task)) != self.tasks.len() {
            out.push("tasks repeat".to_owned());
        }
        out
    }

    fn host_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for host in &self.hosts {
            if !matches(&HOST, host) {
                out.push(format!("host '{host}' is invalid"));
            }
        }
        if distinct(self.hosts.iter()) != self.hosts.len() {
            out.push("hosts repeat".to_owned());
        }
        let remote_in_process = self.execution == Execution::InProcess && self.destination == Destination::Remote;
        if self.execution == Execution::Harness && !self.hosts.is_empty() {
            out.push("a harness lists its hosts in its recipe's egress".to_owned());
        } else if self.destination == Destination::Local && !self.hosts.is_empty() {
            out.push("a local provider reaches only its configured address".to_owned());
        } else if remote_in_process && self.hosts.is_empty() {
            out.push("a remote provider declares the hosts it contacts".to_owned());
        }
        out
    }

    fn reachable(&self) -> impl Iterator<Item = &String> {
        self.hosts
            .iter()
            .chain(self.recipe.iter().flat_map(|r| r.egress.iter()))
    }

    pub fn declares(&self, host: &str) -> bool {
        let name = host.to_lowercase();
        let within = |declared: &str| match declared.strip_prefix('*') {
            Some(suffix) => name.ends_with(suffix),
            None => name == declared,
        };
        self.reachable().any(|d| within(d)) || self.device_sign_in.as_ref().is_some_and(|d| d.within(host))
    }

    pub fn reaches(&self, site: &str) -> bool {
        self.declares(site)
            || self.reachable().any(|declared| {
                let declared = declared.strip_prefix("*.").unwrap_or(declared);
                let parent = declared.split_once('.').map_or("", |(_, rest)| rest);
                parent.contains('.') && (site == parent || site.ends_with(&format!(".{parent}")))
            })
    }

    pub fn task(&self, task: &str) -> Option<&TaskCapability> {
        self.tasks.iter().find(|t| t.task == task)
    }
}

#[cfg(test)]
mod tests;
