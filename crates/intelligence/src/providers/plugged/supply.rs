use std::sync::Arc;

use wordperch_agents::Refused;
use wordperch_agents::recipes::SignInMethod;
use wordperch_agents::recipes::document::{Addresses, Download, Library, Limits};
use wordperch_agents::recipes::supplied::{Described, Supplied as Recipe, SuppliedFn};
use wordperch_harness_api::{Harnesses, ProgramSignIn, Source, Supplied};

fn download(source: &Source) -> Download {
    let library = |one: &wordperch_harness_api::LibrarySource| Library {
        source: one.source.clone(),
        sha256: one.sha256.clone(),
        files: one.files.clone(),
    };
    Download {
        source: source.source.clone(),
        sha256: source.checksum().to_owned(),
        libraries: source.libraries.iter().map(library).collect(),
        companions: Vec::new(),
    }
}

pub fn recipe(supplied: &Supplied, addresses: Addresses) -> Result<Recipe, Refused> {
    let supply = &supplied.supply;
    let downloads = supply.downloads.iter();
    let described = Described {
        id: supplied.id.clone(),
        name: supply.name.clone(),
        vendor: supply.vendor.clone(),
        terms: supply.terms.clone(),
        version: supply.version.clone(),
        downloads: downloads
            .map(|(platform, one)| (platform.clone(), download(one)))
            .collect(),
        hosts: supply.hosts.clone(),
        limits: Limits {
            memory_mib: supply.limits.memory_mib,
            processes: supply.limits.processes,
        },
        sign_in: match supply.sign_in {
            ProgramSignIn::PasteCode { .. } => SignInMethod::PasteCode,
            ProgramSignIn::None | ProgramSignIn::DeviceCode { .. } => SignInMethod::DeviceCode,
        },
        plugin_sha256: supplied.sha256.clone(),
        reviewed: supplied.reviewed,
    };
    Recipe::of(described, addresses)
}

pub fn supplied(harnesses: Arc<dyn Harnesses>) -> SuppliedFn {
    Arc::new(move || {
        let listed = harnesses.supplied().into_iter();
        let usable = listed.filter_map(|supplied| match recipe(&supplied, Addresses::Official) {
            Ok(recipe) => Some(Arc::new(recipe)),
            Err(why) => {
                tracing::warn!(plugin = supplied.plugin, %why, "a plugin's program can't be used");
                None
            }
        });
        usable.collect()
    })
}
