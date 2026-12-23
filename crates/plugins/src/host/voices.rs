use std::sync::Arc;

use tokio::sync::watch;
use wordperch_harness_api::{Failure, Harness, Problem};
use wordperch_net::service::Session;
use wordperch_plugins_api::host::{Dial, Line, Payer, Plugged, VOICE_SERVICE, VoiceFormat, VoicePending};

use super::package::Approved as Ready;
use super::{Entry, Host, destination, lock, status};
use crate::manifest::declared::Payer as Pays;
use crate::manifest::{MODEL_SETTING, Manifest};
use crate::service::{self, ADDRESS, Access};
use crate::state::Record;

type Approved = Arc<dyn Fn() -> bool + Send + Sync>;

struct Dialled {
    access: Arc<Access>,
    path: String,
    approved: Approved,
    changes: watch::Receiver<u64>,
}

impl std::fmt::Debug for Dialled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dialled")
            .field("access", &self.access)
            .finish_non_exhaustive()
    }
}

struct Lent {
    session: Session,
    approved: Approved,
    changes: watch::Receiver<u64>,
}

impl std::fmt::Debug for Lent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lent").finish_non_exhaustive()
    }
}

pub(super) fn set_elsewhere(manifest: &Manifest, record: Option<&Record>) -> bool {
    let own = |record: &Record| record.setting(ADDRESS).is_some_and(|address| !address.is_empty());
    manifest.id == VOICE_SERVICE && !record.is_some_and(own)
}

fn withdrawn() -> Failure {
    Failure::new(Problem::Unavailable, "is no longer approved")
}

impl Dial for Dialled {
    fn dial(&self) -> VoicePending<'_, Result<Box<dyn Line>, Failure>> {
        Box::pin(async move {
            if !(self.approved)() {
                return Err(withdrawn());
            }
            let line: Box<dyn Line> = Box::new(Lent {
                session: self.access.connect(&self.path).await?,
                approved: Arc::clone(&self.approved),
                changes: self.changes.clone(),
            });
            Ok(line)
        })
    }
}

impl Line for Lent {
    fn send(&mut self, message: String) -> VoicePending<'_, Result<(), Failure>> {
        Box::pin(service::say(&mut self.session, message))
    }

    fn receive(&mut self) -> VoicePending<'_, Result<Option<String>, Failure>> {
        Box::pin(async move {
            loop {
                tokio::select! {
                    biased;
                    changed = self.changes.changed() => {
                        if changed.is_err() || !(self.approved)() {
                            return Err(withdrawn());
                        }
                    }
                    heard = service::hear(&mut self.session) => return heard,
                }
            }
        })
    }
}

impl Host {
    fn approval(&self, ready: &Ready) -> Approved {
        let weak = Arc::downgrade(&self.0);
        let (digest, granted) = (ready.package().sha256.clone(), ready.record().clone());
        Arc::new(move || {
            weak.upgrade()
                .and_then(|inner| Self(inner).approved(&granted.id).ok())
                .is_some_and(|now| now.package().sha256 == digest && *now.record() == granted)
        })
    }

    pub fn voice_format(&self, id: &str) -> Option<VoiceFormat> {
        let ready = self.approved(id).ok()?;
        let manifest = ready.manifest();
        Some(VoiceFormat {
            plugin: manifest.id.clone(),
            version: manifest.version.clone(),
            spec: manifest.voice.clone()?,
            harness: Arc::new(ready.translator(&self.0.engine).ok()?),
        })
    }

    fn offered(&self, id: &str) -> Option<Vec<Plugged>> {
        let ready = self.approved(id).ok()?;
        let (manifest, record) = (ready.manifest(), ready.record());
        if set_elsewhere(manifest, Some(record)) {
            return None;
        }
        let spec = manifest.voice.clone()?;
        let access = Arc::new(Access::new(manifest.service.as_ref()?, record).ok()?);
        let harness: Arc<dyn Harness> = Arc::new(ready.translator(&self.0.engine).ok()?);
        let data = status::data(manifest);
        let plugged = |id: String, name: &str, model: Option<&str>| Plugged {
            id,
            plugin: manifest.id.clone(),
            supplier: spec.provider.clone(),
            name: name.to_owned(),
            destination: destination(Some(&access), record),
            kept: data.as_ref().map(|data| data.kept.clone()),
            payer: match manifest.data.as_ref().map(|data| data.paid_by) {
                Some(Pays::Owner) => Payer::Owner,
                Some(Pays::Reader) => Payer::Reader,
                Some(Pays::Nobody) | None => Payer::Nobody,
            },
            dial: Arc::new(Dialled {
                path: spec.asked(model),
                approved: self.approval(&ready),
                changes: self.changes(),
                access: Arc::clone(&access),
            }),
            format: VoiceFormat {
                plugin: manifest.id.clone(),
                version: manifest.version.clone(),
                harness: Arc::clone(&harness),
                spec: spec.clone(),
            },
        };
        if spec.agents.is_empty() {
            let model = record.setting(MODEL_SETTING);
            return Some(vec![plugged(manifest.id.clone(), &self.name_of(manifest), model)]);
        }
        let several = spec.agents.iter().map(|agent| {
            let id = format!("{}:{}", manifest.id, agent.id);
            plugged(id, &agent.name, Some(&agent.id))
        });
        Some(several.collect())
    }

    pub fn voices(&self) -> Vec<Plugged> {
        let ids: Vec<String> = lock(&self.0.shared)
            .known
            .iter()
            .filter_map(|entry| match entry {
                Entry::Valid { package, .. } if package.manifest.voice.is_some() => Some(package.manifest.id.clone()),
                Entry::Valid { .. } | Entry::Invalid { .. } | Entry::Java { .. } => None,
            })
            .collect();
        ids.iter().filter_map(|id| self.offered(id)).flatten().collect()
    }
}
