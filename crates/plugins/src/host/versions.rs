use std::path::PathBuf;
use std::sync::Arc;

use wordperch_contract::types::{PluginChangeHow, PluginInfo, PluginStatus, PluginUpdateKind};

use super::{Host, HostError, lock};
use crate::harness::{Bounds, Translator, loaded};
use crate::package::{self, InvalidPlugin, Package};
use crate::state::{self, Record};
use crate::versions::{self, Change, Choice, Previous};

const FOLDER: &str = ".previous";
pub const NOTHING_BEFORE: &str = "There's no earlier version to go back to.";

pub(super) struct Snapshot {
    package: Package,
    bytes: Vec<u8>,
    record: Option<Record>,
    storage: Vec<(String, String, i64)>,
    origin: Option<String>,
    active: bool,
}

impl Snapshot {
    pub(super) fn sha256(&self) -> &str {
        &self.package.sha256
    }
}

fn works(before: &Snapshot, after: &PluginInfo, asked: bool) -> bool {
    if before.active {
        return after.status == PluginStatus::Active || (asked && after.status == PluginStatus::NeedsSettings);
    }
    !matches!(after.status, PluginStatus::Failed | PluginStatus::Invalid)
}

impl Host {
    fn now(&self) -> i64 {
        (self.0.services.clock)()
    }

    fn previous_file(&self, id: &str) -> PathBuf {
        self.0.directory.join(FOLDER).join(format!("{id}.wasm"))
    }

    pub(super) fn snapshot(&self, id: &str) -> Result<Option<Snapshot>, HostError> {
        let Some((file, package)) = self.valid(id) else {
            return Ok(None);
        };
        let store = &self.0.services.store;
        let bytes = std::fs::read(self.0.directory.join(file))?;
        if package::sha256(&bytes) != package.sha256 {
            return Ok(None);
        }
        Ok(Some(Snapshot {
            package,
            bytes,
            record: state::record(store, id)?,
            storage: versions::stored(store, id)?,
            origin: versions::origin(store, id)?,
            active: self.info(id)?.is_some_and(|info| info.status == PluginStatus::Active),
        }))
    }

    pub(super) fn keep_previous(
        &self,
        before: &Snapshot,
        after: &PluginInfo,
        how: PluginChangeHow,
    ) -> Result<(), HostError> {
        let id = &before.package.manifest.id;
        let store = &self.0.services.store;
        let file = self.previous_file(id);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&file, &before.bytes)?;
        let record = before.record.as_ref();
        let previous = Previous {
            version: before.package.manifest.version.clone(),
            sha256: before.package.sha256.clone(),
            granted: record.map_or_default(|record| record.granted.clone()),
            reviewed: record.and_then(|record| record.reviewed.clone()),
            origin: before.origin.clone(),
        };
        versions::keep(store, id, &previous, self.now())?;
        versions::note(
            store,
            &Change {
                kind: PluginUpdateKind::Plugin,
                id: id.clone(),
                name: after.name.clone(),
                from: Some(previous.version),
                to: after.version.clone(),
                how,
                at: self.now(),
            },
        )?;
        Ok(())
    }

    pub(super) fn forget_previous(&self, id: &str) -> Result<(), HostError> {
        drop(std::fs::remove_file(self.previous_file(id)));
        Ok(versions::forget(&self.0.services.store, id)?)
    }

    async fn restore(&self, before: &Snapshot) -> Result<(), HostError> {
        let id = &before.package.manifest.id;
        let store = &self.0.services.store;
        let running = lock(&self.0.shared).loaded.remove(id);
        if let Some(running) = running {
            self.unload(&running).await;
        }
        versions::restore_stored(store, id, &before.storage)?;
        match &before.record {
            Some(record) => state::save(store, record)?,
            None => state::forget(store, id)?,
        }
        lock(&self.0.shared).failures.remove(id);
        self.place(&before.package, &before.bytes)?;
        self.reconcile_locked().await
    }

    async fn try_out(&self, package: &Package) -> Result<(), HostError> {
        let mut manifest = package.manifest.clone();
        let Some(spec) = manifest.harness.take() else {
            return Ok(());
        };
        let refused = || HostError::Package(InvalidPlugin("The plugin failed its check.".into()));
        let translator =
            Translator::of(self.0.engine.clone(), &package.component, Bounds::default()).map_err(|_| refused())?;
        loaded(manifest, spec, translator)
            .await
            .map(drop)
            .map_err(|_| refused())
    }

    pub async fn replace(
        &self,
        bytes: Arc<[u8]>,
        permissions: &[String],
        reviewed: bool,
        how: PluginChangeHow,
    ) -> Result<PluginInfo, HostError> {
        if bytes.len() > package::MAX_BYTES {
            return Err(InvalidPlugin("The plugin is larger than 64 MiB.".into()).into());
        }
        if reviewed {
            lock(&self.0.shared).vouched = Some(package::sha256(&bytes));
        }
        let package = self.inspect(Arc::clone(&bytes)).await?;
        self.admit(&package)?;
        self.try_out(&package).await?;
        let id = package.manifest.id.clone();
        let _changing = self.0.changes.lock().await;
        let before = self.snapshot(&id)?;
        self.place(&package, &bytes)?;
        lock(&self.0.shared)
            .compiled
            .insert(package.sha256.clone(), package.clone());
        let known = match &before {
            Some(before) => before.record.clone(),
            None if how == PluginChangeHow::Automatic => state::record(&self.0.services.store, &id)?,
            None => None,
        };
        let enabled = known.is_none_or(|record| record.enabled);
        let installed = self.approve_locked(&package, permissions, enabled).await;
        let Some(before) = before else {
            return installed;
        };
        let problem = match installed {
            Ok(info) if works(&before, &info, how == PluginChangeHow::Owner) => {
                if before.sha256() != package.sha256 {
                    self.keep_previous(&before, &info, how)?;
                }
                return Ok(info);
            }
            Ok(info) => info.problem.unwrap_or_else(|| "It didn't start.".into()),
            Err(error) => error.to_string(),
        };
        self.restore(&before).await?;
        Err(HostError::Invalid(format!(
            "{} {} didn't work, so {} is still in use. {problem}",
            self.name_of(&package.manifest),
            package.manifest.version,
            before.package.manifest.version
        )))
    }

    pub fn can_go_back(&self, id: &str) -> Result<Option<String>, HostError> {
        let kept = versions::previous(&self.0.services.store, id)?;
        Ok(kept
            .filter(|_| self.previous_file(id).is_file() && self.valid(id).is_some())
            .map(|kept| kept.version))
    }

    pub async fn go_back(&self, id: &str) -> Result<PluginInfo, HostError> {
        let nothing = || HostError::Invalid(NOTHING_BEFORE.into());
        let store = &self.0.services.store;
        let _changing = self.0.changes.lock().await;
        let current = self.snapshot(id)?.ok_or(HostError::NotFound)?;
        let previous = versions::previous(store, id)?.ok_or_else(nothing)?;
        let bytes: Arc<[u8]> = std::fs::read(self.previous_file(id)).map_err(|_| nothing())?.into();
        if package::sha256(&bytes) != previous.sha256 {
            return Err(HostError::Invalid(
                "The earlier version's file was changed on the server, so it can't be used.".into(),
            ));
        }
        let package = self.inspect(Arc::clone(&bytes)).await?;
        if let Some(why) = self.standing()?.blocked(&package) {
            return Err(HostError::Invalid(why));
        }
        let mut settings = current
            .record
            .as_ref()
            .map_or_else(Vec::new, |record| record.settings.clone());
        if package.pinned() {
            settings.retain(|(key, _)| key != super::providers::PIN);
            settings.push((super::providers::PIN.to_owned(), package.sha256.clone()));
        }
        let running = lock(&self.0.shared).loaded.remove(id);
        if let Some(running) = running {
            self.unload(&running).await;
        }
        self.place(&package, &bytes)?;
        state::save(
            store,
            &Record {
                id: id.to_owned(),
                enabled: current.record.as_ref().is_none_or(|record| record.enabled),
                granted: previous.granted,
                settings,
                reviewed: previous.reviewed,
            },
        )?;
        lock(&self.0.shared).failures.remove(id);
        self.reconcile_locked().await?;
        let info = self.info(id)?.ok_or(HostError::NotFound)?;
        if !works(&current, &info, true) {
            let problem = info.problem.unwrap_or_default();
            self.restore(&current).await?;
            return Err(HostError::Invalid(format!(
                "{} {} didn't work, so {} is still in use. {problem}",
                info.name, info.version, current.package.manifest.version
            )));
        }
        versions::restore_origin(store, id, previous.origin.as_deref())?;
        self.forget_previous(id)?;
        let left = current.package.manifest.version;
        versions::choose(
            store,
            PluginUpdateKind::Plugin,
            id,
            &left,
            Some(Choice::Rejected),
            self.now(),
        )?;
        versions::note(
            store,
            &Change {
                kind: PluginUpdateKind::Plugin,
                id: id.to_owned(),
                name: info.name.clone(),
                from: Some(left),
                to: info.version.clone(),
                how: PluginChangeHow::WentBack,
                at: self.now(),
            },
        )?;
        Ok(info)
    }
}
