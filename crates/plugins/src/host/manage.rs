use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::SystemTime;

use wordperch_contract::types::{PluginChangeHow, PluginInfo};
use wordperch_core::language::Language;

use super::package::{self, InvalidPlugin, Package};
use super::{Entry, Host, HostError, lock};
use crate::manifest::{SettingType, length};
use crate::reviewed;
use crate::state::{self, Record};

impl Host {
    pub async fn install(&self, bytes: Arc<[u8]>) -> Result<PluginInfo, HostError> {
        if bytes.len() > package::MAX_BYTES {
            return Err(InvalidPlugin("The plugin is larger than 64 MiB.".into()).into());
        }
        let package = self.inspect(Arc::clone(&bytes)).await?;
        let id = package.manifest.id.clone();
        self.admit(&package)?;
        let _changing = self.0.changes.lock().await;
        let before = self.snapshot(&id)?;
        self.place(&package, &bytes)?;
        let sha256 = package.sha256.clone();
        lock(&self.0.shared).compiled.insert(sha256.clone(), package);
        self.reconcile_locked().await?;
        let info = self
            .info(&id)?
            .ok_or_else(|| HostError::Invalid("The plugin disappeared during installation.".into()))?;
        if let Some(before) = before.filter(|before| before.sha256() != sha256) {
            self.keep_previous(&before, &info, PluginChangeHow::Owner)?;
        }
        Ok(info)
    }

    pub(super) fn place(&self, package: &Package, bytes: &[u8]) -> Result<(), HostError> {
        let id = &package.manifest.id;
        let temp = self.0.incoming.join(format!("upload-{}.wasm", &package.sha256[..16]));
        std::fs::write(&temp, bytes)?;
        let target = self.0.directory.join(format!("{id}.wasm"));
        let others: Vec<String> = lock(&self.0.shared)
            .known
            .iter()
            .filter_map(|entry| match entry {
                Entry::Valid { file, package } if package.manifest.id == *id => Some(file.clone()),
                Entry::Valid { .. } | Entry::Invalid { .. } | Entry::Java { .. } => None,
            })
            .collect();
        for other in others {
            let path = self.0.directory.join(other);
            if path != target {
                drop(std::fs::remove_file(path));
            }
        }
        let placed = std::fs::rename(&temp, &target).and_then(|()| {
            let file = std::fs::File::options().write(true).open(&target)?;
            file.set_modified(SystemTime::now() - self.0.options.settle)
        });
        if let Err(error) = placed {
            drop(std::fs::remove_file(&temp));
            return Err(error.into());
        }
        Ok(())
    }

    fn vouched(&self, package: &Package) -> bool {
        reviewed::shipped(&package.sha256) || lock(&self.0.shared).vouched.as_deref() == Some(package.sha256.as_str())
    }

    pub(super) fn admit(&self, package: &Package) -> Result<(), HostError> {
        let standing = self.standing()?;
        if let Some(why) = standing.blocked(package) {
            return Err(InvalidPlugin(why).into());
        }
        let known = state::record(&self.0.services.store, &package.manifest.id)?;
        let reviewed = self.vouched(package) || super::status::reviewed(package, known.as_ref());
        if !reviewed && super::harnesses::describes_no_program(package) {
            return Err(InvalidPlugin(super::harnesses::NO_PROGRAM.into()).into());
        }
        if reviewed || standing.developer {
            return Ok(());
        }
        Err(InvalidPlugin(reviewed::developer_off(Language::English).into()).into())
    }

    pub async fn uninstall(&self, id: &str, keep_data: bool) -> Result<bool, HostError> {
        let _changing = self.0.changes.lock().await;
        let file = lock(&self.0.shared).known.iter().find_map(|entry| match entry {
            Entry::Valid { file, package } if package.manifest.id == id => Some(file.clone()),
            Entry::Java { file, id: java } if java == id => Some(file.clone()),
            Entry::Valid { .. } | Entry::Invalid { .. } | Entry::Java { .. } => None,
        });
        let Some(file) = file else { return Ok(false) };
        match std::fs::remove_file(self.0.directory.join(file)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.reconcile_locked().await?;
        self.forget_previous(id)?;
        let store = &self.0.services.store;
        crate::versions::no_longer_waits(store, id)?;
        if !keep_data {
            state::delete(store, id)?;
        } else if let Some(record) = state::record(store, id)? {
            let enabled = false;
            state::save(store, &Record { enabled, ..record })?;
        }
        Ok(true)
    }

    pub async fn approve(&self, id: &str, permissions: &[String]) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        let (_, package) = self.valid(id).ok_or(HostError::NotFound)?;
        self.approve_locked(&package, permissions, true).await
    }

    pub(super) async fn approve_locked(
        &self,
        package: &Package,
        permissions: &[String],
        enabled: bool,
    ) -> Result<PluginInfo, HostError> {
        let id = &package.manifest.id;
        let requested: BTreeSet<String> = package.manifest.permissions.iter().cloned().collect();
        if permissions.iter().cloned().collect::<BTreeSet<_>>() != requested {
            return Err(HostError::Invalid(
                "Approve the exact permissions the plugin requests.".into(),
            ));
        }
        self.admit(package)?;
        let reviewed = self.vouched(package).then(|| package.sha256.clone());
        let store = &self.0.services.store;
        let mut settings = state::record(store, id)?.map_or_else(Vec::new, |record| record.settings);
        if package.pinned() {
            settings = vec![(super::providers::PIN.to_owned(), package.sha256.clone())];
        }
        state::save(
            store,
            &Record {
                id: id.to_owned(),
                enabled,
                granted: requested,
                settings,
                reviewed,
            },
        )?;
        lock(&self.0.shared).failures.remove(id);
        self.settled(id).await
    }

    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        self.valid(id).ok_or(HostError::NotFound)?;
        let store = &self.0.services.store;
        let record = state::record(store, id)?.unwrap_or_else(|| Record::new(id));
        state::save(store, &Record { enabled, ..record })?;
        if enabled {
            lock(&self.0.shared).failures.remove(id);
        }
        self.settled(id).await
    }

    pub async fn configure(&self, id: &str, values: &[(String, String)]) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        let (_, package) = self.valid(id).ok_or(HostError::NotFound)?;
        let store = &self.0.services.store;
        let mut record = state::record(store, id)?.unwrap_or_else(|| Record::new(id));
        let service = match &package.manifest.service {
            Some(spec) => crate::service::check(spec, Some(&record), values).map_err(HostError::Invalid)?,
            None => Vec::new(),
        };
        for (key, value) in values {
            if service.iter().any(|(reserved, _)| reserved == key) {
                continue;
            }
            let spec = package
                .manifest
                .setting(key)
                .ok_or_else(|| HostError::Invalid(format!("Unknown setting '{key}'.")))?;
            if length(value) > 4000 {
                return Err(HostError::Invalid(
                    "Setting values are limited to 4000 characters.".into(),
                ));
            }
            if spec.kind == SettingType::Boolean && !["", "true", "false"].contains(&value.as_str()) {
                return Err(HostError::Invalid(format!("'{key}' is true or false.")));
            }
        }
        for (key, value) in values {
            match record.settings.iter_mut().find(|(saved, _)| saved == key) {
                Some((_, saved)) => saved.clone_from(value),
                None => record.settings.push((key.clone(), value.clone())),
            }
        }
        record.settings.retain(|(_, value)| !value.is_empty());
        state::save(store, &record)?;
        lock(&self.0.shared).failures.remove(id);
        if !service.is_empty() {
            let current = lock(&self.0.shared).loaded.remove(id);
            if let Some(current) = current {
                self.unload(&current).await;
            }
        }
        self.settled(id).await
    }

    async fn settled(&self, id: &str) -> Result<PluginInfo, HostError> {
        self.reconcile_locked().await?;
        self.info(id)?.ok_or(HostError::NotFound)
    }
}
