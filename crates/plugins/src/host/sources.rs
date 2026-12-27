use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wordperch_net::outside::{Courier, Failure, Key, KeyPlace};
use wordperch_sources_api::source::{About, Introduction};
use zeroize::Zeroizing;

use super::Host;
use super::package::Approved;
use crate::bindings::WordperchPluginPre;
use crate::imports::Env;
use crate::manifest::{FactsAbout, FactsKey, Manifest, network_host};
use crate::running::{Looks, PluginSource};
use crate::state::Record;

pub(super) fn withheld(manifest: &Manifest) -> Option<String> {
    let key = manifest.facts.as_ref()?.key.as_ref()?;
    Some(key.setting.clone())
}

fn about(declared: &FactsAbout) -> About {
    About {
        reads: declared.reads.clone(),
        finds: declared.finds,
        supplies: declared.supplies.clone(),
        languages: declared.languages.clone(),
    }
}

fn key(declared: &FactsKey, record: &Record) -> Option<Key> {
    let secret = record.setting(&declared.setting)?.trim();
    if secret.is_empty() {
        return None;
    }
    let place = match (&declared.header, &declared.query) {
        (Some(name), _) => KeyPlace::Header {
            name: name.clone(),
            before: declared.before.clone(),
        },
        (None, Some(name)) => KeyPlace::Query { name: name.clone() },
        (None, None) => return None,
    };
    Some(Key {
        host: declared.host.clone(),
        place,
        secret: Zeroizing::new(secret.to_owned()),
    })
}

fn asks(manifest: &Manifest) -> Vec<String> {
    let Some(facts) = &manifest.facts else {
        return Vec::new();
    };
    let hosts = manifest
        .permissions
        .iter()
        .filter(|asked| network_host(asked).is_some());
    let fields = [("people", &facts.people), ("books", &facts.books)];
    let fields = fields
        .into_iter()
        .filter_map(|(subject, about)| Some((subject, about.as_ref()?)));
    let fields =
        fields.flat_map(|(subject, about)| about.supplies.iter().map(move |field| format!("{subject}:{field}")));
    hosts.cloned().chain(fields).collect()
}

fn unusable(failure: &Failure) -> String {
    match failure {
        Failure::Refused(reason) => reason.clone(),
        Failure::Unreachable | Failure::TooLarge | Failure::Spent => "The connection couldn't be set up.".to_owned(),
    }
}

impl Host {
    pub fn looks_up(&self, id: &str) -> Vec<String> {
        self.valid(id)
            .map_or_else(Vec::new, |(_, package)| asks(&package.manifest))
    }

    pub(super) fn source(&self, approved: &Approved) -> Result<Option<PluginSource>, String> {
        let (manifest, record) = (approved.manifest(), approved.record());
        let Some(facts) = &manifest.facts else {
            return Ok(None);
        };
        let hosts = record.granted.iter().filter_map(|granted| network_host(granted));
        let courier = Courier::new(
            &manifest.id,
            hosts.map(str::to_owned).collect(),
            facts.key.as_ref().and_then(|declared| key(declared, record)),
            Duration::from_secs(60) / facts.per_minute.max(1),
            self.0.options.loopback_http,
        )
        .map_err(|failure| unusable(&failure))?;
        let pre = self
            .0
            .linker
            .instantiate_pre(approved.component())
            .and_then(WordperchPluginPre::new)
            .map_err(|error| error.to_string())?;
        Ok(Some(PluginSource::new(Looks {
            env: Arc::new(Env {
                id: manifest.id.clone(),
                granted: BTreeSet::new(),
                services: self.0.services.clone(),
                loopback_http: self.0.options.loopback_http,
                service: None,
                room: crate::records::Room::default(),
                unfinished: AtomicBool::new(false),
                films: None,
                withheld: withheld(manifest),
            }),
            engine: self.0.engine.clone(),
            pre,
            limits: self.0.options.limits,
            courier,
            introduction: Introduction {
                id: manifest.id.clone(),
                name: self.name_of(manifest),
                version: manifest.version.clone(),
                people: facts.people.as_ref().map(about),
                books: facts.books.as_ref().map(about),
                per_day: facts.per_day,
                asks: asks(manifest),
            },
        })))
    }
}
