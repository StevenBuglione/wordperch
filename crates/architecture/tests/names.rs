use std::path::{Path, PathBuf};

use wordperch_architecture::Workspace;

const PROGRAMS: &[&str] = &["Codex", "OpenCode"];
const SHOWN: &[&str] = &[
    "crates",
    "plugins/shelf",
    "apps/flutter/lib",
    "apps/flutter/l10n",
    "apps/flutter/i18n/screens/values",
    "apps/flutter/i18n/screens/values-es",
    "apps/flutter/i18n/kit/values",
    "apps/flutter/i18n/kit/values-es",
];
const READ: &[&str] = &["rs", "dart", "json", "xml"];

struct Allowed {
    file: &'static str,
    text: &'static str,
    why: &'static str,
}

const ALLOWED: &[Allowed] = &[
    Allowed {
        file: "crates/http/src/api/ai.rs",
        text: "readers' OpenCode setting couldn't be read",
        why: "a log line",
    },
    Allowed {
        file: "crates/intelligence/src/providers/codex.rs",
        text: "Codex's container did not start",
        why: "a log line",
    },
    Allowed {
        file: "crates/intelligence/src/providers/opencode.rs",
        text: "the key relay refused a completion from OpenCode",
        why: "a log line",
    },
    Allowed {
        file: "crates/intelligence/src/providers/codex.rs",
        text: "pub const DEFAULT_MODEL: &str = \"Codex\";",
        why: "the id of a saved model choice, shown as ChatGPT's choice",
    },
    Allowed {
        file: "crates/intelligence-api/src/catalog.rs",
        text: "\"Codex\" | \"Codex's choice\" => CHATGPT_CHOOSES,",
        why: "reads a saved choice under its new name",
    },
    Allowed {
        file: "crates/intelligence-api/src/tasks/model.rs",
        text: "label == \"ChatGPT plan with Codex\"",
        why: "reads a saved answer under its new name",
    },
    Allowed {
        file: "crates/intelligence-api/src/tasks/model.rs",
        text: "via != \"OpenCode\"",
        why: "reads a saved answer without the program that carried it",
    },
    Allowed {
        file: "crates/intelligence/src/gate/thinking.rs",
        text: "\"Codex\",",
        why: "finds the program's name in its own thinking and hides it",
    },
];

fn files(path: &Path) -> Vec<PathBuf> {
    if path.is_symlink() {
        return Vec::new();
    }
    match std::fs::read_dir(path) {
        Ok(entries) => entries.flatten().flat_map(|entry| files(&entry.path())).collect(),
        Err(_) => vec![path.to_path_buf()],
    }
}

fn shown_to_people(path: &str) -> bool {
    let developers = path.starts_with("crates/contract/")
        || path.starts_with("crates/testkit/")
        || path.starts_with("crates/architecture/")
        || path.starts_with("crates/conformance/")
        || path.starts_with("apps/flutter/lib/data/api/")
        || path
            .split('/')
            .any(|part| part == "tests" || part == "tests.rs" || part == "target");
    let kind = path.rsplit('.').next().unwrap_or_default();
    !developers && READ.contains(&kind)
}

fn outside_tests(text: &str) -> &str {
    text.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or(text)
}

fn names(line: &str, program: &str) -> bool {
    line.match_indices(program).any(|(at, found)| {
        let before = line[..at].chars().next_back();
        let after = line[at + found.len()..].chars().next();
        let inside = |next: Option<char>| next.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !inside(before) && !inside(after)
    })
}

fn names_a_program(line: &str) -> bool {
    !line.trim_start().starts_with("<!--") && PROGRAMS.iter().any(|program| names(line, program))
}

#[test]
fn people_read_chatgpt_and_openrouter_never_the_programs_behind_them() {
    let workspace = Workspace::load().expect("cargo metadata");
    let mut found = Vec::new();
    let mut used = vec![false; ALLOWED.len()];
    for root in SHOWN {
        let root = workspace.root.join(root);
        assert!(root.exists(), "{} moved: update this list", root.display());
        for file in files(&root) {
            let path = file.strip_prefix(&workspace.root).expect("a file of the workspace");
            let path = path.to_string_lossy().replace('\\', "/");
            if !shown_to_people(&path) {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            for (index, line) in outside_tests(&text)
                .lines()
                .enumerate()
                .filter(|(_, line)| names_a_program(line))
            {
                let allowed = ALLOWED
                    .iter()
                    .position(|one| one.file == path && line.contains(one.text));
                match allowed {
                    Some(one) => used[one] = true,
                    None => found.push(format!("{path}:{}: {}", index + 1, line.trim())),
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "say ChatGPT for Codex and OpenRouter or API keys for OpenCode; only OpenAI's own terms, logs and saved ids keep the program's name, listed in ALLOWED: {found:#?}"
    );
    let unused: Vec<String> = ALLOWED
        .iter()
        .zip(used)
        .filter(|(_, used)| !used)
        .map(|(one, _)| format!("{}: {} ({})", one.file, one.text, one.why))
        .collect();
    assert_eq!(unused.len(), 0, "nothing needs these exceptions any more: {unused:#?}");
}

#[test]
fn a_program_is_found_only_as_a_word_of_its_own() {
    assert!(names_a_program("\"Codex's choice\""));
    assert!(names_a_program("Sign in to Codex again"));
    assert!(!names_a_program("adminCodexOperator"));
    assert!(!names_a_program("'readerOpenCode': on"));
    assert!(!names_a_program("WORDPERCH_CODEX_ARCHIVE"));
    assert!(!names_a_program("<!-- OpenCode for readers -->"));
}

#[test]
fn a_file_is_read_up_to_its_own_tests() {
    let text = "const SHOWN: &str = \"Codex\";\n\n#[cfg(test)]\nmod tests {\n    const SAID: &str = \"OpenCode\";\n}\n";
    assert_eq!(outside_tests(text), "const SHOWN: &str = \"Codex\";\n");
    assert_eq!(outside_tests("\"Codex\""), "\"Codex\"");
}
