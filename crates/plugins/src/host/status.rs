use std::collections::HashMap;

use wordperch_contract::types::{
    PluginContract, PluginData, PluginDeclaration, PluginInfo, PluginPayer, PluginSignIn, PluginStatus, SettingInfo,
    SettingSpec as WireSpec, SettingType as WireType,
};

use super::Entry;
use crate::blocks::Blocks;
use crate::manifest::declared::{Payer, SINCE_MINOR, SignIn};
use crate::manifest::{KeyUse, Manifest, SettingSpec, SettingType};
use crate::package::Package;
use crate::reviewed::{DEVELOPER_OFF, shipped};
use crate::service::{ADDRESS, CERTIFICATE, KEY};
use crate::state::Record;

pub(crate) struct Standing {
    pub(super) developer: bool,
    pub(super) blocks: Blocks,
}

impl Standing {
    pub(crate) fn blocked(&self, package: &Package) -> Option<String> {
        self.blocks.package(package)
    }
}

pub(super) fn file_of(entry: &Entry) -> &str {
    match entry {
        Entry::Valid { file, .. } | Entry::Invalid { file, .. } | Entry::Java { file, .. } => file,
    }
}

pub(super) fn reviewed(package: &Package, record: Option<&Record>) -> bool {
    shipped(&package.sha256) || record.and_then(|record| record.reviewed.as_deref()) == Some(package.sha256.as_str())
}

pub(super) fn blocker(package: &Package, record: Option<&Record>, standing: &Standing) -> Option<PluginStatus> {
    if standing.blocked(package).is_some() {
        return Some(PluginStatus::Disabled);
    }
    if !standing.developer && !reviewed(package, record) {
        return Some(PluginStatus::Disabled);
    }
    let manifest = &package.manifest;
    let Some(record) = record else {
        return Some(PluginStatus::AwaitingApproval);
    };
    if !manifest
        .permissions
        .iter()
        .all(|permission| record.granted.contains(permission))
    {
        return Some(PluginStatus::AwaitingApproval);
    }
    if !record.enabled {
        return Some(PluginStatus::Disabled);
    }
    if !missing_settings(manifest, Some(record)).is_empty() {
        return Some(PluginStatus::NeedsSettings);
    }
    None
}

fn service_settings(manifest: &Manifest) -> Vec<SettingSpec> {
    let Some(service) = &manifest.service else {
        return Vec::new();
    };
    let field = |key: &str, label: String, kind, required, help: &str| SettingSpec {
        key: key.to_owned(),
        label,
        kind,
        required,
        help: help.to_owned(),
    };
    let label = &service.label;
    let mut fields = vec![field(
        ADDRESS,
        format!("{label} address"),
        SettingType::Text,
        true,
        &service.help,
    )];
    if service.key != KeyUse::None {
        let required = service.key == KeyUse::Required;
        fields.push(field(
            KEY,
            format!("{label} key"),
            SettingType::Secret,
            required,
            "WordPerch keeps it and adds it to each request. The plugin never sees it.",
        ));
    }
    fields.push(field(
        CERTIFICATE,
        format!("{label} certificate"),
        SettingType::Text,
        false,
        "Only for a server with its own certificate authority. Paste the PEM file.",
    ));
    fields
}

pub(super) fn missing_settings(manifest: &Manifest, record: Option<&Record>) -> Vec<String> {
    let empty = |key: &str| record.and_then(|record| record.setting(key)).is_none_or(str::is_empty);
    let service = service_settings(manifest);
    let service = service
        .iter()
        .filter(|spec| spec.required && empty(&spec.key))
        .map(|spec| spec.label.clone());
    let own = manifest
        .settings
        .iter()
        .filter(|spec| spec.required && empty(&spec.key))
        .map(|spec| spec.key.clone());
    service.chain(own).collect()
}

pub(crate) fn data(manifest: &Manifest) -> Option<PluginData> {
    manifest.data.as_ref().map(|data| PluginData {
        sends: data.sends.clone(),
        to: data.to.clone(),
        kept: data.kept.clone(),
        paid_by: match data.paid_by {
            Payer::Nobody => PluginPayer::Nobody,
            Payer::Owner => PluginPayer::Owner,
            Payer::Reader => PluginPayer::Reader,
        },
        sign_in: match data.sign_in {
            SignIn::None => PluginSignIn::None,
            SignIn::OwnerKey => PluginSignIn::OwnerKey,
            SignIn::Reader => PluginSignIn::Reader,
        },
    })
}

fn declares(manifest: &Manifest) -> Option<PluginDeclaration> {
    (manifest.api_minor >= SINCE_MINOR).then(|| PluginDeclaration {
        provides: manifest
            .provides
            .iter()
            .map(|one| PluginContract {
                contract: one.contract.clone(),
                version: one.version,
            })
            .collect(),
        data: data(manifest),
    })
}

pub(super) fn unreadable(id: &str, file: &str, status: PluginStatus, problem: &str) -> PluginInfo {
    PluginInfo {
        id: id.to_owned(),
        name: file.to_owned(),
        version: String::new(),
        description: String::new(),
        author: String::new(),
        status,
        problem: Some(problem.to_owned()),
        file: file.to_owned(),
        sha256: None,
        permissions: Some(Vec::new()),
        granted: Some(Vec::new()),
        settings: Some(Vec::new()),
        reviewed: None,
        declares: None,
        runs: None,
        blocked: None,
    }
}

pub(super) fn info(
    file: &str,
    package: &Package,
    record: Option<&Record>,
    loaded: &HashMap<String, String>,
    failures: &HashMap<String, (String, String)>,
    standing: &Standing,
) -> PluginInfo {
    let manifest = &package.manifest;
    let failure = failures
        .get(&manifest.id)
        .filter(|(digest, _)| *digest == package.sha256)
        .map(|(_, problem)| problem.clone());
    let status = if package.pinned() {
        if record.and_then(|r| r.setting(super::providers::PIN)) == Some(package.sha256.as_str()) {
            blocker(package, record, standing).unwrap_or(PluginStatus::Active)
        } else {
            PluginStatus::AwaitingApproval
        }
    } else if manifest.voice.is_some() {
        blocker(package, record, standing).unwrap_or(PluginStatus::Active)
    } else if loaded.get(&manifest.id) == Some(&package.sha256) {
        PluginStatus::Active
    } else if failure.is_some() {
        PluginStatus::Failed
    } else {
        blocker(package, record, standing).unwrap_or(PluginStatus::Failed)
    };
    let missing = missing_settings(manifest, record);
    let reviewed = reviewed(package, record);
    let refused = (!standing.developer && !reviewed).then(|| DEVELOPER_OFF.to_owned());
    let blocked = standing.blocked(package);
    let problem = blocked
        .clone()
        .or(refused)
        .or(failure)
        .or_else(|| (!missing.is_empty()).then(|| format!("Set {} first.", missing.join(", "))));
    let settings = service_settings(manifest)
        .iter()
        .chain(&manifest.settings)
        .map(|spec| {
            let value = record.and_then(|record| record.setting(&spec.key));
            SettingInfo {
                spec: WireSpec {
                    key: spec.key.clone(),
                    label: spec.label.clone(),
                    r#type: Some(match spec.kind {
                        SettingType::Text => WireType::Text,
                        SettingType::Secret => WireType::Secret,
                        SettingType::Boolean => WireType::Boolean,
                    }),
                    required: Some(spec.required),
                    help: Some(spec.help.clone()),
                },
                is_set: value.is_some_and(|value| !value.is_empty()),
                value: value.filter(|_| spec.kind != SettingType::Secret).map(str::to_owned),
            }
        })
        .collect();
    PluginInfo {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.clone(),
        status,
        problem,
        file: file.to_owned(),
        sha256: Some(package.sha256.clone()),
        permissions: Some(manifest.permissions.clone()),
        granted: Some(record.map_or_else(Vec::new, |record| record.granted.iter().cloned().collect())),
        settings: Some(settings),
        reviewed: Some(reviewed),
        declares: declares(manifest),
        runs: super::harnesses::program(package, reviewed),
        blocked,
    }
}
