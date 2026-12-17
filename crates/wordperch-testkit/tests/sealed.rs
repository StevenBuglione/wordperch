//! Every Rust test process runs in a sealed temporary home (#163, #268), as `SealedTestHomeTest` checks for Kotlin.

use wordperch_testkit::seal;

#[test]
fn this_test_runs_in_a_sealed_home() {
    let problems = seal::problems();
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(seal::testing());
    let home = seal::home().expect("a sealed home");
    // A fresh folder of its own, made for this process alone.
    let name = home
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    assert!(name.starts_with("wordperch-test-home-"), "{}", home.display());
}

#[test]
fn a_started_program_gets_no_secret() {
    assert!(seal::scrubbed().iter().all(|(name, _)| !seal::secret(name)));
    assert!(
        seal::secret("ANTHROPIC_API_KEY") && seal::secret("SOME_SERVICE_OAUTH_TOKEN") && seal::secret("CODEX_HOME")
    );
    assert!(!seal::secret("HOME") && !seal::secret("WORDPERCH_TEST"));
}
