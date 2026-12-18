//! The sealed test home (#163, #268): automated tests never use a real account.
//!
//! `tools/dev/sealed-test`, which nextest runs every Rust test process through (`.config/nextest.toml`), gives each
//! process a fresh owner-only home with its own XDG folders and temporary folder, removes AI provider keys, profile
//! overrides and the desktop keyring's bus, and sets `WORDPERCH_TEST=1` and `WORDPERCH_TEST_HOME`. It is what
//! `tools/dev/sealed_tests.py` does for the Python tests (and what [`wordperch.test-isolation.gradle.kts`] did for the
//! retired Kotlin ones); the lists must stay the same. There is deliberately no switch to turn it off.
//!
//! Code that could reach a real sign-in asks [`testing`] first and refuses to read a lab profile under it.
//!
//! [`wordperch.test-isolation.gradle.kts`]: https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/build-logic/src/main/kotlin/wordperch.test-isolation.gradle.kts

use std::path::PathBuf;

/// Variables that point a provider CLI at a profile, or carry a key or session, and the keyring's bus.
pub const SEALED: &[&str] = &[
    "CODEX_HOME",
    "CLAUDE_CONFIG_DIR",
    "GEMINI_CLI_HOME",
    "OPENCODE_CONFIG",
    "OPENCODE_CONFIG_DIR",
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "OPENROUTER_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "DBUS_SESSION_BUS_ADDRESS",
];
/// Any variable ending in one of these carries a credential.
pub const SUFFIXES: &[&str] = &["_API_KEY", "_AUTH_TOKEN", "_OAUTH_TOKEN", "_ACCESS_TOKEN"];
/// The folders the sealed home holds, by the variable that names each, relative to the home.
pub const FOLDERS: &[(&str, &str)] = &[
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_STATE_HOME", ".local/state"),
    ("XDG_DATA_HOME", ".local/share"),
    ("XDG_CACHE_HOME", ".cache"),
    ("XDG_RUNTIME_DIR", "run"),
    ("TMPDIR", "tmp"),
];

/// Whether a variable may carry a secret or point at a real profile.
pub fn secret(name: &str) -> bool {
    SEALED.contains(&name) || SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

/// Whether this process runs as a test (`WORDPERCH_TEST=1`): then no lab profile may be read and no live lab starts.
pub fn testing() -> bool {
    std::env::var("WORDPERCH_TEST").as_deref() == Ok("1")
}

/// The sealed home this process runs in, when it runs in one: `HOME` is `WORDPERCH_TEST_HOME` under `WORDPERCH_TEST=1`.
pub fn home() -> Option<PathBuf> {
    let home = std::env::var_os("WORDPERCH_TEST_HOME").map(PathBuf::from)?;
    (testing() && std::env::var_os("HOME").map(PathBuf::from).as_ref() == Some(&home)).then_some(home)
}

/// What is wrong with this process's seal, if anything: for the guard test and for helpers that start programs.
pub fn problems() -> Vec<String> {
    let mut out = Vec::new();
    let Some(home) = home() else {
        out.push(
            "not in a sealed test home: run the tests with `tools/dev/cargo nextest run`, which seals each one".into(),
        );
        return out;
    };
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy();
        if secret(&name) {
            out.push(format!("{name} is set"));
        }
    }
    for (variable, folder) in FOLDERS {
        let expected = home.join(folder);
        match std::env::var_os(variable).map(PathBuf::from) {
            Some(set) if set == expected && set.is_dir() => {}
            other => out.push(format!("{variable} is {other:?}, not {}", expected.display())),
        }
    }
    #[cfg(unix)]
    for folder in [home.clone(), home.join("run")] {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&folder).map(|m| m.permissions().mode() & 0o777);
        if mode.as_ref().ok() != Some(&0o700) {
            out.push(format!("{} is not owner-only ({mode:?})", folder.display()));
        }
    }
    out
}

/// The environment for a program a test starts: this one without any secret, as `env_clear` plus these pairs.
pub fn scrubbed() -> Vec<(String, String)> {
    std::env::vars().filter(|(name, _)| !secret(name)).collect()
}
