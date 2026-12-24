use std::sync::Arc;

use tokio::sync::watch;
use wordperch_harness_api::{Failure, Harness, Problem};
use wordperch_net::service::Session;
use wordperch_plugins_api::host::{Dial, Line, Payer, Plugged, VoiceFormat, VoicePending};

use super::{Entry, Host, Package, blocker, destination, lock, state, status};
use crate::harness::{Bounds, Translator};
use crate::manifest::declared::Payer as Pays;
use crate::manifest::{MODEL_SETTING, VoiceSpec};
use crate::service::{self, Access};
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
    fn approved_voice(&self, id: &str) -> Option<(Package, VoiceSpec, Record)> {
        let (_, package) = self.valid(id)?;
        let spec = package.manifest.voice.clone()?;
        let record = state::record(&self.0.services.store, id).ok()??;
        let clear = blocker(&package, Some(&record), &self.standing().ok()?).is_none();
        clear.then_some((package, spec, record))
    }

    fn approval(&self, package: &Package, record: &Record) -> Approved {
        let weak = Arc::downgrade(&self.0);
        let (digest, granted) = (package.sha256.clone(), record.clone());
        Arc::new(move || {
            weak.upgrade()
                .and_then(|inner| Self(inner).approved_voice(&granted.id))
                .is_some_and(|(package, _, record)| package.sha256 == digest && record == granted)
        })
    }

    fn offered(&self, id: &str) -> Option<Vec<Plugged>> {
        let (package, spec, record) = self.approved_voice(id)?;
        let manifest = &package.manifest;
        let access = Arc::new(Access::new(manifest.service.as_ref()?, &record).ok()?);
        let harness: Arc<dyn Harness> =
            Arc::new(Translator::of(self.0.engine.clone(), &package.component, Bounds::default()).ok()?);
        let data = status::data(manifest);
        let plugged = |id: String, name: &str, model: Option<&str>| Plugged {
            id,
            plugin: manifest.id.clone(),
            supplier: spec.provider.clone(),
            name: name.to_owned(),
            destination: destination(Some(&access), &record),
            kept: data.as_ref().map(|data| data.kept.clone()),
            payer: match manifest.data.as_ref().map(|data| data.paid_by) {
                Some(Pays::Owner) => Payer::Owner,
                Some(Pays::Reader) => Payer::Reader,
                Some(Pays::Nobody) | None => Payer::Nobody,
            },
            dial: Arc::new(Dialled {
                path: spec.asked(model),
                approved: self.approval(&package, &record),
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
