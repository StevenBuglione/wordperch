use std::path::{Path, PathBuf};

use wordperch_architecture::Workspace;

const NEUTRAL: &[&str] = &[
    "crates/voice-api/src",
    "crates/contract/src/types/voice.rs",
    "crates/contract/src/types/voice",
    "crates/contract/src/operations/voice.rs",
    "crates/http/src/api/voice.rs",
    "crates/http/src/api/voice",
    "crates/intelligence-api/src/voice.rs",
    "crates/intelligence-api/src/voice",
    "crates/intelligence/src/voice.rs",
    "crates/intelligence/src/voice",
    "crates/providers/src/harness/socket.rs",
    "crates/providers/src/harness/talk.rs",
    "crates/providers/src/remote.rs",
    "crates/testkit/src/voice.rs",
    "crates/testkit/src/voice",
    "plugins/sdk",
    "plugins/contract-fixtures/realtime.rs",
    "plugins/samples/hello-talk",
    "apps/flutter/lib/data/voice_agents.dart",
    "apps/flutter/lib/data/voice_wire.dart",
    "apps/flutter/lib/reader/admin/voice_service.dart",
    "apps/flutter/lib/reader/voice",
    "apps/flutter/lib/studio/voice.dart",
];
const VENDORS: &[&str] = &["codex", "chatgpt", "openai"];
const PUBLISHED: &[&str] = &["codex_voice_off", "codex_voice_unavailable", "codex_voice_dropped"];
const READ: &[&str] = &["rs", "dart", "json", "toml"];

fn files(path: &Path) -> Vec<PathBuf> {
    if path.ends_with("target") || path.is_symlink() {
        return Vec::new();
    }
    match std::fs::read_dir(path) {
        Ok(entries) => entries.flatten().flat_map(|entry| files(&entry.path())).collect(),
        Err(_) => vec![path.to_path_buf()],
    }
}

fn names_a_vendor(line: &str) -> bool {
    let mut line = line.to_lowercase();
    for code in PUBLISHED {
        line = line.replace(code, "");
    }
    VENDORS.iter().any(|vendor| line.contains(vendor))
}

fn read(path: &Path) -> bool {
    path.extension()
        .and_then(|kind| kind.to_str())
        .is_some_and(|kind| READ.contains(&kind))
}

#[test]
fn only_a_voice_agent_names_its_vendor() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut found = Vec::new();
    for path in NEUTRAL {
        let path = workspace.root.join(path);
        assert!(path.exists(), "{} moved: update this list", path.display());
        for file in files(&path).into_iter().filter(|file| read(file)) {
            let text = std::fs::read_to_string(&file).expect("a source file");
            let lines = text.lines().enumerate().filter(|(_, line)| names_a_vendor(line));
            found.extend(lines.map(|(index, _)| format!("{}:{}", file.display(), index + 1)));
        }
    }
    assert!(
        found.is_empty(),
        "names, destinations and sign-in words come from the agent: {found:#?}"
    );
}
