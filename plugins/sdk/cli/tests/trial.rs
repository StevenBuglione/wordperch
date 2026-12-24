#![expect(clippy::expect_used, reason = "a helper that can't set up fails its test")]

use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use wordperch_plugin::contract::{Finding, SHIPPED};
use wordperch_plugin_cli::trial::{Cargo, Problem, Ran, explained, run};

const SPEAKS: &str = r#"{"id":"my-voice","name":"Voice","version":"1.0.0","api":2,"apiMinor":1,
    "permissions":["text:read","network:service"],"provides":[{"contract":"reading-aloud","version":1}],
    "service":{"label":"Speech service","paths":["speak"]},
    "data":{"sends":"Text","to":"The service","kept":"Nothing","paidBy":"OWNER","signIn":"OWNER_KEY"}}"#;
const PLAIN: &str = r#"{"id":"my-plugin","name":"Plugin","version":"1.0.0","api":2,"permissions":[]}"#;

struct Pretend {
    folder: PathBuf,
    kind: &'static str,
    tests: Ran,
    build: Ran,
}

impl Cargo for Pretend {
    fn run(&self, folder: &Path, args: &[&str]) -> io::Result<Ran> {
        assert_eq!(folder, self.folder);
        match args.first() {
            Some(&"metadata") => {
                let manifest = self.folder.join("Cargo.toml").canonicalize()?;
                Ok(good(&format!(
                    r#"{{"target_directory":{:?},"packages":[{{"manifest_path":{:?},
                        "targets":[{{"name":"my-voice","crate_types":["{}"]}}]}}]}}"#,
                    self.folder.join("target").display().to_string(),
                    manifest.display().to_string(),
                    self.kind
                )))
            }
            Some(&"test") => Ok(self.tests.clone()),
            _ => Ok(self.build.clone()),
        }
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn good(stdout: &str) -> Ran {
    Ran {
        success: true,
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

fn bad(stdout: &str, stderr: &str) -> Ran {
    Ran {
        success: false,
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

fn plugin(name: &str, manifest: &str, tests: Ran, build: Ran) -> Pretend {
    let folder = env::temp_dir().join(format!("wordperch-trial-{name}-{}", process::id()));
    drop(fs::remove_dir_all(&folder));
    fs::create_dir_all(folder.join("target/wasm32-unknown-unknown/release")).expect("a folder");
    fs::write(folder.join("plugin.json"), manifest).expect("a manifest");
    fs::write(folder.join("Cargo.toml"), "").expect("a manifest");
    Pretend {
        folder,
        kind: "cdylib",
        tests,
        build,
    }
}

fn problems(plugin: &Pretend) -> Vec<Problem> {
    run(&plugin.folder, plugin, &mut |_| {}).expect_err("a problem")
}

fn only(plugin: &Pretend) -> Problem {
    let mut found = problems(plugin);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn a_manifest_the_server_would_refuse_is_explained_before_anything_is_built() {
    let wrong = PLAIN.replace("[]", r#"["everything"]"#).replace("1.0.0", "one");
    let found = problems(&plugin("manifest", &wrong, Ran::default(), Ran::default()));
    let text = explained(&found);
    assert!(text.starts_with("The plugin isn't ready. These things must change:\n\n1. WordPerch would refuse"));
    assert!(
        text.contains("version must be semantic, such as 1.2.0") && text.contains("unknown permission 'everything'")
    );
}

#[test]
fn a_folder_without_a_plugin_says_where_to_run() {
    let empty = plugin("empty", PLAIN, Ran::default(), Ran::default());
    fs::remove_file(empty.folder.join("plugin.json")).expect("removed");
    let found = only(&empty);
    assert!(found.what.starts_with("There is no plugin.json"), "{found}");
    assert!(found.fix.contains("plugin's own folder"), "{found}");
}

#[test]
fn a_broken_contract_is_explained_once_in_plain_words() {
    let finding = Finding::new(
        "reading-aloud",
        "voices() returned no voice",
        "Return at least one voice.",
    );
    let stdout = format!(
        "running 2 tests\ntest tests::reading_aloud_contract::a ... FAILED\ntest tests::reading_aloud_contract::b ... FAILED\n
failures:\n\n---- tests::reading_aloud_contract::a stdout ----\n\nthread 'a' (7) panicked at src/test_host.rs:57:5:\n\n{finding}\n
---- tests::reading_aloud_contract::b stdout ----\n\nthread 'b' (8) panicked at src/test_host.rs:57:5:\n\n{finding}\n\n
failures:\n    tests::reading_aloud_contract::a\n"
    );
    let found = only(&plugin(
        "contract",
        SPEAKS,
        bad(&stdout, "error: test failed"),
        Ran::default(),
    ));
    assert_eq!(
        explained(&[found]),
        "The plugin isn't ready. One thing must change:\n\n\
         1. The reading-aloud contract isn't kept: voices() returned no voice.\n   \
         What to change: Return at least one voice."
    );
}

#[test]
fn a_plugins_own_failing_test_is_named_with_what_it_said() {
    let stdout = "running 1 test\ntest tests::it_adds ... FAILED\n\nfailures:\n\n---- tests::it_adds stdout ----\n
thread 'tests::it_adds' (7) panicked at src/lib.rs:9:9:\nthe sum is wrong\nnote: run with `RUST_BACKTRACE=1`\n\n\nfailures:\n";
    let found = only(&plugin("own", PLAIN, bad(stdout, ""), Ran::default()));
    assert_eq!(found.what, "The plugin's own test `tests::it_adds` fails.");
    assert_eq!(found.detail, "the sum is wrong");
}

#[test]
fn a_contract_nobody_tests_is_explained() {
    let found = only(&plugin(
        "untested",
        SPEAKS,
        good("test tests::other ... ok\n"),
        Ran::default(),
    ));
    assert!(
        found.what.contains("provides reading-aloud, but its tests never run"),
        "{found}"
    );
    assert!(
        found.fix.contains("wordperch_plugin::reading_aloud_contract!(host);"),
        "{found}"
    );
}

#[test]
fn a_build_that_fails_says_why() {
    let refused = |name, stderr: &str| only(&plugin(name, PLAIN, bad("", stderr), Ran::default()));
    let code = refused(
        "code",
        "   Compiling x\nerror[E0425]: cannot find value `y`\n --> src/lib.rs:3:5\n\nerror: more\n",
    );
    assert_eq!(code.what, "The plugin doesn't compile.");
    assert_eq!(code.detail, "error[E0425]: cannot find value `y`\n --> src/lib.rs:3:5");
    let missing = refused("missing", "error: no matching package named `wordperch-plugin` found\n");
    assert!(missing.fix.contains("--sdk"), "{missing}");

    let target = bad(
        "",
        "error[E0463]: can't find crate for `core`\n  = note: the `wasm32-unknown-unknown` target may not be installed\n",
    );
    let found = only(&plugin("target", PLAIN, good("test a ... ok\n"), target));
    assert!(
        found.fix.contains("rustup target add wasm32-unknown-unknown"),
        "{found}"
    );
}

#[test]
fn a_crate_that_is_not_a_component_is_explained() {
    let mut ordinary = plugin("ordinary", PLAIN, good(""), good(""));
    ordinary.kind = "lib";
    assert!(only(&ordinary).fix.contains("crate-type"));
}

#[test]
fn a_package_the_server_would_refuse_is_explained() {
    let built = plugin("package", PLAIN, good("test a ... ok\n"), good(""));
    let module = built.folder.join("target/wasm32-unknown-unknown/release/my_voice.wasm");
    fs::write(module, b"\0asm\x01\0\0\0").expect("a module");
    let found = problems(&built);
    assert!(
        found
            .iter()
            .all(|one| one.what.starts_with("WordPerch would refuse the package: ")),
        "{found:?}"
    );
    assert!(found.iter().any(|one| one.fix.contains("export! macro")), "{found:?}");
    assert!(!built.folder.join("target/wordperch").exists());
}

#[test]
fn the_command_looks_for_the_names_the_macros_make() {
    for one in SHIPPED {
        assert!(one.call.contains(&format!("::{}!(", one.module)), "{one:?}");
    }
    let sources = [
        include_str!("../../library/src/contract.rs"),
        include_str!("../../harness/src/contract.rs"),
        include_str!("../../rust/src/contract/reading_aloud.rs"),
        include_str!("../../harness/src/rehearsal.rs"),
        include_str!("../../rust/src/contract/background_music.rs"),
        include_str!("../../rust/src/contract/backup_storage.rs"),
        include_str!("../../rust/src/contract/facts.rs"),
        include_str!("../../rust/src/contract/reading_assistant.rs"),
    ];
    for (one, source) in SHIPPED.iter().zip(sources) {
        assert!(source.contains(&format!("macro_rules! {}", one.module)), "{one:?}");
    }
}
