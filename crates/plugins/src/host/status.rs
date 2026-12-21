use std::collections::HashMap;

use wordperch_contract::types::{
    PluginInfo, PluginStatus, SettingInfo, SettingSpec as WireSpec, SettingType as WireType,
};

use super::Entry;
use crate::manifest::{Manifest, SettingType};
use crate::package::Package;
use crate::reviewed::{DEVELOPER_OFF, shipped};
use crate::state::Record;

pub(super) fn file_of(entry: &Entry) -> &str {
    match entry {
        Entry::Valid { file, .. } | Entry::Invalid { file, .. } | Entry::Java { file, .. } => file,
    }
}

pub(super) fn reviewed(package: &Package, record: Option<&Record>) -> bool {
    shipped(&package.sha256) || record.and_then(|record| record.reviewed.as_deref()) == Some(package.sha256.as_str())
}

pub(super) fn blocker(package: &Package, record: Option<&Record>, developer: bool) -> Option<PluginStatus> {
    if !developer && !reviewed(package, record) {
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

pub(super) fn missing_settings(manifest: &Manifest, record: Option<&Record>) -> Vec<String> {
    manifest
        .settings
        .iter()
        .filter(|spec| {
            spec.required
                && record
                    .and_then(|record| record.setting(&spec.key))
                    .is_none_or(str::is_empty)
        })
        .map(|spec| spec.key.clone())
        .collect()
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
    }
}

pub(super) fn info(
    file: &str,
    package: &Package,
    record: Option<&Record>,
    loaded: &HashMap<String, String>,
    failures: &HashMap<String, (String, String)>,
    developer: bool,
) -> PluginInfo {
    let manifest = &package.manifest;
    let failure = failures
        .get(&manifest.id)
        .filter(|(digest, _)| *digest == package.sha256)
        .map(|(_, problem)| problem.clone());
    let status = if package.provider() {
        if record.and_then(|r| r.setting(super::providers::PIN)) == Some(package.sha256.as_str()) {
            blocker(package, record, developer).unwrap_or(PluginStatus::Active)
        } else {
            PluginStatus::AwaitingApproval
        }
    } else if loaded.get(&manifest.id) == Some(&package.sha256) {
        PluginStatus::Active
    } else if failure.is_some() {
        PluginStatus::Failed
    } else {
        blocker(package, record, developer).unwrap_or(PluginStatus::Failed)
    };
    let missing = missing_settings(manifest, record);
    let reviewed = reviewed(package, record);
    let refused = (!developer && !reviewed).then(|| DEVELOPER_OFF.to_owned());
    let problem = refused
        .or(failure)
        .or_else(|| (!missing.is_empty()).then(|| format!("Set {} first.", missing.join(", "))));
    let settings = manifest
        .settings
        .iter()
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
    }
}
