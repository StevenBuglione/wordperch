use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::problem::Problem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Check {
    Installation,
    Disk,
    Settings,
    Database,
    Key,
    Service,
    Startup,
    Owner,
    Address,
    Certificate,
    Library,
    Plugins,
    Sandbox,
    Backups,
    Updates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Condition {
    #[schemars(description = "Nothing is wrong.")]
    Good,
    #[schemars(description = "It was wrong, and --fix repaired it.")]
    Fixed,
    #[schemars(description = "The server works, but someone should know this.")]
    Notice,
    #[schemars(description = "Something doesn't work until this is fixed.")]
    Broken,
    #[schemars(description = "It couldn't be checked. The message says why.")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub check: Check,
    pub condition: Condition,
    pub message: String,
    pub problem: Option<Problem>,
    #[schemars(description = "The page of the app where a person can fix it. It holds no code or key.")]
    pub link: Option<String>,
}

impl Finding {
    fn plain(check: Check, condition: Condition, message: impl Into<String>) -> Self {
        Self {
            check,
            condition,
            message: message.into(),
            problem: None,
            link: None,
        }
    }

    pub fn good(check: Check, message: impl Into<String>) -> Self {
        Self::plain(check, Condition::Good, message)
    }

    pub fn unknown(check: Check, message: impl Into<String>) -> Self {
        Self::plain(check, Condition::Unknown, message)
    }

    pub fn notice(check: Check, problem: Problem) -> Self {
        Self {
            problem: Some(problem.clone()),
            ..Self::plain(check, Condition::Notice, problem.message)
        }
    }

    pub fn broken(check: Check, problem: Problem) -> Self {
        Self {
            condition: Condition::Broken,
            ..Self::notice(check, problem)
        }
    }

    #[must_use]
    pub fn at(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Checkup {
    pub folder: String,
    #[schemars(description = "Whether nothing is broken. Notices don't count.")]
    pub healthy: bool,
    #[schemars(description = "Every check, causes before what follows from them.")]
    pub findings: Vec<Finding>,
}

impl Checkup {
    pub fn new(folder: String, mut findings: Vec<Finding>) -> Self {
        findings.sort_by_key(|found| found.check);
        Self {
            folder,
            healthy: findings.iter().all(|found| found.condition != Condition::Broken),
            findings,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Logs {
    #[schemars(description = "Problems the server recorded, newest first. They hold no reading content or secrets.")]
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    #[schemars(description = "Pass it to wordperch logs for more about this problem.")]
    pub number: i64,
    pub message: String,
    pub severity: String,
    pub times: u32,
    #[schemars(description = "In Unix milliseconds, like every time here.")]
    pub first: i64,
    pub last: i64,
    #[schemars(description = "Whether a phone, TV or browser reported it instead of the server.")]
    pub from_device: bool,
    pub more: Option<More>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct More {
    #[schemars(description = "What the server calls this problem, for searching its code and issues.")]
    pub names: Vec<String>,
    #[schemars(description = "Where in the code it happened, when that is known.")]
    pub places: Vec<String>,
    pub app: Option<String>,
    pub system: Option<String>,
    pub server: String,
    #[schemars(description = "What happened just before, oldest first.")]
    pub before: Vec<Before>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Before {
    pub at: i64,
    pub message: String,
    pub name: String,
}
