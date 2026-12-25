use std::collections::BTreeSet;

use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_contract::types::PluginChannel;
use wordperch_store::rusqlite::{Connection, OptionalExtension as _, params};

use super::{Authorities, Request, listed, reject};
use crate::package;
use crate::registry::oci::{Oci, Opened};
use crate::registry::wire::{Catalog, RegistryOut};
use crate::registry::{Error, Failure, Registries, rows};
use crate::release::evidence::Trust;
use crate::release::{Platform, hex};

pub(in crate::registry) fn name(id: &str) -> String {
    format!("plugin.registry.{id}.channel")
}

fn invalid() -> Failure {
    reject("Check the channel name, plugin list, trust roles and build fingerprints.")
}

fn keys(sources: &[String]) -> Result<Keys, Failure> {
    if !(1..=5).contains(&sources.len()) {
        return Err(invalid());
    }
    sources
        .iter()
        .map(|pem| {
            let point = decode_key(pem).ok_or_else(invalid)?;
            Ok((key_id(&point), point.to_vec()))
        })
        .collect()
}

fn validate(p: &PluginChannel, publishers: &Keys) -> Result<(), Failure> {
    let mut ids = BTreeSet::new();
    let clean = |text: &str| {
        (1..=128).contains(&text.len())
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && !matches!(text, "." | "..")
    };
    if matches!(p.name.as_str(), "bundled" | "catalog")
        || !clean(&p.name)
        || !p.namespace.split('/').all(clean)
        || !(1..=32).contains(&p.plugins.len())
        || !p.plugins.iter().all(|id| clean(id) && ids.insert(id))
        || !(1..=7_776_000).contains(&p.maximum_age)
        || ![&p.host, &p.runner, &p.sdk, &p.policy].iter().all(|x| hex(x))
        || p.helpers.as_ref().is_some_and(|h| !hex(h))
    {
        return Err(invalid());
    }
    let mut roles = BTreeSet::new();
    for set in [publishers, &keys(&p.curators)?, &keys(&p.verifiers)?] {
        if !set.keys().all(|key| roles.insert(key.clone())) {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(in crate::registry) fn save(db: &Connection, id: &str, p: &PluginChannel) -> Result<(), Error> {
    validate(p, &rows::keys(db, id)?)?;
    let value = serde_json::to_string(p).map_err(|_| invalid())?;
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?)",
        params![name(id), value],
    )?;
    Ok(())
}

fn read(db: &Connection, id: &str) -> Result<Option<PluginChannel>, Error> {
    let value: Option<String> = db
        .query_row("SELECT value FROM server_setting WHERE name=?", [name(id)], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(value
        .map(|s| serde_json::from_str(&s).map_err(|_| invalid()))
        .transpose()?)
}

fn platform(policy: &PluginChannel) -> Result<Platform, Failure> {
    if policy.helpers.is_none() {
        return Ok(Platform::Wasm);
    }
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Ok(Platform::LinuxAmd64);
    }
    if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        return Ok(Platform::LinuxArm64);
    }
    Err(reject("No supported local program builder for this platform."))
}

impl Registries {
    pub(in crate::registry) async fn resolve(
        &self,
        source: &RegistryOut,
        client: &Oci,
        trusted: &Keys,
    ) -> Result<Opened, Error> {
        let id = source.id.clone();
        let policy = self.blocking(move |db| read(db, &id)).await?;
        let Some(policy) = policy else {
            return Ok(client.catalog(&source.url, trusted).await?);
        };
        let publishers = trusted
            .iter()
            .filter(|(id, _)| source.keys.iter().any(|k| &k.id == *id))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        validate(&policy, &publishers)?;
        let keys = Authorities {
            curators: &keys(&policy.curators)?,
            publishers: &publishers,
            verifiers: &keys(&policy.verifiers)?,
            evidence: Trust {
                now: (self.now)(),
                maximum_age: policy.maximum_age,
                host: &policy.host,
                runner: &policy.runner,
                policy: &policy.policy,
                sdk: &policy.sdk,
                helpers: policy.helpers.as_deref(),
                platform: platform(&policy)?,
            },
        };
        let mut plugins = Vec::new();
        let mut selection = None;
        for plugin in &policy.plugins {
            let request = Request {
                address: &source.url,
                namespace: &policy.namespace,
                channel: &policy.name,
                plugin,
                previous: None,
            };
            let checked = Box::pin(self.verify_channel(&request, &keys)).await?;
            let seal = (checked.channel_digest, checked.publisher, checked.curator);
            if selection.as_ref().is_some_and(|earlier| earlier != &seal) {
                return Err(reject("A channel needs one consistent revision, publisher and curator.").into());
            }
            selection = Some(seal);
            let mut entry = listed(&checked.descriptor, &request)?;
            let manifest = package::manifest(&checked.bytes).map_err(|_| invalid())?;
            entry.name = manifest.name;
            entry.publisher = manifest.author;
            entry.description = manifest.description;
            plugins.push(entry);
        }
        let (digest, signed_by, curator) = selection.ok_or_else(invalid)?;
        let stamp = format!("{digest}/{curator}");
        Ok(Opened {
            catalog: Catalog {
                name: Some(source.label.clone()),
                plugins,
            },
            signed_by,
            channel: policy.name,
            stamp,
        })
    }
}
