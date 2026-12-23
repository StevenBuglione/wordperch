use wordperch_architecture::{MAX_LINES, Workspace, tracked_rust_files};

#[test]
fn source_files_stay_small() {
    let workspace = Workspace::load().expect("cargo metadata");
    let over: Vec<String> = tracked_rust_files(&workspace.root)
        .into_iter()
        .filter_map(|path| {
            let lines = std::fs::read_to_string(workspace.root.join(&path))
                .unwrap_or_default()
                .lines()
                .count();
            (lines > MAX_LINES).then(|| format!("{}: {lines} lines", path.display()))
        })
        .collect();
    assert!(
        over.is_empty(),
        "split these files into modules of at most {MAX_LINES} lines: {over:#?}"
    );
}

#[test]
fn modules_do_not_reexport_globs() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut over = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_start();
            if (line.starts_with("pub use ") || line.starts_with("pub(crate) use ")) && line.contains("::*") {
                over.push(format!("{}:{}", path.display(), index + 1));
            }
        }
    }
    assert!(over.is_empty(), "name what a module re-exports: {over:#?}");
}

#[test]
fn http_reaches_sql_only_in_its_tests() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut outside_tests = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        if !path.starts_with("crates/http/src") {
            continue;
        }
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let in_test = index > 0 && lines.get(index - 1).is_some_and(|l| l.trim() == "#[cfg(test)]");
            if line.contains("disallowed_methods") && !(in_test && line.trim_start().starts_with("#[expect(")) {
                outside_tests.push(format!("{}:{}", path.display(), index + 1));
            }
        }
    }
    assert!(
        outside_tests.is_empty(),
        "move this SQL into its domain crate and call it through the api trait: {outside_tests:#?}"
    );
}

#[test]
fn http_clippy_extends_the_workspace_config() {
    let workspace = Workspace::load().expect("cargo metadata");
    let root = std::fs::read_to_string(workspace.root.join("clippy.toml")).unwrap_or_default();
    let http = std::fs::read_to_string(workspace.root.join("crates/http/clippy.toml")).unwrap_or_default();
    let shared: String = http
        .lines()
        .filter(|line| !line.contains("\"rusqlite::"))
        .flat_map(|line| [line, "\n"])
        .collect();
    assert!(http.contains("\"rusqlite::Connection::query_row\""));
    assert_eq!(
        shared, root,
        "crates/http/clippy.toml must be clippy.toml plus the rusqlite methods"
    );
}

const LAUNCHERS: &[&str] = &[
    "process::Command",
    "Command::new",
    "tokio::process",
    "CommandExt",
    "process::Child",
    "posix_spawn",
    "libc::fork",
    "libc::vfork",
    "libc::exec",
    "unistd::fork",
    "unistd::exec",
    "pre_exec",
];

const LAUNCHES: &[&str] = &[
    "crates/content/src/helper.rs",
    "crates/agents/src/service.rs",
    "crates/architecture/src/lib.rs",
];

#[test]
fn only_the_helper_the_podman_service_and_the_architecture_tests_start_host_processes() {
    let workspace = Workspace::load().expect("cargo metadata");
    let shipped: Vec<String> = tracked_rust_files(&workspace.root)
        .into_iter()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .filter(|path| path.split('/').nth(2) == Some("src") && path.starts_with("crates/"))
        .collect();
    for expected in ["crates/agents/src/runtime.rs", "crates/agents/src/engine.rs"] {
        assert!(shipped.iter().any(|p| p == expected), "{expected} was not scanned");
    }
    let offenders: Vec<String> = shipped
        .iter()
        .filter(|path| !LAUNCHES.contains(&path.as_str()))
        .filter_map(|path| {
            let text = std::fs::read_to_string(workspace.root.join(path)).unwrap_or_default();
            LAUNCHERS
                .iter()
                .find(|launcher| text.contains(*launcher))
                .map(|launcher| format!("{path} ({launcher})"))
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "agent programs run in a container, never as a host process: {offenders:#?}"
    );
}

#[test]
fn lints_are_silenced_only_by_expectations() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut wrong = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        let shared_support = path
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .skip_while(|part| part != "tests")
            .count()
            > 2;
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_start();
            if !line.starts_with("#![allow(") {
                continue;
            }
            let dead_code_only = line.starts_with("#![allow(dead_code, reason = ");
            if !(shared_support && dead_code_only) {
                wrong.push(format!("{}:{}", path.display(), index + 1));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "silence a lint with #![expect(lint, reason = \"...\")], which fails once nothing needs it; only a shared test support module may allow dead_code: {wrong:#?}"
    );
}

fn log_calls(text: &str) -> impl Iterator<Item = (usize, &str)> {
    ["trace", "debug", "info", "warn", "error"]
        .into_iter()
        .flat_map(move |level| {
            let opening = format!("tracing::{level}!(");
            let starts: Vec<usize> = text
                .match_indices(&opening)
                .map(|(at, found)| at + found.len())
                .collect();
            starts.into_iter().filter_map(move |start| {
                let rest = text.get(start..)?;
                let end = rest
                    .find(");\n")
                    .into_iter()
                    .chain(rest.find("),\n"))
                    .min()
                    .unwrap_or(rest.len());
                Some((text.get(..start)?.lines().count(), rest.get(..end)?))
            })
        })
}

#[test]
fn a_log_messages_wording_is_fixed_and_its_data_stays_in_fields() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut built = Vec::new();
    for path in tracked_rust_files(&workspace.root) {
        if !path.starts_with("crates") || !path.components().any(|part| part.as_os_str() == "src") {
            continue;
        }
        let text = std::fs::read_to_string(workspace.root.join(&path)).unwrap_or_default();
        for (line, call) in log_calls(&text) {
            let quoted = call.split('"').skip(1).step_by(2);
            if quoted.into_iter().any(|literal| literal.contains('{')) {
                built.push(format!("{}:{line}", path.display()));
            }
        }
    }
    assert!(
        built.is_empty(),
        "the server keeps a message's wording at every level, so put its data in fields: {built:#?}"
    );
}
