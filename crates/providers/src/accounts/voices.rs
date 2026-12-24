use std::sync::{Arc, PoisonError};

use rusqlite::Connection;
use wordperch_harness_api::Supplied;
use wordperch_providers_api::AccountStatus;
use wordperch_providers_api::accounts::OwnerVoice;
use wordperch_providers_api::readers::Agreement;
use wordperch_store::{Error, Result, now};
use wordperch_voice_api::VoiceAgent;

use super::Accounts;
use crate::agreements;
use crate::plugged::voice::{OWNER_ONLY, disclosure, holder, kept_as};
use crate::settings::{self, Settings};

pub(super) fn owner(kept: Settings, db: &Connection, id: &str) -> Result<Option<String>> {
    match settings::program_voice(db, id)? {
        Some(owner) => Ok(Some(owner)),
        None => (kept.codex_operator)(db),
    }
}

impl Accounts {
    pub async fn voices(&self) -> Vec<Arc<dyn VoiceAgent>> {
        let mut voices: Vec<Arc<dyn VoiceAgent>> = Vec::new();
        if let Some(provider) = self.voice() {
            voices.push(Arc::new(provider.voice().await));
        }
        drop(self.plugged());
        let held = self.plugged.lock().unwrap_or_else(PoisonError::into_inner);
        let store = &self.wiring.store;
        let talking = held.iter().filter_map(|(_, (_, provider))| provider.voice(store));
        voices.extend(talking.map(|voice| -> Arc<dyn VoiceAgent> { Arc::new(voice) }));
        voices
    }

    fn owner_only(&self) -> Vec<Arc<Supplied>> {
        let supplied = self.wiring.hosting.harnesses.supplied().into_iter();
        supplied.filter(|one| disclosure(one).is_some()).collect()
    }

    pub fn owner_voices(&self) -> Result<Vec<OwnerVoice>> {
        self.wiring.store.read(|db| {
            let listed = self.owner_only().into_iter().filter_map(|supplied| {
                let shown = disclosure(&supplied)?;
                let reason = supplied.voice.as_ref()?.owner_only.as_ref()?.reason.clone();
                let reader = holder(db, &supplied);
                Some(reader.map(|reader| OwnerVoice {
                    id: supplied.id.clone(),
                    name: supplied.supply.name.clone(),
                    vendor: supplied.supply.vendor.clone(),
                    reason,
                    points: shown.points,
                    version: shown.version,
                    reader,
                }))
            });
            listed.collect()
        })
    }

    pub async fn waiting_owner_voices(&self, reader: &str, owns: bool) -> Result<Vec<OwnerVoice>> {
        let mut waiting = Vec::new();
        if !owns {
            return Ok(waiting);
        }
        for voice in self.owner_voices()? {
            let owner = self
                .wiring
                .store
                .read(|db| owner(self.wiring.settings, db, &voice.id))?;
            if voice.reader.is_some() || owner.is_some_and(|owner| owner != reader) {
                continue;
            }
            let connections = self.get(&voice.id)?.connections;
            let current = connections.agreement(reader)? != Agreement::Outdated;
            if current && matches!(connections.status(reader).await, Ok(AccountStatus::Connected)) {
                waiting.push(voice);
            }
        }
        Ok(waiting)
    }

    pub fn allow_owner_voice(&self, id: &str, reader: &str, agreed: &str) -> Result<()> {
        let supplied = self.owner_only().into_iter().find(|one| one.id == id);
        let supplied = supplied.ok_or(Error::Failure("voice_agent_not_found"))?;
        let shown = disclosure(&supplied).ok_or(Error::Failure("voice_agent_not_found"))?;
        if shown.version != agreed {
            return Err(Error::Failure("voice_agreement_changed"));
        }
        self.wiring.store.write(|tx| {
            if owner(self.wiring.settings, tx, id)?.is_some_and(|owner| owner != reader) {
                return Err(Error::Failure(OWNER_ONLY));
            }
            agreements::agree(tx, reader, &kept_as(id), &shown, false, now())?;
            settings::set_program_voice(tx, id, Some(reader))
        })
    }

    pub fn end_owner_voice(&self, id: &str) -> Result<()> {
        self.wiring.store.write(|tx| {
            if let Some(reader) = settings::program_voice(tx, id)? {
                agreements::forget(tx, &reader, &kept_as(id))?;
            }
            settings::set_program_voice(tx, id, None)
        })
    }
}
