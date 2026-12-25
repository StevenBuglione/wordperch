use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Descriptor, Platform, hex, sha256};

pub const STATEMENT: &str = "https://in-toto.io/Statement/v1";
pub const PREDICATE: &str = "https://wordperch.org/qualification/v1";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Statement {
    #[serde(rename = "_type")]
    pub kind: String,
    pub subject: [Subject; 1],
    pub predicate_type: String,
    pub predicate: Qualification,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    pub name: String,
    pub digest: Digest,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Digest {
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Qualification {
    pub platform: Platform,
    pub runner: String,
    pub policy: String,
    pub sdk: String,
    pub host: String,
    pub helpers: Option<String>,
    pub issued_at: i64,
    pub expires_at: i64,
    pub outcomes: Vec<Outcome>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    Failed,
    Skipped,
    Unsupported,
    TimedOut,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub check: String,
    pub status: Status,
}

#[derive(Debug)]
pub struct Trust<'a> {
    pub now: i64,
    pub maximum_age: i64,
    pub host: &'a str,
    pub runner: &'a str,
    pub policy: &'a str,
    pub sdk: &'a str,
    pub helpers: Option<&'a str>,
    pub platform: Platform,
}

impl Statement {
    pub fn verify(&self, descriptor: &[u8], trust: &Trust<'_>) -> Result<Descriptor, &'static str> {
        let release: Descriptor = serde_json::from_slice(descriptor).map_err(|_| "Unreadable release descriptor.")?;
        let [subject] = &self.subject;
        if self.kind != STATEMENT
            || self.predicate_type != PREDICATE
            || subject.name != release.id
            || subject.digest.sha256 != sha256(descriptor)
        {
            return Err("Evidence does not identify this exact release.");
        }
        let report = &self.predicate;
        if !release.inputs.platforms.contains(&trust.platform)
            || report.platform != trust.platform
            || report.runner != trust.runner
            || report.host != trust.host
            || report.policy != trust.policy
            || report.sdk != trust.sdk
            || report.helpers.as_deref() != trust.helpers
            || release.program.is_some() != report.helpers.is_some()
            || report.helpers.as_deref().is_some_and(|value| !hex(value))
            || ![&report.host, &report.runner, &report.policy, &report.sdk]
                .into_iter()
                .all(|value| hex(value))
        {
            return Err("Evidence does not match the trusted platform, tools or policy.");
        }
        if report.issued_at < 0
            || report.issued_at > trust.now
            || report.expires_at <= trust.now
            || report.expires_at.saturating_sub(report.issued_at) > trust.maximum_age
        {
            return Err("Evidence is stale or not yet valid.");
        }
        let mut passed = BTreeSet::new();
        for outcome in &report.outcomes {
            if !matches!(outcome.status, Status::Passed) || !passed.insert(outcome.check.clone()) {
                return Err("A qualification check failed, was skipped or was repeated.");
            }
        }
        if !release.required().is_subset(&passed) {
            return Err("A mandatory qualification check is missing.");
        }
        Ok(release)
    }
}
