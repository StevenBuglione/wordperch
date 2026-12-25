use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::manifest::Manifest;
use super::package::sha256;

#[path = "release/evidence.rs"]
pub mod evidence;

pub const MEDIA_TYPE: &str = "application/vnd.wordperch.plugin.release.v1+json";
pub const CHANNEL_TYPE: &str = "application/vnd.wordperch.plugin.channel.v2+json";

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    Wasm,
    LinuxAmd64,
    LinuxArm64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub repository: String,
    pub digest: String,
}

pub fn hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}

fn component(text: &str) -> bool {
    let alnum = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    text.len() <= 128
        && text.bytes().next().is_some_and(alnum)
        && text.bytes().next_back().is_some_and(alnum)
        && text.bytes().all(|c| alnum(c) || b"._-".contains(&c))
}

impl Artifact {
    pub fn permitted(&self, scope: &str) -> bool {
        self.repository.len() <= 255
            && self.repository.split('/').all(component)
            && self
                .repository
                .strip_prefix(scope)
                .is_some_and(|rest| rest.starts_with('/'))
            && self.digest.strip_prefix("sha256:").is_some_and(hex)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inputs {
    pub namespace: String,
    pub revision: u64,
    pub minimum_host: String,
    pub package: Artifact,
    pub platforms: Vec<Platform>,
    pub recipe: Option<Artifact>,
    pub suite: Option<Artifact>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Descriptor {
    pub media_type: String,
    pub inputs: Inputs,
    pub id: String,
    pub version: String,
    pub api: String,
    pub sha256: String,
    pub size: u64,
    pub permissions: Vec<String>,
    pub contracts: Vec<String>,
    pub program: Option<String>,
    pub voice: bool,
}

fn version(text: &str) -> bool {
    text.split('.').count() == 3
        && text.split('.').all(|part| {
            (part == "0" || !part.starts_with('0'))
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<i32>().is_ok()
        })
}

impl Inputs {
    fn validate(&self, manifest: &Manifest) -> Result<(), &'static str> {
        if self.revision == 0 || !version(&self.minimum_host) {
            return Err("Use a positive release revision and a three-part minimum host version.");
        }
        let assets = std::iter::once(&self.package).chain(&self.recipe).chain(&self.suite);
        if !self.namespace.split('/').all(component)
            || !assets.into_iter().all(|asset| asset.permitted(&self.namespace))
        {
            return Err("Each artifact needs a SHA-256 digest and a path in this namespace.");
        }
        let platforms = &self.platforms;
        if platforms.is_empty() || !platforms.windows(2).all(|pair| matches!(pair, [a,b] if a < b)) {
            return Err("Name the supported platforms once each in order.");
        }
        if let Some(harness) = &manifest.harness {
            if platforms.contains(&Platform::Wasm) || harness.supply.is_some() == self.recipe.is_some() {
                return Err("A native program needs native platforms and exactly one source of build instructions.");
            }
        } else if self.recipe.is_some() || platforms.as_slice() != [Platform::Wasm] {
            return Err("A WebAssembly plugin needs only the wasm platform and cannot install a program.");
        }
        Ok(())
    }
}

impl Descriptor {
    pub fn prepare(inputs: Inputs, manifest: &Manifest, bytes: &[u8]) -> Result<Self, &'static str> {
        inputs.validate(manifest)?;
        let mut permissions = manifest.permissions.clone();
        permissions.sort();
        let mut contracts = manifest
            .provides
            .iter()
            .map(|p| format!("{}@{}", p.contract, p.version))
            .collect::<Vec<_>>();
        contracts.sort();
        Ok(Self {
            inputs,
            media_type: MEDIA_TYPE.into(),
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            api: format!("{}.{}", manifest.api, manifest.api_minor),
            sha256: sha256(bytes),
            size: u64::try_from(bytes.len()).map_err(|_| "Package is too large.")?,
            contracts,
            permissions,
            program: manifest.harness.as_ref().map(|h| h.program.clone()),
            voice: manifest.voice.is_some() || manifest.harness.as_ref().is_some_and(|h| !h.voices.is_empty()),
        })
    }

    pub fn check(&self, manifest: &Manifest, bytes: &[u8]) -> Result<(), &'static str> {
        if *self == Self::prepare(self.inputs.clone(), manifest, bytes)? {
            Ok(())
        } else {
            Err("Release metadata does not match the verified component.")
        }
    }

    pub fn required(&self) -> BTreeSet<String> {
        let mut checks = BTreeSet::from([String::from("manifest"), String::from("contract")]);
        checks.extend(self.contracts.iter().cloned());
        if self.program.is_some() {
            checks.extend(
                [
                    "local-build",
                    "isolation",
                    "sign-in-cancel",
                    "model-list",
                    "stream",
                    "stop",
                    "tool-refusal",
                ]
                .map(String::from),
            );
        }
        if self.voice {
            checks.extend(["duplex", "interrupt", "reconnect", "stop"].map(String::from));
        }
        if self.inputs.suite.is_some() {
            checks.insert(String::from("publisher-suite"));
        }
        checks
    }
}
