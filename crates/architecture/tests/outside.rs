use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use wordperch_architecture::Workspace;

const SHIPPED: &[&str] = &[
    "crates",
    "plugins/shelf",
    "plugins/sdk",
    "apps/flutter/lib",
    "deploy/install.sh",
];
const READ: &[&str] = &["rs", "dart", "sh"];
const DEVELOPERS: &[&str] = &[
    "crates/architecture/",
    "crates/conformance/",
    "crates/testkit/",
    "apps/flutter/lib/experiments/",
    "apps/flutter/lib/studio/",
];

const CONTACTED: &[(&str, &str)] = &[
    (
        "api.github.com",
        "asks GitHub for a newer version, unless WORDPERCH_UPDATE_CHECK is off",
    ),
    (
        "api.push.apple.com",
        "a notification to an iPhone, with the server's own key",
    ),
    ("api.sandbox.push.apple.com", "the same for a development build"),
    ("auth.openai.com", "signs a ChatGPT account out"),
    ("chatgpt.com", "a ChatGPT account the person added"),
    ("claude.ai", "a Claude account the person added"),
    ("code.claude.com", "where Claude's program and its terms are"),
    ("downloads.claude.ai", "Claude's program, once a person asks for it"),
    ("github.com", "the release a person asks for, and OpenAI's program"),
    ("gitlab.com", "signs plugins from GitLab"),
    ("letsencrypt.org", "the terms a person reads before a secure address"),
    ("login.tailscale.com", "Tailscale, once a person chooses it"),
    ("openai.com", "OpenAI's terms"),
    ("openrouter.ai", "an OpenRouter key the person added"),
    ("platform.openai.com", "how OpenAI keeps what it is sent"),
    ("readwise.io", "Readwise, once a person connects it"),
    ("rustup.rs", "a hint for people who write plugins"),
    (
        "snapshot.debian.org",
        "the packages an AI program's container is made from",
    ),
];

const NAMES: &[(&str, &str)] = &[
    ("a9.com", "OpenSearch in a catalogue"),
    ("in-toto.io", "the kind of a signed statement"),
    ("opds-spec.org", "OPDS relations"),
    ("purl.org", "Dublin Core"),
    ("schemas.openid.net", "a claim in a sign-in"),
    ("sigstore.dev", "the kind of a signature"),
    ("wordperch.app", "the id of the voice cards, which no code opens"),
    (
        "wordperch.org",
        "the id of a plugin's build statement, which no code opens",
    ),
    ("www.idpf.org", "EPUB"),
    ("www.w3.org", "XML and HTML"),
];

const RESERVED: &[&str] = &["example", "test", "invalid", "localhost", "local", "home"];

fn files(path: &Path) -> Vec<PathBuf> {
    if path.is_symlink() {
        return Vec::new();
    }
    match std::fs::read_dir(path) {
        Ok(entries) => entries.flatten().flat_map(|entry| files(&entry.path())).collect(),
        Err(_) => vec![path.to_path_buf()],
    }
}

fn shipped(path: &str) -> bool {
    let tests = path
        .split('/')
        .any(|part| matches!(part, "tests" | "tests.rs" | "target" | "build"));
    let kind = path.rsplit('.').next().unwrap_or_default();
    !tests && READ.contains(&kind) && !DEVELOPERS.iter().any(|one| path.starts_with(one))
}

fn outside_tests(text: &str) -> &str {
    text.split("\n#[cfg(test)]\nmod ").next().unwrap_or(text)
}

fn reserved(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or_default();
    let example = ["example.com", "example.org", "example.net"]
        .iter()
        .any(|one| host == *one || host.ends_with(&format!(".{one}")));
    example || RESERVED.contains(&last)
}

fn hosts(text: &str) -> BTreeSet<String> {
    let after = |scheme| text.split(scheme).skip(1);
    after("https://")
        .chain(after("http://"))
        .chain(after("wss://"))
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .collect::<String>()
                .trim_end_matches('.')
                .to_ascii_lowercase()
        })
        .filter(|host| {
            let last = host.rsplit('.').next().unwrap_or_default();
            host.contains('.') && last.len() > 1 && last.chars().all(|c| c.is_ascii_alphabetic())
        })
        .filter(|host| !reserved(host))
        .collect()
}

fn written(top: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut found = BTreeMap::<String, BTreeSet<String>>::new();
    for root in SHIPPED {
        let root = top.join(root);
        assert!(root.exists(), "{} moved: update this list", root.display());
        for file in files(&root) {
            let path = file
                .strip_prefix(top)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            if !shipped(&path) {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            for host in hosts(outside_tests(&text)) {
                found.entry(host).or_default().insert(path.clone());
            }
        }
    }
    found
}

#[test]
fn every_outside_address_is_known_and_none_is_run_by_the_project() {
    let workspace = Workspace::load().expect("cargo metadata");
    let written = written(&workspace.root);
    let known: BTreeSet<&str> = CONTACTED.iter().chain(NAMES).map(|(host, _)| *host).collect();
    let new: Vec<_> = written
        .iter()
        .filter(|(host, _)| !known.contains(host.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "WordPerch contacts nothing the project runs. Say in CONTACTED or NAMES who runs these and when they are asked: {new:#?}"
    );
    let gone: Vec<_> = known.iter().filter(|host| !written.contains_key(**host)).collect();
    assert!(gone.is_empty(), "nothing names these any more: {gone:#?}");
    let ours: Vec<_> = CONTACTED
        .iter()
        .filter(|(host, _)| host.contains("wordperch"))
        .collect();
    assert!(ours.is_empty(), "the project runs no service: {ours:#?}");
}

#[test]
fn an_address_is_found_wherever_it_stands() {
    let text = "get(\"https://Updates.WordPerch.app/v1\") or http://10.0.0.1/ or wss://voice.example or https://a.example.com.";
    assert_eq!(hosts(text), BTreeSet::from(["updates.wordperch.app".to_owned()]));
    assert_eq!(hosts("https://{host}/ and https://one"), BTreeSet::new());
}
