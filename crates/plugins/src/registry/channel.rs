mod history;
pub(super) mod policy;

use std::collections::BTreeSet;

use serde::Deserialize;
use wordperch_artifacts::registry::{Reference, Registry, pin};
use wordperch_artifacts::signing::Keys;

use super::oci::{Oci, failure};
use super::wire::{ApiRange, CatalogEntry, CatalogPackage};
use super::{Failure, MAX_PACKAGE, compare_versions};
use crate::package;
use crate::release::evidence::{Statement, Trust};
use crate::release::{Artifact, CHANNEL_TYPE, Descriptor, MEDIA_TYPE, Platform};

const STATEMENT_TYPE: &str = "application/vnd.in-toto+json";
const LIMIT: u64 = 1024 * 1024;
const HOST: &str = include_str!("../../../../VERSION");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Channel {
    namespace: String,
    #[serde(rename = "channel")]
    name: String,
    serial: u64,
    issued_at: i64,
    expires_at: i64,
    plugins: Vec<Selection>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    id: String,
    release: Artifact,
    evidence: Vec<Proof>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    platform: Platform,
    statement: Artifact,
}

#[derive(Debug)]
pub struct Authorities<'a> {
    pub curators: &'a Keys,
    pub publishers: &'a Keys,
    pub verifiers: &'a Keys,
    pub evidence: Trust<'a>,
}

#[derive(Debug)]
pub struct Request<'a> {
    pub address: &'a str,
    pub namespace: &'a str,
    pub channel: &'a str,
    pub plugin: &'a str,
    pub previous: Option<(u64, &'a str)>,
}

#[derive(Debug)]
pub struct Verified {
    pub targets: Vec<(String, Platform)>,
    pub release_ref: Artifact,
    pub evidence_ref: Artifact,
    pub serial: u64,
    pub channel_digest: String,
    pub descriptor_digest: String,
    pub evidence_digest: String,
    pub descriptor: Descriptor,
    pub publisher: String,
    pub verifier: String,
    pub curator: String,
    pub bytes: Vec<u8>,
    pub recipe: Option<Vec<u8>>,
}

fn reject(detail: &'static str) -> Failure {
    Failure::new("plugin_release_refused", 422, detail)
}

impl Authorities<'_> {
    fn distinct(&self) -> bool {
        let sets = [self.curators, self.publishers, self.verifiers];
        let mut identities = BTreeSet::new();
        sets.iter()
            .all(|keys| !keys.is_empty() && keys.values().all(|key| identities.insert(key)))
    }
}

impl Channel {
    fn selected(&self, request: &Request<'_>, trust: &Trust<'_>, digest: &str) -> Result<&Selection, Failure> {
        if self.namespace != request.namespace
            || self.name != request.channel
            || self.serial == 0
            || self.issued_at < 0
            || self.issued_at > trust.now
            || self.expires_at <= trust.now
            || self.expires_at.saturating_sub(self.issued_at) > trust.maximum_age
        {
            return Err(reject("The channel is stale or does not match this source."));
        }
        if request
            .previous
            .is_some_and(|(serial, previous)| self.serial < serial || (self.serial == serial && previous != digest))
        {
            return Err(reject("The channel moved backwards or replaced an existing revision."));
        }
        let mut ids = BTreeSet::new();
        if self.plugins.len() > 500 || !self.plugins.iter().all(|plugin| ids.insert(&plugin.id)) {
            return Err(reject("The channel has duplicate plugins or too many entries."));
        }
        self.plugins
            .iter()
            .find(|plugin| plugin.id == request.plugin)
            .ok_or_else(|| reject("The channel does not include this plugin."))
    }
}

struct Document {
    body: Vec<u8>,
    signer: String,
    digest: String,
}

async fn document(registry: &Registry, at: &Reference, keys: &Keys, kind: &str) -> Result<Document, Failure> {
    let artifact = registry.open(at).await.map_err(failure)?;
    let layer = artifact
        .only_layer()
        .filter(|layer| layer.media_type == kind)
        .ok_or_else(|| reject("A release document has the wrong format."))?;
    let signer = artifact
        .signer(keys)
        .await
        .map_err(failure)?
        .ok_or_else(|| reject("A release document lacks its required signature."))?;
    let body = artifact.blob(layer, LIMIT).await.map_err(failure)?;
    Ok(Document {
        body,
        signer,
        digest: artifact.digest().to_owned(),
    })
}

fn reference(at: &Reference, scope: &str, asset: &Artifact) -> Result<Reference, Failure> {
    if !asset.permitted(scope) {
        return Err(reject("The release references an artifact outside this repository."));
    }
    pin(at, &asset.repository, &asset.digest).ok_or_else(|| reject("An artifact reference is not a pinned digest."))
}

impl Selection {
    fn proof(&self, platform: Platform) -> Result<&Artifact, Failure> {
        let mut seen = BTreeSet::new();
        if !self.evidence.iter().all(|item| seen.insert(item.platform)) {
            return Err(reject("The channel repeats a platform."));
        }
        self.evidence
            .iter()
            .find(|item| item.platform == platform)
            .map(|item| &item.statement)
            .ok_or_else(|| reject("No qualification is available for this platform."))
    }
}

fn listed(release: &Descriptor, request: &Request<'_>) -> Result<CatalogEntry, Failure> {
    let asset = &release.inputs.package;
    let size = release.size;
    if release.id != request.plugin
        || release.inputs.namespace != request.namespace
        || !asset.permitted(request.namespace)
        || !(1..=MAX_PACKAGE).contains(&size)
        || compare_versions(&release.inputs.minimum_host, HOST.trim()).is_gt()
    {
        return Err(reject(
            "This release does not match the requested plugin, repository or server.",
        ));
    }
    Ok(CatalogEntry {
        id: release.id.clone(),
        version: release.version.clone(),
        name: release.id.clone(),
        description: String::new(),
        publisher: String::new(),
        permissions: release.permissions.clone(),
        plugin_api: ApiRange {
            min: release.api.clone(),
            max: None,
        },
        package: CatalogPackage {
            repository: asset.repository.clone(),
            digest: asset.digest.clone(),
            size: i64::try_from(size).map_err(|_| reject("The component is too large."))?,
        },
    })
}

struct Companion<'a> {
    registry: &'a Registry,
    source: &'a Reference,
    namespace: &'a str,
    publishers: &'a Keys,
    publisher: &'a str,
}

impl Companion<'_> {
    async fn fetch(&self, asset: &Artifact, media: &str) -> Result<Vec<u8>, Failure> {
        let address = reference(self.source, self.namespace, asset)?;
        let file = document(self.registry, &address, self.publishers, media).await?;
        if file.signer != self.publisher {
            return Err(reject("The program inputs have a different publisher."));
        }
        Ok(file.body)
    }

    async fn check(&self, release: &Descriptor, bytes: &[u8]) -> Result<Option<Vec<u8>>, Failure> {
        if let Some(suite) = &release.inputs.suite {
            if release.program.is_none() {
                return Err(reject("Only harnesses can declare program transcripts."));
            }
            let scenarios = self.fetch(suite, crate::qualification::MEDIA_TYPE).await?;
            crate::qualification::replay(bytes.to_vec(), &scenarios)
                .await
                .map_err(reject)?;
        }
        let Some(recipe) = &release.inputs.recipe else {
            return Ok(None);
        };
        let body = self
            .fetch(recipe, "application/vnd.wordperch.agent.recipe.v1+json")
            .await?;
        if body.len() > 64 * 1024 {
            return Err(reject("The program recipe is too large."));
        }
        Ok(Some(body))
    }
}

impl super::Registries {
    pub async fn verify_channel(&self, request: &Request<'_>, keys: &Authorities<'_>) -> Result<Verified, Failure> {
        if !keys.distinct() {
            return Err(reject("Channel, publisher and qualification keys must be independent."));
        }
        let at = Oci::address(request.address).ok_or_else(|| reject("Invalid channel address."))?;
        if !at
            .repository()
            .strip_prefix(request.namespace)
            .is_some_and(|tail| tail.starts_with('/'))
        {
            return Err(reject("This channel is outside the selected repository."));
        }
        let source = self.channel_source(request.address).await?;
        let registry = source.transport();
        let current = document(registry, &at, keys.curators, CHANNEL_TYPE).await?;
        let channel: Channel = serde_json::from_slice(&current.body).map_err(|_| reject("Unreadable channel."))?;
        let selected = channel.selected(request, &keys.evidence, &current.digest)?;
        let release_at = reference(&at, request.namespace, &selected.release)?;
        let proof_at = reference(&at, request.namespace, selected.proof(keys.evidence.platform)?)?;
        let release = document(registry, &release_at, keys.publishers, MEDIA_TYPE).await?;
        let proof = document(registry, &proof_at, keys.verifiers, STATEMENT_TYPE).await?;
        let evidence: Statement =
            serde_json::from_slice(&proof.body).map_err(|_| reject("Unreadable qualification evidence."))?;
        let descriptor = evidence.verify(&release.body, &keys.evidence).map_err(reject)?;
        if !descriptor
            .inputs
            .platforms
            .iter()
            .eq(selected.evidence.iter().map(|item| &item.platform))
        {
            return Err(reject("Each declared platform needs its own proof in order."));
        }
        let entry = listed(&descriptor, request)?;
        let downloaded = source.package(request.address, &entry, keys.publishers).await?;
        if downloaded.signed_by != release.signer {
            return Err(reject("The package and release publishers disagree."));
        }
        let manifest =
            package::manifest(&downloaded.package).map_err(|_| reject("The package has no usable manifest."))?;
        descriptor.check(&manifest, &downloaded.package).map_err(reject)?;
        let recipe = Companion {
            registry,
            source: &at,
            namespace: request.namespace,
            publishers: keys.publishers,
            publisher: &release.signer,
        }
        .check(&descriptor, &downloaded.package)
        .await?;
        self.observe(request, channel.serial, current.digest.clone()).await?;
        Ok(Verified {
            targets: channel
                .plugins
                .iter()
                .flat_map(|plugin| plugin.evidence.iter().map(|proof| (plugin.id.clone(), proof.platform)))
                .collect(),
            release_ref: selected.release.clone(),
            evidence_ref: selected.proof(keys.evidence.platform)?.clone(),
            serial: channel.serial,
            channel_digest: current.digest,
            descriptor_digest: release.digest,
            evidence_digest: proof.digest,
            descriptor,
            publisher: release.signer,
            verifier: proof.signer,
            curator: current.signer,
            bytes: downloaded.package,
            recipe,
        })
    }
}
