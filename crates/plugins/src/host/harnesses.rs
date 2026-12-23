use std::sync::Arc;

use wordperch_contract::types::PluginProgram;
use wordperch_harness_api::{Fault, HarnessSpec, Loaded, Supplied, Supply, Voiced};

use super::providers::PIN;
use super::{Host, Package, blocker, lock, state};
use crate::harness::{Bounds, Translator, loaded};
use crate::manifest::Payer;

pub(super) const NO_PROGRAM: &str =
    "This plugin doesn't say which program to run. Its manifest needs a harness.supply section.";

fn supply(package: &Package) -> Option<&Supply> {
    package.manifest.harness.as_ref()?.supply.as_ref()
}

pub(super) fn describes_no_program(package: &Package) -> bool {
    let spec: Option<&HarnessSpec> = package.manifest.harness.as_ref();
    spec.is_some_and(|spec| spec.supply.is_none())
}

pub(super) fn notice(vendor: &str) -> String {
    format!("WordPerch hasn't reviewed this program. You're responsible for following {vendor}'s terms.")
}

pub(super) fn program(package: &Package, reviewed: bool) -> Option<PluginProgram> {
    let supply = supply(package)?;
    Some(PluginProgram {
        name: supply.name.clone(),
        version: supply.version.clone(),
        vendor: supply.vendor.clone(),
        terms: supply.terms.clone(),
        sources: supply.downloads.values().map(|one| one.source.clone()).collect(),
        hosts: supply.hosts.clone(),
        sign_in: supply.sign_in.host().map(str::to_owned),
        notice: (!reviewed).then(|| notice(&supply.vendor)),
    })
}

fn account_id(plugin: &str, supply: &Supply) -> String {
    let signs_in_at = supply.sign_in.host().unwrap_or_default();
    let digest = crate::package::sha256(format!("{plugin}\n{signs_in_at}").as_bytes());
    format!("p{}", &digest[..20])
}

fn supplied(package: &Package, reviewed: bool) -> Option<Supplied> {
    let supply = supply(package)?;
    let data = package.manifest.data.as_ref()?;
    let spec = package.manifest.harness.as_ref();
    let talks = spec.filter(|spec| spec.conversation.is_some());
    Some(Supplied {
        id: account_id(&package.manifest.id, supply),
        plugin: package.manifest.id.clone(),
        sha256: package.sha256.clone(),
        reviewed,
        sends: data.sends.clone(),
        recipient: data.to.clone(),
        kept: data.kept.clone(),
        reader_pays: data.paid_by == Payer::Reader,
        lists_models: spec.is_some_and(|spec| spec.models.is_some()),
        voice: talks.map(|spec| Voiced {
            voices: spec.voices.clone(),
            terminal: spec.terminal.clone(),
            owner_only: spec.owner_only.clone(),
        }),
        supply: supply.clone(),
    })
}

impl Host {
    fn approved_harnesses(&self) -> Vec<(Supplied, Package)> {
        let developer = self.developer().is_ok_and(|setting| setting.on);
        let known: Vec<Package> = lock(&self.0.shared)
            .known
            .iter()
            .filter_map(super::Entry::package)
            .filter(|package| supply(package).is_some())
            .cloned()
            .collect();
        known
            .into_iter()
            .filter_map(|package| {
                let record = state::record(&self.0.services.store, &package.manifest.id).ok()??;
                let current = record.setting(PIN) == Some(package.sha256.as_str());
                if !current || blocker(&package, Some(&record), developer).is_some() {
                    return None;
                }
                let reviewed = super::status::reviewed(&package, Some(&record));
                Some((supplied(&package, reviewed)?, package))
            })
            .collect()
    }

    pub fn supplied_programs(&self) -> Vec<Arc<Supplied>> {
        self.approved_harnesses()
            .into_iter()
            .map(|(supplied, _)| Arc::new(supplied))
            .collect()
    }

    pub async fn harness(&self, program: &str) -> Result<Arc<Loaded>, Fault> {
        let approved = self.approved_harnesses();
        let digests: Vec<String> = approved.iter().map(|(supplied, _)| supplied.sha256.clone()).collect();
        let (supplied, package) = approved
            .into_iter()
            .find(|(supplied, _)| supplied.id == program)
            .ok_or(Fault::Unloaded)?;
        let mut held = self.0.harnesses.lock().await;
        held.retain(|digest, _| digests.contains(digest));
        if let Some(kept) = held.get(&supplied.sha256) {
            return Ok(Arc::clone(kept));
        }
        let mut manifest = package.manifest;
        let spec = manifest.harness.take().ok_or(Fault::Unloaded)?;
        let translator = Translator::of(self.0.engine.clone(), &package.component, Bounds::default())
            .map_err(|_| Fault::Unloaded)?;
        let ready = loaded(manifest, spec, translator).await?;
        held.insert(supplied.sha256, Arc::clone(&ready));
        Ok(ready)
    }
}
