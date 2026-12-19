use std::path::PathBuf;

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
pub const SUFFIXES: &[&str] = &["_API_KEY", "_AUTH_TOKEN", "_OAUTH_TOKEN", "_ACCESS_TOKEN"];
pub const FOLDERS: &[(&str, &str)] = &[
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_STATE_HOME", ".local/state"),
    ("XDG_DATA_HOME", ".local/share"),
    ("XDG_CACHE_HOME", ".cache"),
    ("XDG_RUNTIME_DIR", "run"),
    ("TMPDIR", "tmp"),
];

pub fn secret(name: &str) -> bool {
    SEALED.contains(&name) || SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

pub fn testing() -> bool {
    std::env::var("WORDPERCH_TEST").as_deref() == Ok("1")
}

pub fn home() -> Option<PathBuf> {
    let home = std::env::var_os("WORDPERCH_TEST_HOME").map(PathBuf::from)?;
    (testing() && std::env::var_os("HOME").map(PathBuf::from).as_ref() == Some(&home)).then_some(home)
}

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

pub fn scrubbed() -> Vec<(String, String)> {
    std::env::vars().filter(|(name, _)| !secret(name)).collect()
}
