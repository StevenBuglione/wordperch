use serde_json::{Value, json};
use wordperch_plugins::package::sha256;
use wordperch_plugins::release::Platform;
use wordperch_testkit::registry::{Role, Signing};

use super::signed::{
    Ask, CURATOR, Draft, GREETER, Offer, PUBLISHER, RIVAL, VERIFIER, channels_seen, each_refused, greeter, refusal,
    trusted,
};
use super::{World, world};

const STALE: &str = "The channel is stale or does not match this source.";
pub(super) const UNSIGNED: &str = "A release document lacks its required signature.";
pub(super) const FORMAT: &str = "A release document has the wrong format.";
const OUTSIDE: &str = "The release references an artifact outside this repository.";
const MISMATCH: &str = "This release does not match the requested plugin, repository or server.";
const DIFFERENT: &str = "Release metadata does not match the verified component.";

pub(super) async fn wasm_refused(cases: Vec<(&str, Draft, &str)>) {
    let w = world(Vec::new());
    each_refused(&w, &Ask::of(&w), &Draft::good(), cases).await;
}

fn id_of(w: &World, role: Role) -> String {
    trusted(&[w.stand_in.public_key_of(role)]).into_keys().next().unwrap()
}

#[tokio::test]
async fn a_channel_with_every_signature_gives_the_exact_package_and_who_vouched_for_it() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let found = Ask::of(&w).verify(&w).await.unwrap();
    assert_eq!(found.bytes, greeter(GREETER));
    assert_eq!(found.recipe, None);
    assert_eq!(found.serial, 3);
    assert_eq!(found.targets, [(GREETER.to_owned(), Platform::Wasm)]);
    assert_eq!(found.publisher, w.stand_in.key_id());
    assert_eq!(found.curator, id_of(&w, Role::Curator));
    assert_eq!(found.verifier, id_of(&w, Role::Verifier));
    assert_eq!(found.descriptor.id, GREETER);
    assert_eq!(found.descriptor.permissions, ["storage"]);
    assert_eq!(found.descriptor.sha256, sha256(&found.bytes));
    assert_eq!(found.release_ref.repository, "plugins/0/release");
    assert_eq!(found.release_ref.digest, found.descriptor_digest);
    assert_eq!(found.evidence_ref.repository, "plugins/0/proof");
    assert_eq!(found.evidence_ref.digest, found.evidence_digest);
    assert!(found.channel_digest.starts_with("sha256:"));
}

#[tokio::test]
async fn curators_publishers_and_verifiers_must_all_be_there_and_share_no_key() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let good = Ask::of(&w);
    let (curators, publishers, verifiers) = (&good.curators, &good.publishers, &good.verifiers);
    let with_curator = curators.iter().chain(publishers).map(|(k, v)| (k.clone(), v.clone()));
    let renamed = curators.values().map(|key| ("another-name".to_owned(), key.clone()));
    let cases = [
        (
            "curator publishes",
            Ask {
                publishers: with_curator.collect(),
                ..good.clone()
            },
        ),
        (
            "curator verifies",
            Ask {
                verifiers: curators.clone(),
                ..good.clone()
            },
        ),
        (
            "curator verifies by another name",
            Ask {
                verifiers: renamed.collect(),
                ..good.clone()
            },
        ),
        (
            "publisher verifies",
            Ask {
                verifiers: publishers.clone(),
                ..good.clone()
            },
        ),
        (
            "verifier curates",
            Ask {
                curators: verifiers.clone(),
                ..good.clone()
            },
        ),
        (
            "no curator",
            Ask {
                curators: trusted(&[]),
                ..good.clone()
            },
        ),
        (
            "no publisher",
            Ask {
                publishers: trusted(&[]),
                ..good.clone()
            },
        ),
        (
            "no verifier",
            Ask {
                verifiers: trusted(&[]),
                ..good.clone()
            },
        ),
    ];
    for (name, ask) in cases {
        let detail = "Channel, publisher and qualification keys must be independent.";
        assert_eq!(refusal(ask.verify(&w).await), detail, "{name}");
    }
    assert_eq!(w.stand_in.requests(), Vec::<String>::new(), "nothing was fetched");
    good.verify(&w).await.unwrap();
}

#[tokio::test]
async fn a_channel_outside_its_namespace_is_never_fetched() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let good = Ask::of(&w);
    let host = w.stand_in.host();
    let outside = "This channel is outside the selected repository.";
    for (path, detail) in [
        ("elsewhere/channel:stable", outside),
        ("pluginsque/channel:stable", outside),
        ("plugins:stable", outside),
        ("plugins/channel@latest", "Invalid channel address."),
    ] {
        let ask = Ask {
            address: format!("{host}/{path}"),
            ..good.clone()
        };
        assert_eq!(refusal(ask.verify(&w).await), detail, "{path}");
    }
    assert_eq!(w.stand_in.requests(), Vec::<String>::new());
    good.verify(&w).await.unwrap();
}

#[tokio::test]
async fn an_expired_future_or_overlong_channel_or_one_for_another_source_is_refused() {
    wasm_refused(vec![
        ("namespace", Draft::channel(|c| c["namespace"] = json!("other")), STALE),
        ("name", Draft::channel(|c| c["channel"] = json!("beta")), STALE),
        ("no serial", Draft::channel(|c| c["serial"] = json!(0)), STALE),
        ("before time", Draft::channel(|c| c["issuedAt"] = json!(-1)), STALE),
        (
            "future",
            Draft::channel(|c| c["issuedAt"] = json!(super::NOW + 1)),
            STALE,
        ),
        ("expired", Draft::channel(|c| c["expiresAt"] = json!(super::NOW)), STALE),
        (
            "overlong",
            Draft::channel(|c| c["issuedAt"] = json!(super::NOW - 4001)),
            STALE,
        ),
        (
            "extra",
            Draft::channel(|c| c["note"] = json!("hello")),
            "Unreadable channel.",
        ),
    ])
    .await;
}

#[tokio::test]
async fn a_channel_is_good_until_the_last_second_of_its_longest_life() {
    let w = world(Vec::new());
    Draft::channel(|c| {
        c["issuedAt"] = json!(super::NOW - 4999);
        c["expiresAt"] = json!(super::NOW + 1);
    })
    .publish(&w);
    Ask::of(&w).verify(&w).await.unwrap();
}

#[tokio::test]
async fn a_channel_never_goes_back_behind_what_the_caller_already_saw() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let good = Ask::of(&w);
    let moved = "The channel moved backwards or replaced an existing revision.";
    let other = "sha256:other".to_owned();
    for previous in [(4, other.clone()), (3, other.clone())] {
        let ask = Ask {
            previous: Some(previous),
            ..good.clone()
        };
        assert_eq!(refusal(ask.verify(&w).await), moved);
    }
    assert_eq!(channels_seen(&w), 0);
    let digest = good.verify(&w).await.unwrap().channel_digest;
    for previous in [(3, digest), (2, other)] {
        let ask = Ask {
            previous: Some(previous),
            ..good.clone()
        };
        ask.verify(&w).await.unwrap();
    }
}

fn repeat(list: &mut Value) {
    let first = list[0].clone();
    list.as_array_mut().unwrap().push(first);
}

fn crowd(channel: &mut Value) {
    let first = channel["plugins"][0].clone();
    let many = (0..500).map(|n| {
        let mut other = first.clone();
        other["id"] = json!(format!("fixture.{n}"));
        other
    });
    channel["plugins"].as_array_mut().unwrap().extend(many);
}

#[tokio::test]
async fn a_channel_lists_each_plugin_and_platform_once_and_the_one_asked_for() {
    let repeated = "The channel has duplicate plugins or too many entries.";
    wasm_refused(vec![
        ("plugin twice", Draft::channel(|c| repeat(&mut c["plugins"])), repeated),
        ("501 plugins", Draft::channel(crowd), repeated),
        (
            "not listed",
            Draft::channel(|c| c["plugins"][0]["id"] = json!("fixture.other")),
            "The channel does not include this plugin.",
        ),
        (
            "platform twice",
            Draft::channel(|c| repeat(&mut c["plugins"][0]["evidence"])),
            "The channel repeats a platform.",
        ),
        (
            "another platform only",
            Draft::channel(|c| c["plugins"][0]["evidence"][0]["platform"] = json!("linux-amd64")),
            "No qualification is available for this platform.",
        ),
        (
            "a platform the release never named",
            Draft::channel(|c| {
                repeat(&mut c["plugins"][0]["evidence"]);
                c["plugins"][0]["evidence"][1]["platform"] = json!("linux-amd64");
            }),
            "Each declared platform needs its own proof in order.",
        ),
    ])
    .await;
}

#[tokio::test]
async fn each_document_needs_the_signature_of_its_own_role() {
    let mut cases = Vec::new();
    for signing in [
        Signing::Unsigned,
        Signing::Foreign,
        Signing::Flipped,
        Signing::Another,
        PUBLISHER,
        VERIFIER,
    ] {
        let mut draft = Draft::good();
        draft.channel.signing = signing;
        cases.push(("channel", draft, UNSIGNED));
    }
    for signing in [
        Signing::Unsigned,
        Signing::Foreign,
        Signing::Flipped,
        Signing::Another,
        CURATOR,
        VERIFIER,
    ] {
        cases.push((
            "release",
            Draft::good().offering(|o| o.release.signing = signing),
            UNSIGNED,
        ));
    }
    for signing in [
        Signing::Unsigned,
        Signing::Foreign,
        Signing::Flipped,
        Signing::Another,
        CURATOR,
        PUBLISHER,
    ] {
        cases.push((
            "proof",
            Draft::good().offering(|o| o.statement.signing = signing),
            UNSIGNED,
        ));
    }
    wasm_refused(cases).await;
}

#[tokio::test]
async fn a_package_needs_a_publishers_signature_and_the_same_one_as_its_release() {
    let w = world(Vec::new());
    let ask = Ask::of(&w);
    for signing in [Signing::Unsigned, Signing::Foreign, CURATOR, VERIFIER] {
        Draft::good().offering(|offer| offer.signing = signing).publish(&w);
        assert_eq!(
            ask.verify(&w).await.unwrap_err().code,
            "package_unsigned",
            "{signing:?}"
        );
    }
    let disagree = "The package and release publishers disagree.";
    let cases = vec![
        ("package", Draft::good().offering(|o| o.signing = RIVAL), disagree),
        (
            "release",
            Draft::good().offering(|o| o.release.signing = RIVAL),
            disagree,
        ),
    ];
    each_refused(&w, &ask, &Draft::good(), cases).await;
}

#[tokio::test]
async fn documents_of_the_wrong_kind_are_refused() {
    let mut channel = Draft::good();
    channel.channel.media = "application/json";
    let unidentified = "Evidence does not identify this exact release.";
    wasm_refused(vec![
        ("channel", channel, FORMAT),
        (
            "release",
            Draft::good().offering(|o| o.release.media = "application/json"),
            FORMAT,
        ),
        (
            "proof",
            Draft::good().offering(|o| o.statement.media = "application/json"),
            FORMAT,
        ),
        (
            "statement type",
            Draft::statement(|s| s["_type"] = json!("https://in-toto.io/Statement/v0.1")),
            unidentified,
        ),
        (
            "predicate",
            Draft::statement(|s| s["predicateType"] = json!("https://slsa.dev/provenance/v1")),
            unidentified,
        ),
        (
            "extra",
            Draft::statement(|s| s["note"] = json!(1)),
            "Unreadable qualification evidence.",
        ),
        (
            "release extra",
            Draft::release(|r| r["note"] = json!(1)),
            "Unreadable release descriptor.",
        ),
        (
            "failed check",
            Draft::statement(|s| s["predicate"]["outcomes"][0]["status"] = json!("failed")),
            "A qualification check failed, was skipped or was repeated.",
        ),
    ])
    .await;
}

#[tokio::test]
async fn a_release_for_another_plugin_namespace_or_server_is_refused() {
    wasm_refused(vec![
        ("id", Draft::release(|r| r["id"] = json!("fixture.other")), MISMATCH),
        (
            "namespace",
            Draft::release(|r| r["inputs"]["namespace"] = json!("other")),
            MISMATCH,
        ),
        (
            "newer patch",
            Draft::release(|r| r["inputs"]["minimumHost"] = json!("0.1.1")),
            MISMATCH,
        ),
        (
            "newer major",
            Draft::release(|r| r["inputs"]["minimumHost"] = json!("10.0.0")),
            MISMATCH,
        ),
        ("empty", Draft::release(|r| r["size"] = json!(0)), MISMATCH),
        (
            "huge",
            Draft::release(|r| r["size"] = json!(64 * 1024 * 1024 + 1)),
            MISMATCH,
        ),
        (
            "larger",
            Draft::release(|r| r["size"] = json!(r["size"].as_u64().unwrap() + 1)),
            DIFFERENT,
        ),
        (
            "other hash",
            Draft::release(|r| r["sha256"] = json!("0".repeat(64))),
            DIFFERENT,
        ),
        (
            "quiet permission",
            Draft::release(|r| r["permissions"] = json!([])),
            DIFFERENT,
        ),
        (
            "other version",
            Draft::release(|r| r["version"] = json!("1.0.1")),
            DIFFERENT,
        ),
    ])
    .await;
}

#[tokio::test]
async fn a_package_larger_than_its_release_says_is_not_downloaded_whole() {
    let w = world(Vec::new());
    Draft::release(|r| r["size"] = json!(3)).publish(&w);
    let failure = Ask::of(&w).verify(&w).await.unwrap_err();
    assert_eq!(failure.code, "registry_too_large");
    assert_eq!(channels_seen(&w), 0);
}

#[tokio::test]
async fn every_file_is_inside_the_namespace_and_pinned_to_a_digest() {
    wasm_refused(vec![
        (
            "release elsewhere",
            Draft::channel(|c| c["plugins"][0]["release"]["repository"] = json!("elsewhere/release")),
            OUTSIDE,
        ),
        (
            "release beside",
            Draft::channel(|c| c["plugins"][0]["release"]["repository"] = json!("pluginsque/release")),
            OUTSIDE,
        ),
        (
            "release climbs",
            Draft::channel(|c| c["plugins"][0]["release"]["repository"] = json!("plugins/../elsewhere")),
            OUTSIDE,
        ),
        (
            "release by tag",
            Draft::channel(|c| c["plugins"][0]["release"]["digest"] = json!("stable")),
            OUTSIDE,
        ),
        (
            "proof elsewhere",
            Draft::channel(|c| c["plugins"][0]["evidence"][0]["statement"]["repository"] = json!("elsewhere/proof")),
            OUTSIDE,
        ),
        (
            "proof by short digest",
            Draft::channel(|c| c["plugins"][0]["evidence"][0]["statement"]["digest"] = json!("sha256:abc")),
            OUTSIDE,
        ),
        (
            "package elsewhere",
            Draft::release(|r| r["inputs"]["package"]["repository"] = json!("elsewhere/package")),
            MISMATCH,
        ),
        (
            "package by tag",
            Draft::release(|r| r["inputs"]["package"]["digest"] = json!("stable")),
            MISMATCH,
        ),
    ])
    .await;
}

#[tokio::test]
async fn two_plugins_in_one_channel_are_each_checked() {
    let w = world(Vec::new());
    let mut draft = Draft::of(vec![Offer::wasm(GREETER), Offer::wasm("fixture.second")]);
    draft.publish(&w);
    let second = Ask {
        plugin: "fixture.second",
        ..Ask::of(&w)
    };
    let found = second.verify(&w).await.unwrap();
    assert_eq!(found.bytes, greeter("fixture.second"));
    assert_eq!(found.targets.len(), 2);
    let other = world(Vec::new());
    draft.offers[1].release.signing = Signing::Foreign;
    draft.publish(&other);
    let second = Ask {
        plugin: "fixture.second",
        ..Ask::of(&other)
    };
    assert_eq!(refusal(second.verify(&other).await), UNSIGNED);
    Ask::of(&other).verify(&other).await.unwrap();
}
