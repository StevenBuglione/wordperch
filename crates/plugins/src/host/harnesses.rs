use std::sync::Arc;

use wordperch_contract::types::PluginProgram;
use wordperch_harness_api::{Fault, HarnessSpec, Loaded, Supplied, Supply, Voiced};

use super::package::{Approved, Package};
use super::{Host, lock};
use crate::harness::loaded;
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
        tool_result_bytes: spec.and_then(|spec| spec.tool_result_bytes),
        voice: talks.map(|spec| Voiced {
            voices: spec.voices.clone(),
            terminal: spec.terminal.clone(),
            owner_only: spec.owner_only.clone(),
            opens: spec.opens,
            thinking: spec
                .conversation
                .as_ref()
                .and_then(|talk| talk.thinking)
                .unwrap_or_default(),
        }),
        supply: supply.clone(),
    })
}

struct Connected {
    program: String,
    supplied: Option<Supplied>,
    approved: Arc<Approved>,
}

impl Host {
    fn approved_harnesses(&self) -> Vec<Connected> {
        let known: Vec<String> = lock(&self.0.shared)
            .known
            .iter()
            .filter_map(super::Entry::package)
            .filter(|package| package.manifest.harness.is_some())
            .map(|package| package.manifest.id.clone())
            .collect();
        known
            .iter()
            .filter_map(|id| {
                let approved = self.approved(id).ok()?;
                let package = approved.package();
                let reviewed = super::status::reviewed(package, Some(approved.record()));
                let supplied = supplied(package, reviewed);
                let program = match &supplied {
                    Some(supplied) => supplied.id.clone(),
                    None if reviewed && describes_no_program(package) => {
                        package.manifest.harness.as_ref()?.program.clone()
                    }
                    None => return None,
                };
                Some(Connected {
                    program,
                    supplied,
                    approved,
                })
            })
            .collect()
    }

    pub fn supplied_programs(&self) -> Vec<Arc<Supplied>> {
        self.approved_harnesses()
            .into_iter()
            .filter_map(|connected| connected.supplied.map(Arc::new))
            .collect()
    }

    pub fn connected_programs(&self) -> Vec<String> {
        self.approved_harnesses()
            .into_iter()
            .filter(|connected| connected.supplied.is_none())
            .map(|connected| connected.program)
            .collect()
    }

    pub fn connected(&self) -> Vec<(String, String, String)> {
        self.approved_harnesses()
            .into_iter()
            .map(|connected| {
                let manifest = connected.approved.manifest();
                (manifest.id.clone(), manifest.name.clone(), connected.program)
            })
            .collect()
    }

    pub(crate) fn program_of(&self, plugin: &str) -> Option<String> {
        self.connected()
            .into_iter()
            .find_map(|(id, _, program)| (id == plugin).then_some(program))
    }

    pub async fn harness(&self, program: &str) -> Result<Arc<Loaded>, Fault> {
        let connected = self.approved_harnesses();
        let digest = |one: &Connected| one.approved.package().sha256.clone();
        let digests: Vec<String> = connected.iter().map(digest).collect();
        let wanted = connected.into_iter().find(|one| one.program == program);
        let approved = wanted.ok_or(Fault::Unloaded)?.approved;
        let sha256 = &approved.package().sha256;
        let mut held = self.0.harnesses.lock().await;
        held.retain(|digest, _| digests.contains(digest));
        if let Some(kept) = held.get(sha256) {
            return Ok(Arc::clone(kept));
        }
        let mut manifest = approved.manifest().clone();
        let spec = manifest.harness.take().ok_or(Fault::Unloaded)?;
        let translator = approved.translator(&self.0.engine).map_err(|_| Fault::Unloaded)?;
        let ready = loaded(manifest, spec, translator).await?;
        held.insert(sha256.clone(), Arc::clone(&ready));
        Ok(ready)
    }
}
