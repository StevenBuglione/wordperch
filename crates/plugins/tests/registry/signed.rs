use serde_json::{Value, json};
use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_plugins::package::{manifest, sha256, with_manifest};
use wordperch_plugins::registry::Failure;
use wordperch_plugins::registry::channel::{Authorities, Request, Verified};
use wordperch_plugins::release::evidence::Trust;
use wordperch_plugins::release::{CHANNEL_TYPE, Descriptor, Inputs, MEDIA_TYPE, Platform};
use wordperch_testkit::registry::{Artifact, Role, Serving, Signing};

use super::{NOW, World};

pub(super) const STAMP: &str = "1111111111111111111111111111111111111111111111111111111111111111";
pub(super) const GREETER: &str = "fixture.greeter";
pub(super) const CODEX: &str = "wordperch-codex";
pub(super) const RECIPE: &str = "application/vnd.wordperch.agent.recipe.v1+json";
pub(super) const SCENARIOS: &str = "application/vnd.wordperch.plugin.scenarios.v1+json";
pub(super) const STATEMENT: &str = "application/vnd.in-toto+json";
pub(super) const PUBLISHER: Signing = Signing::Registry;
pub(super) const CURATOR: Signing = Signing::By(Role::Curator);
pub(super) const VERIFIER: Signing = Signing::By(Role::Verifier);
pub(super) const RIVAL: Signing = Signing::By(Role::Rival);
pub(super) const LONGEST: i64 = 5000;
const EMPTY_COMPONENT: &[u8] = b"\0asm\x0d\0\x01\0";

#[derive(Clone)]
pub(super) struct Paper {
    pub media: &'static str,
    pub signing: Signing,
    pub edit: fn(&mut Value),
}

impl Paper {
    fn new(media: &'static str, signing: Signing) -> Self {
        Self {
            media,
            signing,
            edit: |_| {},
        }
    }

    fn written(&self, mut value: Value) -> Vec<u8> {
        (self.edit)(&mut value);
        value.to_string().into_bytes()
    }
}

#[derive(Clone)]
pub(super) struct Companion {
    pub media: &'static str,
    pub signing: Signing,
    pub body: Vec<u8>,
}

#[derive(Clone)]
pub(super) struct Offer {
    pub package: Vec<u8>,
    pub signing: Signing,
    pub platform: Platform,
    pub recipe: Option<Companion>,
    pub suite: Option<Companion>,
    pub release: Paper,
    pub statement: Paper,
}

#[derive(Clone)]
pub(super) struct Draft {
    pub offers: Vec<Offer>,
    pub channel: Paper,
}

fn put(stock: &mut Vec<Artifact>, repository: String, media: &str, signing: Signing, bytes: Vec<u8>) -> Value {
    let artifact = Artifact {
        repository,
        tag: "stable".into(),
        media: media.into(),
        bytes,
        signing,
        serving: Serving::Exact,
    };
    let pinned = json!({"repository": artifact.repository, "digest": artifact.digest()});
    stock.push(artifact);
    pinned
}

pub(super) fn greeter(id: &str) -> Vec<u8> {
    let manifest = json!({"id": id, "name": "Greeter", "version": "1.0.0", "api": 2,
        "author": "Fixture Co", "description": "Says hello.", "permissions": ["storage"]});
    with_manifest(EMPTY_COMPONENT, &manifest.to_string())
}

pub(super) fn codex() -> Vec<u8> {
    include_bytes!("../../../../plugins/shelf/wordperch-codex.wasm").to_vec()
}

fn codex_manifest_alone() -> Vec<u8> {
    let package = codex();
    let marker = b"wordperch-plugin{";
    let start = package.windows(marker.len()).rposition(|part| part == marker).unwrap() + marker.len() - 1;
    let mut read = serde_json::Deserializer::from_slice(&package[start..]).into_iter::<Value>();
    with_manifest(EMPTY_COMPONENT, &read.next().unwrap().unwrap().to_string())
}

impl Offer {
    pub(super) fn wasm(id: &str) -> Self {
        Self {
            package: greeter(id),
            signing: PUBLISHER,
            platform: Platform::Wasm,
            recipe: None,
            suite: None,
            release: Paper::new(MEDIA_TYPE, PUBLISHER),
            statement: Paper::new(STATEMENT, VERIFIER),
        }
    }

    pub(super) fn native(platform: Platform) -> Self {
        Self {
            package: codex_manifest_alone(),
            platform,
            recipe: Some(Companion {
                media: RECIPE,
                signing: PUBLISHER,
                body: b"{\"steps\":[]}".to_vec(),
            }),
            ..Self::wasm(CODEX)
        }
    }

    fn descriptor(&self, stock: &mut Vec<Artifact>, place: &str) -> Descriptor {
        let mut companion = |name: &str, one: &Option<Companion>| {
            one.as_ref().map(|one| {
                let repository = format!("{place}/{name}");
                put(stock, repository, one.media, one.signing, one.body.clone())
            })
        };
        let (recipe, suite) = (companion("recipe", &self.recipe), companion("suite", &self.suite));
        let repository = format!("{place}/package");
        let package = put(
            stock,
            repository,
            "application/wasm",
            self.signing,
            self.package.clone(),
        );
        let inputs: Inputs = serde_json::from_value(json!({
            "namespace": "plugins", "revision": 1, "minimumHost": "0.1.0", "platforms": [self.platform],
            "package": package, "recipe": recipe, "suite": suite,
        }))
        .unwrap();
        Descriptor::prepare(inputs, &manifest(&self.package).unwrap(), &self.package).unwrap()
    }

    fn publish(&self, stock: &mut Vec<Artifact>, place: &str) -> Value {
        let descriptor = self.descriptor(stock, place);
        let passed: Vec<Value> = descriptor
            .required()
            .iter()
            .map(|check| json!({"check": check, "status": "passed"}))
            .collect();
        let body = self.release.written(serde_json::to_value(&descriptor).unwrap());
        let written: Value = serde_json::from_slice(&body).unwrap();
        let statement = self.statement.written(json!({
            "_type": "https://in-toto.io/Statement/v1",
            "predicateType": "https://wordperch.org/qualification/v1",
            "subject": [{"name": written["id"], "digest": {"sha256": sha256(&body)}}],
            "predicate": {
                "platform": self.platform, "host": STAMP, "runner": STAMP, "policy": STAMP, "sdk": STAMP,
                "helpers": descriptor.program.as_ref().map(|_| STAMP),
                "issuedAt": NOW - 50, "expiresAt": NOW + 2000, "outcomes": passed,
            },
        }));
        let (release, proof) = (&self.release, &self.statement);
        json!({
            "id": descriptor.id,
            "release": put(stock, format!("{place}/release"), release.media, release.signing, body),
            "evidence": [{
                "platform": self.platform,
                "statement": put(stock, format!("{place}/proof"), proof.media, proof.signing, statement),
            }],
        })
    }
}

impl Draft {
    pub(super) fn of(offers: Vec<Offer>) -> Self {
        Self {
            offers,
            channel: Paper::new(CHANNEL_TYPE, CURATOR),
        }
    }

    pub(super) fn good() -> Self {
        Self::of(vec![Offer::wasm(GREETER)])
    }

    pub(super) fn native() -> Self {
        Self::of(vec![Offer::native(Platform::LinuxAmd64)])
    }

    pub(super) fn channel(edit: fn(&mut Value)) -> Self {
        let mut draft = Self::good();
        draft.channel.edit = edit;
        draft
    }

    pub(super) fn offering(mut self, change: impl FnOnce(&mut Offer)) -> Self {
        change(self.offers.first_mut().unwrap());
        self
    }

    pub(super) fn release(edit: fn(&mut Value)) -> Self {
        Self::good().offering(|offer| offer.release.edit = edit)
    }

    pub(super) fn statement(edit: fn(&mut Value)) -> Self {
        Self::good().offering(|offer| offer.statement.edit = edit)
    }

    pub(super) fn publish(&self, w: &World) {
        let mut stock = Vec::new();
        let plugins: Vec<Value> = self
            .offers
            .iter()
            .enumerate()
            .map(|(n, offer)| offer.publish(&mut stock, &format!("plugins/{n}")))
            .collect();
        let body = self.channel.written(json!({
            "namespace": "plugins", "channel": "stable", "serial": 3,
            "issuedAt": NOW - 100, "expiresAt": NOW + 1000, "plugins": plugins,
        }));
        let (media, signing) = (self.channel.media, self.channel.signing);
        for repository in ["plugins/channel", "plugins", "pluginsque/channel", "elsewhere/channel"] {
            put(&mut stock, repository.into(), media, signing, body.clone());
        }
        w.stand_in.set_artifacts(stock);
    }
}

pub(super) fn trusted(pems: &[String]) -> Keys {
    pems.iter()
        .map(|pem| {
            let point = decode_key(pem).unwrap();
            (key_id(&point), point.to_vec())
        })
        .collect()
}

#[derive(Clone)]
pub(super) struct Ask {
    pub address: String,
    pub namespace: &'static str,
    pub channel: &'static str,
    pub plugin: &'static str,
    pub previous: Option<(u64, String)>,
    pub curators: Keys,
    pub publishers: Keys,
    pub verifiers: Keys,
    pub platform: Platform,
    pub helpers: Option<&'static str>,
}

impl Ask {
    pub(super) fn of(w: &World) -> Self {
        let key = |role| w.stand_in.public_key_of(role);
        Self {
            address: format!("{}/plugins/channel:stable", w.stand_in.host()),
            namespace: "plugins",
            channel: "stable",
            plugin: GREETER,
            previous: None,
            curators: trusted(&[key(Role::Curator)]),
            publishers: trusted(&[w.stand_in.public_key(), key(Role::Rival)]),
            verifiers: trusted(&[key(Role::Verifier)]),
            platform: Platform::Wasm,
            helpers: None,
        }
    }

    pub(super) fn native(w: &World) -> Self {
        Self {
            plugin: CODEX,
            platform: Platform::LinuxAmd64,
            helpers: Some(STAMP),
            ..Self::of(w)
        }
    }

    pub(super) async fn verify(&self, w: &World) -> Result<Verified, Failure> {
        let request = Request {
            address: &self.address,
            namespace: self.namespace,
            channel: self.channel,
            plugin: self.plugin,
            previous: self
                .previous
                .as_ref()
                .map(|(serial, digest)| (*serial, digest.as_str())),
        };
        let authorities = Authorities {
            curators: &self.curators,
            publishers: &self.publishers,
            verifiers: &self.verifiers,
            evidence: Trust {
                now: NOW,
                maximum_age: LONGEST,
                host: STAMP,
                runner: STAMP,
                policy: STAMP,
                sdk: STAMP,
                helpers: self.helpers,
                platform: self.platform,
            },
        };
        Box::pin(w.registries.verify_channel(&request, &authorities)).await
    }
}

pub(super) fn refusal(result: Result<Verified, Failure>) -> String {
    let failure = result.expect_err("expected a refusal");
    assert_eq!((failure.code, failure.status), ("plugin_release_refused", 422));
    failure.detail
}

pub(super) fn channels_seen(w: &World) -> i64 {
    let count = "SELECT count(*) FROM server_setting WHERE name LIKE 'plugin.channel.%'";
    w.store
        .read(|db| {
            db.query_row(count, [], |row| row.get(0))
                .map_err(wordperch_store::StoreError::from)
        })
        .unwrap()
}

pub(super) async fn each_refused(w: &World, ask: &Ask, good: &Draft, cases: Vec<(&str, Draft, &str)>) {
    for (name, draft, detail) in cases {
        draft.publish(w);
        assert_eq!(refusal(ask.verify(w).await), detail, "{name}");
        assert_eq!(channels_seen(w), 0, "{name}: a refused channel is not remembered");
    }
    good.publish(w);
    assert_eq!(ask.verify(w).await.expect("the unchanged channel").serial, 3);
}
