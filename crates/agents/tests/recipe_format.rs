#![cfg(test)]

use serde_json::{Value, json};
use wordperch_agents::recipes::document::{AMD64, ARM64, Addresses, Document, compare_versions};
use wordperch_agents::recipes::programs::PROGRAMS;
use wordperch_agents::recipes::{self, bundled};

fn sample(program: &str) -> Value {
    serde_json::to_value(bundled(program).expect("a bundled recipe")).expect("json")
}

fn parsed(value: &Value, program: &str) -> Result<Document, String> {
    Document::parse(value.to_string().as_bytes(), program, Addresses::Official).map_err(|e| e.0)
}

fn refused(change: impl FnOnce(&mut Value)) -> String {
    let mut recipe = sample("claude");
    change(&mut recipe);
    parsed(&recipe, "claude").expect_err("refused")
}

#[test]
fn every_program_has_a_bundled_recipe_for_both_processors() {
    for program in &PROGRAMS {
        let recipe = bundled(&program.id).unwrap_or_else(|| panic!("{}", program.id));
        for platform in [AMD64, ARM64] {
            let download = &recipe.downloads[platform];
            assert_eq!(
                download.libraries.is_empty(),
                !program.needs_libraries,
                "{}",
                program.id
            );
            assert!(download.source.contains(&recipe.version), "{}", download.source);
            let names: Vec<&str> = download.companions.iter().map(|one| one.name.as_str()).collect();
            assert_eq!(names, program.companions.as_ref(), "{}", program.id);
            for companion in &download.companions {
                assert!(companion.source.contains(&recipe.version), "{}", companion.source);
            }
        }
        assert_eq!(recipe.limits.memory_mib, program.memory_mib);
        assert_eq!(recipe.limits.processes, program.processes);
        assert!(recipe.suits(include_str!("../../../VERSION").trim()));
    }
    assert_eq!(recipes::built_in().len(), PROGRAMS.len());
}

#[test]
fn a_newer_format_and_unknown_fields_are_refused_in_plain_words() {
    assert_eq!(
        refused(|r| {
            r["format"] = json!(2);
            r["novelty"] = json!(true);
        }),
        "The recipe uses format 2, and this WordPerch reads format 1. Update WordPerch to use it"
    );
    let unknown = "The recipe has a field this WordPerch doesn't know: sandbox. Update WordPerch to use it";
    assert_eq!(refused(|r| r["sandbox"] = json!("off")), unknown);
    assert_eq!(refused(|r| r["limits"]["sandbox"] = json!("off")), unknown);
    assert_eq!(refused(|r| r["downloads"][AMD64]["sandbox"] = json!("off")), unknown);
    let mut missing = sample("claude");
    missing.as_object_mut().expect("an object").remove("hosts");
    assert_eq!(
        parsed(&missing, "claude").unwrap_err(),
        "The recipe doesn't say its hosts"
    );
    for bad in ["", "[]", "{}", "{\"format\":0}", "{\"format\":\"1\"}"] {
        let problem = Document::parse(bad.as_bytes(), "claude", Addresses::Official).unwrap_err();
        assert_eq!(problem.0, "The recipe isn't readable", "{bad}");
    }
    let large = vec![b' '; 65 * 1024];
    let problem = Document::parse(&large, "claude", Addresses::Official).unwrap_err();
    assert_eq!(problem.0, "The recipe is larger than 64 KB");
}

#[test]
fn a_recipe_never_widens_what_core_grants() {
    let network = "The recipe asks for more of the network than this WordPerch allows Claude";
    for host in ["example.com", "*.com", "notclaude.ai", "openai.com"] {
        assert_eq!(refused(|r| r["hosts"] = json!(["claude.ai", host])), network, "{host}");
    }
    for hosts in [json!([]), json!(["claude.ai", "claude.ai"])] {
        assert_eq!(
            refused(|r| r["hosts"] = hosts),
            "The recipe's list of hosts isn't valid"
        );
    }
    let resources = "The recipe asks for more memory or processes than this WordPerch allows Claude";
    assert_eq!(refused(|r| r["limits"]["memoryMiB"] = json!(4096)), resources);
    assert_eq!(refused(|r| r["limits"]["processes"] = json!(257)), resources);
    assert_eq!(
        refused(|r| r["limits"]["memoryMiB"] = json!(0)),
        "The recipe's limits are too low to start the program"
    );
    assert_eq!(
        refused(|r| r["tools"] = json!(["Bash"])),
        "The recipe asks for more tools than this WordPerch allows Claude"
    );
    let start = "The recipe starts Claude or signs in to it in a way this WordPerch doesn't support";
    assert_eq!(refused(|r| r["launch"] = json!("ACP")), start);
    assert_eq!(refused(|r| r["signIn"] = json!("DEVICE_CODE")), start);
    let narrower = {
        let mut recipe = sample("claude");
        recipe["hosts"] = json!(["api.anthropic.com"]);
        recipe["limits"] = json!({"memoryMiB": 1024, "processes": 64});
        parsed(&recipe, "claude")
    };
    assert_eq!(narrower.expect("less is fine").hosts, ["api.anthropic.com"]);
}

#[test]
fn downloads_come_only_from_official_addresses() {
    let official = "The recipe's download isn't at Anthropic's official address";
    for source in [
        "https://example.com/claude",
        "http://downloads.claude.ai/claude-code-releases/2/claude",
        "https://downloads.claude.ai/claude-code-releases/../other",
        "https://downloads.claude.ai/claude-code-releases/2/claude?x=1",
        "https://downloads.claude.ai@example.com/claude-code-releases/",
        "http://127.0.0.1:9000/claude",
        "",
    ] {
        assert_eq!(
            refused(|r| r["downloads"][AMD64]["source"] = json!(source)),
            official,
            "{source}"
        );
    }
    assert_eq!(
        refused(|r| r["downloads"][ARM64]["sha256"] = json!("E1")),
        "The recipe has a checksum that isn't a SHA-256 or a SHA-512"
    );
    let archive = "The recipe's libraries aren't packages from Debian's snapshot archive";
    for source in [
        "https://example.com/libc6.deb",
        "https://snapshot.debian.org/archive/debian/x/libc6.tar",
    ] {
        assert_eq!(
            refused(|r| r["downloads"][AMD64]["libraries"][0]["source"] = json!(source)),
            archive
        );
    }
    let files = "The recipe's list of library files isn't valid";
    for names in [
        json!([]),
        json!(["libc.so.6"]),
        json!(["ld-linux-x86-64.so.2", "../libc.so.6"]),
        json!(["ld-linux-x86-64.so.2", "sh"]),
        json!(["ld-linux-x86-64.so.2", "libc.so.6", "libc.so.6"]),
    ] {
        assert_eq!(
            refused(|r| r["downloads"][AMD64]["libraries"][0]["files"] = names),
            files
        );
    }
    let mut codex = sample("codex");
    codex["downloads"][AMD64]["libraries"] = sample("claude")["downloads"][AMD64]["libraries"].clone();
    assert_eq!(
        parsed(&codex, "codex").unwrap_err(),
        "The recipe adds libraries ChatGPT doesn't use"
    );
}

#[test]
fn a_companion_must_be_one_the_program_uses_from_its_own_vendor() {
    let companions = sample("codex")["downloads"][AMD64]["companions"].clone();
    let refused_by_codex = |change: fn(&mut Value)| {
        let mut codex = sample("codex");
        change(&mut codex["downloads"][AMD64]["companions"]);
        parsed(&codex, "codex").unwrap_err()
    };
    let unknown = "The recipe adds a companion program ChatGPT doesn't use";
    assert_eq!(refused_by_codex(|c| c[0]["name"] = json!("sh")), unknown);
    assert_eq!(
        refused_by_codex(|c| c[0]["source"] = json!("https://example.com/codex-code-mode-host.tar.gz")),
        unknown
    );
    assert_eq!(
        refused_by_codex(|c| {
            let again = c[0].clone();
            c.as_array_mut().expect("a list").push(again);
        }),
        unknown
    );
    assert_eq!(
        refused_by_codex(|c| c[0]["sha256"] = json!("E1")),
        "The recipe has a checksum that isn't a SHA-256 or a SHA-512"
    );
    assert_eq!(
        refused(|r| r["downloads"][AMD64]["companions"] = companions),
        "The recipe adds a companion program Claude doesn't use"
    );
}

#[test]
fn a_missing_processor_is_named_with_its_reason() {
    assert_eq!(
        refused(|r| {
            r["downloads"].as_object_mut().expect("an object").remove(ARM64);
        }),
        "The recipe must offer linux/arm64 or say why it doesn't"
    );
    assert_eq!(
        refused(|r| r["unavailable"] = json!({ARM64: "Both"})),
        "The recipe must offer linux/arm64 or say why it doesn't"
    );
    assert_eq!(
        refused(|r| r["unavailable"] = json!({"linux/riscv64": "No build"})),
        "The recipe names a platform this WordPerch doesn't know: linux/riscv64"
    );
    let mut recipe = sample("opencode");
    recipe["downloads"].as_object_mut().expect("an object").remove(ARM64);
    recipe["unavailable"] = json!({ARM64: "OpenCode published no checksum for it"});
    let recipe = parsed(&recipe, "opencode").expect("a recipe");
    assert!(recipe.harness(ARM64).is_none());
    assert_eq!(
        recipe.missing(ARM64),
        "OpenRouter 2.5.1 isn't available for this server's processor (linux/arm64): OpenCode published no checksum \
         for it"
    );
}

#[test]
fn a_recipe_is_only_for_the_program_it_names() {
    assert_eq!(
        parsed(&sample("codex"), "claude").unwrap_err(),
        "The recipe is for codex, not claude"
    );
    assert_eq!(
        parsed(&json!({"format": 1}), "claude").unwrap_err(),
        "The recipe doesn't say its program"
    );
    let numbers = "The recipe's version numbers aren't valid";
    for version in ["", "1", "1.2.3-beta", "01.2", "1.2.3.4.5", "latest"] {
        assert_eq!(refused(|r| r["version"] = json!(version)), numbers, "{version}");
        assert_eq!(
            refused(|r| r["minimumWordperch"] = json!(version)),
            numbers,
            "{version}"
        );
    }
    assert_eq!(refused(|r| r["revision"] = json!(0)), numbers);
}

#[test]
fn versions_compare_by_number() {
    use std::cmp::Ordering::{Equal, Greater, Less};
    for (a, b, order) in [
        ("2.10.0", "2.9.9", Greater),
        ("2.1", "2.1.0", Equal),
        ("0.177.4", "0.178", Less),
    ] {
        assert_eq!(compare_versions(a, b), order, "{a} {b}");
    }
    let recipe = bundled("claude").expect("a recipe");
    assert!(recipe.suits("0.1.0") && recipe.suits("1.0.0") && !recipe.suits("0.0.9"));
}

#[test]
fn an_update_is_only_a_candidate_under_the_readers_policy_and_exact_inputs() {
    use wordperch_agents::recipes::book::{Chosen, Origin};
    use wordperch_agents::recipes::candidate::{Discovery, Identity};
    for program in &PROGRAMS {
        let current = bundled(&program.id).expect("bundled");
        let mut next = current.clone();
        next.revision += 1;
        assert!(!Discovery::default().permits(current, &next, AMD64));
        assert!(Discovery::Revisions.permits(current, &next, AMD64));
        assert!(!Discovery::Newer.permits(&next, current, AMD64));
        assert!(!Discovery::Newer.permits(current, &next, "other"));
        next.version = "999999999.0.0".into();
        assert!(!Discovery::Patches.permits(current, &next, AMD64));
        let mut chosen = Chosen {
            document: current.clone(),
            origin: Origin::Bundled,
        };
        let plugin = "a".repeat(64);
        let helpers = "b".repeat(64);
        let builder = "c".repeat(64);
        let mut inputs = Identity {
            platform: AMD64,
            plugin: &plugin,
            helpers: &helpers,
            builder: &builder,
        };
        let old = chosen.candidate(&inputs).expect("current");
        assert_eq!(old.image.base_image, None);
        inputs.platform = ARM64;
        assert_ne!(old.fingerprint, chosen.candidate(&inputs).expect("arm").fingerprint);
        inputs.platform = AMD64;
        inputs.plugin = &builder;
        assert_ne!(
            old.fingerprint,
            chosen.candidate(&inputs).expect("other plugin").fingerprint
        );
        inputs.plugin = &plugin;
        chosen.document.revision += 1;
        assert_ne!(
            old.fingerprint,
            chosen.candidate(&inputs).expect("other recipe").fingerprint
        );
        inputs.helpers = "not pinned";
        assert!(chosen.candidate(&inputs).is_err());
    }
}
