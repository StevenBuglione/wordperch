//! What a provider declares, as the provider contract checks it (Kotlin `ProviderDeclaration` and its parts in
//! `plugins/api/…/Intelligence.kt`, with each `problems()` rule as Kotlin writes it).
//!
//! The server's own `wordperch_intelligence::providers::Declaration` keeps only what the routes show, because Rust
//! registers no provider from a plugin. The contract needs the whole declaration, so it lives here: a provider's
//! contract test restates its Kotlin `DECLARATION`, and the adapter checks the parts the server keeps agree.

#![allow(clippy::expect_used, reason = "fixed patterns")]

use std::sync::LazyLock;

use regex::Regex;
use wordperch_domain::kotlin;

fn pattern(text: &str) -> Regex {
    Regex::new(&format!("^(?:{text})$")).expect("pattern")
}

static ID: LazyLock<Regex> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{1,39}"));
static WORD: LazyLock<Regex> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{0,39}"));
const NAME: &str = "[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+";
static HOST: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("(\\*\\.)?{NAME}")));
static SITE: LazyLock<Regex> = LazyLock::new(|| pattern(NAME));
static MONOGRAM: LazyLock<Regex> = LazyLock::new(|| pattern("[A-Za-z0-9]{1,2}"));
static MODEL: LazyLock<Regex> = LazyLock::new(|| pattern("[A-Za-z0-9][A-Za-z0-9._:/@+-]{0,127}"));
static PROGRAM: LazyLock<Regex> = LazyLock::new(|| pattern("[a-z][a-z0-9-]{0,39}"));
static VERSION: LazyLock<Regex> = LazyLock::new(|| pattern("[0-9A-Za-z][0-9A-Za-z.+-]{0,39}"));
static SHA256: LazyLock<Regex> = LazyLock::new(|| pattern("[0-9a-f]{64}"));
static BASE_IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern("[a-z0-9./_-]+@sha256:[0-9a-f]{64}"));
static TOOL: LazyLock<Regex> = LazyLock::new(|| pattern("wordperch:[a-z][a-z0-9_]{0,39}|files:/work"));
static SCOPE: LazyLock<Regex> = LazyLock::new(|| pattern("[A-Za-z0-9:/._ -]{1,200}"));
static CLIENT: LazyLock<Regex> = LazyLock::new(|| pattern("[A-Za-z0-9._~:-]{1,200}"));

/// The reading tasks core knows, text in and text out (`TaskCapability.TASKS`).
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
/// The modality tasks, in Kotlin's order (`TaskCapability.MODALITY_TASKS`).
pub const MODALITY_TASKS: [&str; 4] = [SPEECH, TRANSCRIPTION, IMAGE_DESCRIPTION, CONVERSATION];
/// Save a bookmark where the reader is, the one action core knows (`ActionCapability.BOOKMARK`).
pub const BOOKMARK: &str = "bookmark";

/// Where `ActionCapability.ACTIONS` says each action may come from.
pub fn action_tasks(action: &str) -> Option<&'static [&'static str]> {
    (action == BOOKMARK).then_some(&[CONVERSATION][..])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modality {
    Text,
    Image,
    Voice,
}

/// What a modality task takes and gives, sorted (`MODALITY_TASKS[task]`).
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

/// One task and the exact modalities it takes (`TaskCapability`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCapability {
    pub task: String,
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub live: bool,
    pub prose: bool,
}

impl TaskCapability {
    /// `task`, text in and text out.
    pub fn text(task: &str) -> Self {
        Self {
            task: task.to_owned(),
            input: vec![Modality::Text],
            output: vec![Modality::Text],
            live: false,
            prose: false,
        }
    }

    /// A modality task with exactly the modalities it takes, live only for the conversation.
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

/// Plain sentences for consent and approval screens (`Disclosure`).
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
                && (kotlin::is_blank(text) || kotlin::utf16_len(text) > 400)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Acp,
    StreamJson,
    AppServer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    None,
    PasteCode,
    DeviceCode,
    OauthRelay,
}

/// How core builds and runs an agent program (`HarnessRecipe`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessRecipe {
    pub program: String,
    pub version: String,
    pub source: String,
    pub sha256: Option<String>,
    pub signature: Option<String>,
    pub base_image: Option<String>,
    pub launch: LaunchMode,
    pub egress: Vec<String>,
    pub tools: Vec<String>,
    pub sign_in: SignInMethod,
    pub unmodified: bool,
    pub memory_mib: i32,
    pub processes: i32,
}

impl HarnessRecipe {
    pub fn problems(&self, destination: Destination, account: AccountModel) -> Vec<String> {
        let mut out = Vec::new();
        let mut add = |ok: bool, text: &str| {
            if !ok {
                out.push(text.to_owned());
            }
        };
        add(PROGRAM.is_match(&self.program), "program must be a lowercase word");
        add(VERSION.is_match(&self.version), "version is invalid");
        add(self.source.starts_with("https://"), "source must be an https address");
        add(
            self.sha256.is_some() != self.signature.is_some(),
            "give exactly one of sha256 and signature",
        );
        add(
            self.sha256.as_deref().is_none_or(|s| SHA256.is_match(s)),
            "sha256 must be 64 lowercase hex digits",
        );
        add(
            self.signature.as_deref().is_none_or(|s| s.starts_with("https://")),
            "signature must be an https address",
        );
        add(
            self.base_image.as_deref().is_none_or(|s| BASE_IMAGE.is_match(s)),
            "baseImage must be pinned by digest",
        );
        add(
            !(self.egress.is_empty() && destination == Destination::Remote),
            "a remote harness needs egress hosts",
        );
        for host in &self.egress {
            if !HOST.is_match(host) {
                out.push(format!("egress host '{host}' is invalid"));
            }
        }
        for tool in &self.tools {
            if !TOOL.is_match(tool) {
                out.push(format!("tool '{tool}' is not allowed"));
            }
        }
        if account == AccountModel::ReaderSignIn && self.sign_in == SignInMethod::None {
            out.push("a reader sign-in needs a method".to_owned());
        }
        if !(128..=8192).contains(&self.memory_mib) || !(16..=4096).contains(&self.processes) {
            out.push("limits are out of range".to_owned());
        }
        out
    }
}

/// A provider's OAuth device endpoints (`DeviceSignInEndpoints`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSignIn {
    pub host: String,
    pub device_endpoint: String,
    pub token_endpoint: String,
    pub verification_host: String,
    pub scope: Option<String>,
    pub client_id: Option<String>,
    pub registration_endpoint: Option<String>,
}

impl DeviceSignIn {
    /// Whether `name` is the host or under it.
    pub fn within(&self, name: &str) -> bool {
        let (name, host) = (name.to_lowercase(), self.host.to_lowercase());
        name == host || name.ends_with(&format!(".{host}"))
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !SITE.is_match(&self.host) {
            out.push(format!("device sign-in host '{}' is invalid", self.host));
        }
        let mut addresses = vec![
            ("deviceEndpoint", &self.device_endpoint),
            ("tokenEndpoint", &self.token_endpoint),
        ];
        if let Some(registration) = &self.registration_endpoint {
            addresses.push(("registrationEndpoint", registration));
        }
        for (name, address) in addresses {
            if !self.https_here(address) {
                out.push(format!("{name} must be an https address on {}", self.host));
            }
        }
        if !self.within(&self.verification_host) {
            out.push(format!("verificationHost must be {} or under it", self.host));
        }
        if self.scope.as_deref().is_some_and(|s| !SCOPE.is_match(s)) {
            out.push("scope is invalid".to_owned());
        }
        if self.client_id.is_none() == self.registration_endpoint.is_none() {
            out.push("give exactly one of clientId and registrationEndpoint".to_owned());
        }
        if self.client_id.as_deref().is_some_and(|c| !CLIENT.is_match(c)) {
            out.push("clientId is invalid".to_owned());
        }
        out
    }

    /// `https://<host here>[:443]/…` with no user part, as `java.net.URI` reads it.
    fn https_here(&self, address: &str) -> bool {
        let Some(rest) = address.strip_prefix("https://") else {
            return false;
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return false;
        }
        let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
        (port.is_empty() || port == "443") && self.within(host)
    }
}

/// How core draws a provider (`Branding`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branding {
    pub monogram: String,
    pub site: Option<String>,
    pub via: Option<String>,
}

impl Branding {
    pub fn problems(&self, declaration: &Declaration) -> Vec<String> {
        let mut out = Vec::new();
        if !MONOGRAM.is_match(&self.monogram) {
            out.push("monogram must be one or two letters or digits".to_owned());
        }
        if let Some(site) = &self.site {
            if declaration.destination == Destination::Local {
                out.push("a local provider has no site of its own".to_owned());
            } else if !SITE.is_match(site) || !declaration.reaches(site) {
                out.push(format!("site '{site}' is not a host the provider declares"));
            }
        }
        if let Some(via) = &self.via {
            if declaration.execution != Execution::Harness {
                out.push("only a harness carries requests through another program".to_owned());
            }
            if kotlin::is_blank(via)
                || kotlin::utf16_len(via) > 40
                || via.to_lowercase() == declaration.label.to_lowercase()
            {
                out.push("via must name another program".to_owned());
            }
        }
        out
    }

    /// What Settings shows: the provider, and the program that carries its requests.
    pub fn name(&self, label: &str) -> String {
        match &self.via {
            None => label.to_owned(),
            Some(via) => format!("{label} through {via}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelSource {
    Default,
    Declared,
    Configured,
    Account,
}

/// One model a reader may choose (`ModelInfo`). Empty `tasks` runs every declared task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
    pub tasks: Vec<String>,
}

impl ModelInfo {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            tasks: Vec::new(),
        }
    }

    pub fn problems(&self, declared: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        if !MODEL.is_match(&self.id) {
            out.push(format!("model id '{}' is invalid", self.id));
        }
        if kotlin::is_blank(&self.label) || kotlin::utf16_len(&self.label) > 60 {
            out.push("model label must be 1 to 60 characters".to_owned());
        }
        for task in &self.tasks {
            if !declared.contains(task) {
                out.push(format!(
                    "model '{}' runs '{task}', which the provider doesn't declare",
                    self.id
                ));
            }
        }
        out
    }
}

/// Where the models a reader may choose come from (`ModelDiscovery`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDiscovery {
    pub source: ModelSource,
    pub models: Vec<ModelInfo>,
}

impl ModelDiscovery {
    pub fn problems(&self, declaration: &Declaration) -> Vec<String> {
        let tasks = declaration.task_names();
        let mut out = Vec::new();
        match self.source {
            ModelSource::Declared if self.models.is_empty() => {
                out.push("declared models need at least one model".to_owned());
            }
            ModelSource::Declared => {}
            _ if !self.models.is_empty() => {
                out.push("only declared models are listed in the declaration".to_owned());
            }
            _ => {}
        }
        if self.source == ModelSource::Account && !declaration.account.per_reader() {
            out.push("an account's models need an account for each reader".to_owned());
        }
        for model in &self.models {
            out.extend(model.problems(&tasks));
        }
        if distinct(self.models.iter().map(|m| &m.id)) != self.models.len() {
            out.push("models repeat".to_owned());
        }
        out
    }
}

/// One reader action a provider may propose, and its task (`ActionCapability`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCapability {
    pub action: String,
    pub task: String,
}

impl ActionCapability {
    pub fn problems(&self, declared: &[String]) -> Vec<String> {
        let (action, task) = (&self.action, &self.task);
        match action_tasks(action) {
            None => vec![format!("unknown action '{action}'")],
            Some(from) if !from.contains(&task.as_str()) => {
                vec![format!("action '{action}' comes only from {from:?}, not '{task}'")]
            }
            Some(_) if !declared.contains(task) => {
                vec![format!("action '{action}' needs the '{task}' task declared")]
            }
            Some(_) => Vec::new(),
        }
    }
}

fn distinct<'a>(items: impl Iterator<Item = &'a String>) -> usize {
    items.collect::<std::collections::BTreeSet<_>>().len()
}

/// What a provider is (`ProviderDeclaration`).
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

    /// The reasons this declaration can't be registered; empty when it is valid.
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
        if !ID.is_match(&self.id) {
            out.push("id must be a lowercase word, such as openrouter".to_owned());
        }
        if kotlin::is_blank(&self.label) || kotlin::utf16_len(&self.label) > 40 {
            out.push("label must be 1 to 40 characters".to_owned());
        }
        if !WORD.is_match(&self.recipient) {
            out.push("recipient must be a lowercase word".to_owned());
        }
        if !WORD.is_match(&self.payer) {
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
            if !HOST.is_match(host) {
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

    /// Whether `host`, as a task reported it, is one this provider declared: a host, its recipe's egress or sign-in.
    pub fn declares(&self, host: &str) -> bool {
        let name = host.to_lowercase();
        let within = |declared: &str| match declared.strip_prefix('*') {
            Some(suffix) => name.ends_with(suffix),
            None => name == declared,
        };
        self.reachable().any(|d| within(d)) || self.device_sign_in.as_ref().is_some_and(|d| d.within(host))
    }

    /// Whether `site` is a declared host or under the same domain as one, such as `platform.openai.com`.
    pub fn reaches(&self, site: &str) -> bool {
        self.declares(site)
            || self.reachable().any(|declared| {
                let declared = declared.strip_prefix("*.").unwrap_or(declared);
                let parent = declared.split_once('.').map_or("", |(_, rest)| rest);
                parent.contains('.') && (site == parent || site.ends_with(&format!(".{parent}")))
            })
    }

    /// The task capability named `task`, if declared.
    pub fn task(&self, task: &str) -> Option<&TaskCapability> {
        self.tasks.iter().find(|t| t.task == task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_sites_read_as_kotlin_reads_them() {
        let declaration = Declaration {
            id: "fake".into(),
            label: "Fake".into(),
            execution: Execution::InProcess,
            destination: Destination::Remote,
            recipient: "example".into(),
            payer: "none".into(),
            account: AccountModel::ReaderKey,
            tasks: vec![TaskCapability::text("explain")],
            disclosure: Disclosure {
                cost: "Free.".into(),
                data_handling: "Nothing kept.".into(),
                licensing: "Tests.".into(),
                sign_in: Some("A key.".into()),
            },
            recipe: None,
            device_sign_in: None,
            hosts: vec!["api.example.com".into(), "*.cdn.example.org".into()],
            branding: Some(Branding {
                monogram: "FK".into(),
                site: Some("platform.example.com".into()),
                via: None,
            }),
            models: None,
            actions: Vec::new(),
        };
        assert_eq!(declaration.problems(), Vec::<String>::new());
        assert!(declaration.declares("API.example.com"));
        assert!(declaration.declares("x.cdn.example.org"));
        assert!(!declaration.declares("example.com"));
        assert!(declaration.reaches("example.com"));
        assert!(!declaration.reaches("other.net"));
        let mut harness = declaration.clone();
        harness.execution = Execution::Harness;
        assert!(harness.problems().contains(&"a harness needs a recipe".to_owned()));
        assert!(
            harness
                .problems()
                .contains(&"a harness lists its hosts in its recipe's egress".to_owned())
        );
    }

    #[test]
    fn modality_tasks_take_exactly_their_modalities() {
        for task in MODALITY_TASKS {
            assert_eq!(
                TaskCapability::modality(task).problems(),
                Vec::<String>::new(),
                "{task}"
            );
        }
        let mut wrong = TaskCapability::modality(SPEECH);
        wrong.input.push(Modality::Image);
        assert_eq!(wrong.problems().len(), 1);
        let mut live = TaskCapability::text("explain");
        live.live = true;
        assert!(live.problems().len() >= 2);
    }
}
