use std::collections::BTreeMap;

use wordperch_plugin::contract::Finding;

use super::Problem;

#[derive(Debug, Default)]
pub(super) struct Tests {
    pub(super) passed: Vec<String>,
    pub(super) failed: Vec<String>,
    said: BTreeMap<String, String>,
}

pub(super) fn tests(stdout: &str) -> Tests {
    let mut found = Tests::default();
    let mut speaking: Option<String> = None;
    for line in stdout.lines() {
        let result = line.strip_prefix("test ").and_then(|rest| rest.rsplit_once(" ... "));
        let opens = line
            .strip_prefix("---- ")
            .and_then(|rest| rest.strip_suffix(" stdout ----"));
        if let Some(name) = opens {
            speaking = Some(name.to_owned());
        } else if line == "failures:" || line.starts_with("test result:") {
            speaking = None;
        } else if let Some(name) = &speaking {
            let said = found.said.entry(name.clone()).or_default();
            said.push_str(line);
            said.push('\n');
        } else if let Some((name, result)) = result {
            if result == "ok" {
                found.passed.push(name.to_owned());
            } else if result == "FAILED" {
                found.failed.push(name.to_owned());
            }
        }
    }
    found
}

fn message(said: &str) -> String {
    let after = said
        .lines()
        .skip_while(|line| !line.contains(" panicked at "))
        .skip(1)
        .take_while(|line| !line.starts_with("note: "));
    after.collect::<Vec<_>>().join("\n").trim().to_owned()
}

pub(super) fn failures(tests: &Tests) -> Vec<Problem> {
    let mut problems: Vec<Problem> = Vec::new();
    for name in &tests.failed {
        let said = tests.said.get(name).map_or("", String::as_str);
        let findings = Finding::all_in(said);
        if findings.is_empty() {
            let own = Problem::new(
                format!("The plugin's own test `{name}` fails."),
                "Correct the plugin, or the test if it expects the wrong thing. This is what the test said:",
            );
            problems.push(own.with_detail(&message(said)));
        }
        for finding in findings {
            let problem = Problem::new(
                format!("The {} contract isn't kept: {}.", finding.contract, finding.problem),
                finding.fix,
            );
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
    }
    problems
}

pub(super) fn first_error(stderr: &str) -> String {
    let from = stderr.lines().skip_while(|line| !line.starts_with("error"));
    let block: Vec<&str> = from.take_while(|line| !line.trim().is_empty()).collect();
    if block.is_empty() {
        stderr.trim().to_owned()
    } else {
        block.join("\n")
    }
}

pub(super) fn build_problem(stderr: &str) -> Problem {
    let has = |words: &[&str]| words.iter().any(|word| stderr.contains(word));
    if has(&[
        "target may not be installed",
        "can't find crate for `core`",
        "can't find crate for `std`",
    ]) {
        return Problem::new(
            "Rust on this computer can't build WebAssembly yet.",
            "Run `rustup target add wasm32-unknown-unknown`, then run this again.",
        );
    }
    let problem = if stderr.contains("linker `") && stderr.contains("not found") {
        Problem::new(
            "Rust can't find the linker it needs.",
            "Install Rust with rustup, which brings its own WebAssembly linker, or install LLD.",
        )
    } else if has(&[
        "no matching package",
        "failed to select a version",
        "failed to download",
        "failed to get `",
    ]) {
        Problem::new(
            "Cargo can't get a crate the plugin needs.",
            "Check your connection and the names and versions in Cargo.toml. If the WordPerch SDK isn't on crates.io yet, \
             make the plugin with `--sdk` and the folder or git address that holds it.",
        )
    } else {
        Problem::new("The plugin doesn't compile.", "Correct the first error Rust found:")
    };
    problem.with_detail(&first_error(stderr))
}
