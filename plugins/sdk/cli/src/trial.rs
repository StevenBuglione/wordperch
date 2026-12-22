use std::path::{Path, PathBuf};
use std::{fmt, fs};

use serde_json::Value;
use wordperch_plugin::contract::SHIPPED;
use wordperch_plugin::manifest::{self, Manifest};

use crate::package::{inspect, pack};

mod cargo;
mod output;

pub use cargo::{Cargo, Installed, Ran};

const TARGET: &str = "wasm32-unknown-unknown";
const LONGEST_DETAIL: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub what: String,
    pub fix: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub package: PathBuf,
    pub bytes: usize,
    pub advice: Vec<String>,
}

struct Crate {
    target: PathBuf,
    module: String,
}

impl Problem {
    pub fn new(what: impl Into<String>, fix: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            fix: fix.into(),
            detail: String::new(),
        }
    }

    fn with_detail(mut self, detail: &str) -> Self {
        self.detail = detail.lines().take(LONGEST_DETAIL).collect::<Vec<_>>().join("\n");
        self
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n   What to change: {}", self.what, self.fix)?;
        for line in self.detail.lines() {
            write!(f, "\n   | {line}")?;
        }
        Ok(())
    }
}

pub fn explained(problems: &[Problem]) -> String {
    let things = if problems.len() == 1 {
        "One thing"
    } else {
        "These things"
    };
    let list = problems
        .iter()
        .enumerate()
        .map(|(index, problem)| format!("\n\n{}. {problem}", index + 1));
    format!(
        "The plugin isn't ready. {things} must change:{}",
        list.collect::<String>()
    )
}

fn read_manifest(folder: &Path) -> Result<(String, Manifest), Vec<Problem>> {
    let path = folder.join("plugin.json");
    let json = fs::read_to_string(&path).map_err(|error| {
        vec![Problem::new(
            format!("There is no plugin.json to read in {}: {error}.", folder.display()),
            "Run this in the plugin's own folder. `wordperch-plugin new` makes one.",
        )]
    })?;
    let (manifest, report) = manifest::check(&json);
    match manifest.filter(|_| report.ok()) {
        Some(manifest) => Ok((json, manifest)),
        None => Err(report
            .problems
            .iter()
            .map(|problem| {
                Problem::new(
                    format!("WordPerch would refuse plugin.json: {problem}."),
                    "Correct plugin.json.",
                )
            })
            .collect()),
    }
}

fn ran(cargo: &dyn Cargo, folder: &Path, args: &[&str]) -> Result<Ran, Vec<Problem>> {
    cargo.run(folder, args).map_err(|error| {
        vec![Problem::new(
            format!("Cargo didn't start: {error}."),
            "Install Rust from https://rustup.rs, then run this again.",
        )]
    })
}

fn describe(cargo: &dyn Cargo, folder: &Path) -> Result<Crate, Vec<Problem>> {
    let answer = ran(cargo, folder, &["metadata", "--no-deps", "--format-version", "1"])?;
    if !answer.success {
        let problem = Problem::new(
            "Cargo can't read the plugin's Cargo.toml.",
            "Correct what Cargo names below.",
        );
        return Err(vec![problem.with_detail(&output::first_error(&answer.stderr))]);
    }
    let found: Value = serde_json::from_str(&answer.stdout).unwrap_or_default();
    let list = |value: &Value, key: &str| value.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let here = folder.join("Cargo.toml").canonicalize().unwrap_or_default();
    let packages = list(&found, "packages");
    let own = packages
        .iter()
        .find(|one| Path::new(&text(one, "manifest_path")) == here);
    let targets = own.map_or_else(Vec::new, |own| list(own, "targets"));
    let module = targets
        .iter()
        .find(|target| list(target, "crate_types").iter().any(|kind| kind == "cdylib"));
    let module = module.ok_or_else(|| {
        vec![Problem::new(
            "The crate doesn't build a WebAssembly module.",
            "Add `[lib]` with `crate-type = [\"cdylib\"]` to Cargo.toml.",
        )]
    })?;
    Ok(Crate {
        target: PathBuf::from(text(&found, "target_directory")),
        module: text(module, "name").replace('-', "_"),
    })
}

fn untested(manifest: &Manifest, names: &[String]) -> Vec<Problem> {
    let provided = manifest.provides.iter().map(|one| one.contract.as_str());
    let shipped = provided.filter_map(|contract| SHIPPED.iter().find(|one| one.contract == contract));
    shipped
        .filter(|one| !names.iter().any(|name| name.contains(&format!("{}::", one.module))))
        .map(|one| {
            Problem::new(
                format!(
                    "plugin.json says the plugin provides {}, but its tests never run that contract's tests.",
                    one.contract
                ),
                format!(
                    "Add `{}` to the tests in src/lib.rs. The template `wordperch-plugin new {} <name>` makes shows how.",
                    one.call, one.contract
                ),
            )
        })
        .collect()
}

fn run_tests(cargo: &dyn Cargo, folder: &Path, manifest: &Manifest) -> Result<String, Vec<Problem>> {
    let answer = ran(cargo, folder, &["test", "--no-fail-fast"])?;
    let tests = output::tests(&answer.stdout);
    if !answer.success {
        if tests.passed.is_empty() && tests.failed.is_empty() {
            return Err(vec![output::build_problem(&answer.stderr)]);
        }
        let mut problems = output::failures(&tests);
        if problems.is_empty() {
            let stopped = Problem::new(
                "The tests stopped before they finished.",
                "Look for endless recursion, or code that ends the process.",
            );
            problems.push(stopped.with_detail(&output::first_error(&answer.stderr)));
        }
        return Err(problems);
    }
    let missing = untested(manifest, &tests.passed);
    if !missing.is_empty() {
        return Err(missing);
    }
    let checked = SHIPPED.iter().filter(|one| {
        let module = format!("{}::", one.module);
        tests.passed.iter().any(|name| name.contains(&module))
    });
    let contracts: Vec<&str> = checked.map(|one| one.contract).collect();
    let with = if contracts.is_empty() {
        String::new()
    } else {
        format!(", with the contract tests for {}", contracts.join(" and "))
    };
    Ok(format!("{} tests pass{with}", tests.passed.len()))
}

fn package_fix(problem: &str) -> &'static str {
    if problem.starts_with("plugin.json") {
        "Correct plugin.json."
    } else if problem.contains("A library component cannot import") || problem.contains("library-provider export") {
        "Build a library plugin on the wordperch-plugin-library crate, and call its export! macro in src/lib.rs."
    } else if problem.contains("harness") {
        "Build a harness plugin on the wordperch-harness crate, and call its translator! macro in src/lib.rs."
    } else if problem.contains("doesn't export") {
        "Call the SDK's export! macro with your plugin's type in src/lib.rs. A library plugin also needs the \
         \"library:provide\" permission."
    } else if problem.contains("imports") {
        "Remove the code or the crate that needs files, the network, clocks or threads. Use the SDK's calls instead."
    } else {
        "Make a new plugin with `wordperch-plugin new` and compare its Cargo.toml with yours."
    }
}

fn package(
    cargo: &dyn Cargo,
    folder: &Path,
    json: &str,
    manifest: &Manifest,
    built: &Crate,
) -> Result<Ready, Vec<Problem>> {
    let answer = ran(cargo, folder, &["build", "--lib", "--release", "--target", TARGET])?;
    if !answer.success {
        return Err(vec![output::build_problem(&answer.stderr)]);
    }
    let write_failed = |path: &Path, error: &std::io::Error| {
        vec![Problem::new(
            format!("{}: {error}.", path.display()),
            "Check that the folder can be read and written, then run this again.",
        )]
    };
    let module = built
        .target
        .join(TARGET)
        .join("release")
        .join(format!("{}.wasm", built.module));
    let wasm = fs::read(&module).map_err(|error| write_failed(&module, &error))?;
    let packed = pack(&wasm, json, false).map_err(|problems| {
        let explain = |problem: &String| {
            Problem::new(
                format!("WordPerch would refuse the package: {problem}"),
                package_fix(problem),
            )
        };
        problems.iter().map(explain).collect::<Vec<_>>()
    })?;
    let out = built.target.join("wordperch");
    let path = out.join(format!("{}.wasm", manifest.id));
    fs::create_dir_all(&out)
        .and_then(|()| fs::write(&path, &packed))
        .map_err(|error| write_failed(&path, &error))?;
    Ok(Ready {
        package: path,
        bytes: packed.len(),
        advice: inspect(&packed, false).report.advice,
    })
}

pub fn run(folder: &Path, cargo: &dyn Cargo, say: &mut dyn FnMut(&str)) -> Result<Ready, Vec<Problem>> {
    let (json, manifest) = read_manifest(folder)?;
    say("ok: plugin.json");
    let built = describe(cargo, folder)?;
    let tests = run_tests(cargo, folder, &manifest)?;
    say(&format!("ok: {tests}"));
    let ready = package(cargo, folder, &json, &manifest, &built)?;
    say(&format!("ok: the package, {} bytes", ready.bytes));
    Ok(ready)
}
