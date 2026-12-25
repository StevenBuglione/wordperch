#![expect(
    clippy::expect_used,
    reason = "invalid promotion inputs must abort the isolated runner"
)]

mod common;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_plugins::registry::Registries;
use wordperch_plugins::registry::channel::{Authorities, Request};
use wordperch_plugins::release::Platform;
use wordperch_plugins::release::evidence::Trust;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Promotion {
    namespace: String,
    channel: String,
    curators: Vec<String>,
    publishers: Vec<String>,
    verifiers: Vec<String>,
    minimum_serial: u64,
    maximum_age: i64,
    host: String,
    runner: String,
    policy: String,
    sdk: String,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    plugin: String,
    platform: Platform,
    helpers: Option<String>,
}

fn keys(pems: &[String]) -> Keys {
    assert!((1..=5).contains(&pems.len()));
    pems.iter()
        .map(|pem| {
            let point = decode_key(pem).expect("invalid public key");
            (key_id(&point), point.to_vec())
        })
        .collect()
}

fn variable(name: &str) -> String {
    std::env::var(name).expect("run this through the local promotion tool")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "used by the local plugin promotion tool"]
async fn verify_promotion() {
    let lab = common::Lab::new(|_| {});
    let registry = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let policy: Promotion = serde_json::from_slice(&std::fs::read(variable("WP_PROMOTION_TRUST")).unwrap()).unwrap();
    assert!((1..=64).contains(&policy.targets.len()));
    assert!((1..=7_776_000).contains(&policy.maximum_age));
    let address = variable("WP_PROMOTION_SOURCE");
    assert!(address.starts_with("127.0.0.1:"));
    let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()).unwrap();
    let mut closure = BTreeSet::new();
    let mut releases = BTreeSet::new();
    let mut expected = BTreeSet::new();
    let mut head = BTreeSet::new();
    for target in &policy.targets {
        let authorities = Authorities {
            curators: &keys(&policy.curators),
            publishers: &keys(&policy.publishers),
            verifiers: &keys(&policy.verifiers),
            evidence: Trust {
                now,
                maximum_age: policy.maximum_age,
                host: &policy.host,
                runner: &policy.runner,
                policy: &policy.policy,
                sdk: &policy.sdk,
                helpers: target.helpers.as_deref(),
                platform: target.platform,
            },
        };
        let request = Request {
            address: &address,
            namespace: &policy.namespace,
            channel: &policy.channel,
            plugin: &target.plugin,
            previous: None,
        };
        let checked = registry.verify_channel(&request, &authorities).await.unwrap();
        assert!(checked.serial >= policy.minimum_serial);
        head.insert((checked.serial, checked.channel_digest));
        assert_eq!(head.len(), 1);
        assert_eq!(checked.targets.len(), policy.targets.len());
        for (id, platform) in checked.targets {
            expected.insert((id, platform));
        }
        let inputs = checked.descriptor.inputs;
        assert!(releases.insert((target.plugin.clone(), target.platform)));
        for asset in [
            Some(inputs.package),
            inputs.recipe,
            inputs.suite,
            Some(checked.release_ref),
            Some(checked.evidence_ref),
        ]
        .into_iter()
        .flatten()
        {
            assert!(asset.permitted(&policy.namespace));
            closure.insert(format!("{}@{}", asset.repository, asset.digest));
        }
    }
    assert_eq!(expected, releases);
    let (serial, digest) = head.pop_first().unwrap();
    let result = serde_json::json!({"serial":serial,"channel":policy.channel,"digest":digest,"objects":closure});
    std::fs::write(variable("WP_PROMOTION_RESULT"), serde_json::to_vec(&result).unwrap()).unwrap();
}
