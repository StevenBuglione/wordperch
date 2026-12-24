use std::collections::BTreeMap;
use std::sync::Arc;

use super::document::{Addresses, Document, Download, FORMAT, Limits, PLATFORMS};
use super::programs::Program;
use super::{LaunchMode, SignInMethod};
use crate::Refused;

const KEY: &str = "plugin:";
const NOT_OFFERED: &str = "The plugin names no download for it";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplied {
    pub program: Program,
    pub document: Document,
    pub plugin: String,
    pub reviewed: bool,
}

pub type SuppliedFn = Arc<dyn Fn() -> Vec<Arc<Supplied>> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub terms: String,
    pub version: String,
    pub downloads: BTreeMap<String, Download>,
    pub hosts: Vec<String>,
    pub limits: Limits,
    pub sign_in: SignInMethod,
    pub plugin_sha256: String,
    pub reviewed: bool,
}

impl Supplied {
    pub fn of(described: Described, addresses: Addresses) -> Result<Self, Refused> {
        let program = Program {
            id: described.id.clone().into(),
            provider: described.id.clone().into(),
            label: described.name.clone().into(),
            name: described.name.into(),
            vendor: described.vendor.into(),
            terms: described.terms.into(),
            sources: described
                .downloads
                .values()
                .map(|one| one.source.clone().into())
                .collect(),
            domains: described
                .hosts
                .iter()
                .map(|host| host.strip_prefix("*.").unwrap_or(host).to_owned().into())
                .collect(),
            launch: LaunchMode::StreamJson,
            sign_in: described.sign_in,
            memory_mib: described.limits.memory_mib,
            processes: described.limits.processes,
            needs_libraries: true,
            companions: Vec::new().into(),
        };
        let unavailable = PLATFORMS
            .into_iter()
            .filter(|platform| !described.downloads.contains_key(*platform))
            .map(|platform| (platform.to_owned(), NOT_OFFERED.to_owned()))
            .collect();
        let document = Document {
            format: FORMAT,
            program: described.id,
            version: described.version,
            revision: 1,
            minimum_wordperch: "0.0".to_owned(),
            downloads: described.downloads,
            unavailable,
            hosts: described.hosts,
            tools: Vec::new(),
            sign_in: described.sign_in,
            launch: LaunchMode::StreamJson,
            limits: described.limits,
        };
        document.check(&program, addresses)?;
        Ok(Self {
            program,
            document,
            plugin: described.plugin_sha256,
            reviewed: described.reviewed,
        })
    }

    pub(super) fn key(&self) -> String {
        format!("{KEY}{}", self.plugin)
    }
}

pub(crate) fn plugin_key(key: &str) -> bool {
    key.starts_with(KEY)
}
