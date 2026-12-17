//! Bakes in what `/api/v2/release` and `/release-notes` report, as Gradle's `releaseInfo` task does for Kotlin:
//! the build number from `WORDPERCH_BUILD` (0 for a development build) and Release Please's changelog, if any.

#![allow(clippy::expect_used, reason = "a build script reports a broken build by panicking")]

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-env-changed=WORDPERCH_BUILD");
    let build = std::env::var("WORDPERCH_BUILD").unwrap_or_else(|_| "0".to_owned());
    assert!(
        !build.is_empty() && build.len() <= 9 && build.bytes().all(|b| b.is_ascii_digit()),
        "WORDPERCH_BUILD must be a build number"
    );
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let changelog = Path::new(&manifest).join("../../CHANGELOG.md");
    println!("cargo::rerun-if-changed={}", changelog.display());
    let mut out = format!("/// The build number.\npub(crate) const BUILD: u32 = {build};\n");
    let notes = if changelog.is_file() {
        format!("Some(include_str!({:?}))", changelog.display().to_string())
    } else {
        "None".into()
    };
    let _ = writeln!(
        out,
        "/// Release Please's changelog at build time.\npub(crate) const CHANGELOG: Option<&str> = {notes};"
    );
    let dest = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("release.rs");
    std::fs::write(dest, out).expect("OUT_DIR is writable");
}
