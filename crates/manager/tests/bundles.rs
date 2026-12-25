#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;

use common::{Home, build, signed, unsigned};
use wordperch_manager::bundle::Manifest;
use wordperch_manager_api::{Bundle, Code, Install, Manager as _};

fn refusal(home: &Home, bundle: &Bundle) -> Code {
    let before = held(&home.root());
    let problem = home.manager().update(bundle, &()).unwrap_err();
    assert_eq!(
        held(&home.root()),
        before,
        "a refused bundle changes nothing: {problem:?}"
    );
    assert_eq!(home.running(), 1);
    problem.code
}

fn held(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let quiet = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().contains("sqlite3-"));
        if path.is_dir() {
            found.extend(held(&path));
        } else if !quiet {
            found.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
    found.sort();
    found
}

fn installed() -> Home {
    let home = Home::new();
    home.install(&build(1));
    home
}

fn change_byte(file: &Path, at: u64) {
    let mut bundle = fs::OpenOptions::new().read(true).write(true).open(file).unwrap();
    let mut byte = [0_u8];
    bundle.seek(SeekFrom::Start(at)).unwrap();
    bundle.read_exact(&mut byte).unwrap();
    bundle.seek(SeekFrom::Start(at)).unwrap();
    bundle.write_all(&[byte[0] ^ 1]).unwrap();
}

fn replace(file: &Path, from: &str, to: &str) {
    assert_eq!(from.len(), to.len());
    let mut bytes = fs::read(file).unwrap();
    let at = bytes
        .windows(from.len())
        .position(|part| part == from.as_bytes())
        .unwrap();
    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
    fs::write(file, bytes).unwrap();
}

#[test]
fn the_same_files_make_the_same_bundle() {
    let first = Home::new();
    let second = Home::new();
    let made = fs::read(first.bundle(&build(2))).unwrap();
    let again = second.bundle(&build(2));
    assert!(made == fs::read(again).unwrap());
    let mut archive = tar::Archive::new(made.as_slice());
    for entry in archive.entries().unwrap() {
        let entry = entry.unwrap();
        assert_eq!(entry.header().mtime().unwrap(), 0);
        assert_eq!((entry.header().uid().unwrap(), entry.header().gid().unwrap()), (0, 0));
    }
}

#[test]
fn a_change_anywhere_in_a_signed_bundle_is_refused() {
    let home = installed();
    let whole = home.signed(&build(2));
    let length = fs::metadata(&whole).unwrap().len();
    for at in (0..length - 1024).step_by(13) {
        let file = home.path("changed.tar");
        fs::copy(&whole, &file).unwrap();
        change_byte(&file, at);
        let mut looked = signed(&file);
        looked.dry_run = true;
        match home.manager().update(&looked, &()) {
            Ok(_) => assert!(!matters(&whole, at), "byte {at} was changed and not noticed"),
            Err(problem) => assert!(
                matches!(
                    problem.code,
                    Code::BundleDamaged | Code::BundleSignatureUnknown | Code::BundleUnsigned | Code::BundleTooNew
                ),
                "byte {at}: {problem:?}"
            ),
        }
    }
}

fn matters(file: &Path, at: u64) -> bool {
    let mut archive = tar::Archive::new(fs::File::open(file).unwrap());
    let held = archive.entries_with_seek().unwrap().map(Result::unwrap);
    held.filter(|entry| entry.path_bytes().as_ref() != b"manifest.json.sigstore")
        .any(|entry| (entry.raw_file_position()..entry.raw_file_position() + entry.size()).contains(&at))
}

#[test]
fn a_download_that_stopped_early_is_refused() {
    let home = installed();
    let whole = fs::read(home.signed(&build(2))).unwrap();
    for part in [0, 1, 511, 600, whole.len() / 2, whole.len() - 1500] {
        let file = home.path("short.tar");
        fs::write(&file, &whole[..part]).unwrap();
        assert_eq!(refusal(&home, &signed(&file)), Code::BundleDamaged, "{part} bytes");
    }
    assert_eq!(refusal(&home, &signed(&home.path("missing.tar"))), Code::BundleMissing);
    assert_eq!(refusal(&home, &signed(home.folder.path())), Code::BundleMissing);
}

#[test]
fn only_a_trusted_key_signs_a_bundle() {
    let home = installed();
    let other = Home::new();
    let stranger = other.signed(&build(2));
    assert_eq!(refusal(&home, &signed(&stranger)), Code::BundleSignatureUnknown);
    assert_eq!(
        refusal(&home, &unsigned(&stranger)),
        Code::BundleSignatureUnknown,
        "--unsigned never accepts a wrong signature"
    );
    let bare = home.bundle(&build(2));
    assert_eq!(refusal(&home, &signed(&bare)), Code::BundleUnsigned);
}

#[test]
fn a_signed_bundle_installs_without_a_flag_and_an_unsigned_one_says_so() {
    let home = Home::new();
    let request = Install {
        bundle: signed(&home.signed(&build(1))),
        port: None,
        key: Some(home.key()),
        start: true,
    };
    home.manager().install(&request, &()).unwrap();
    assert!(!home.manager().status().unwrap().release.unwrap().local_build);
    home.manager().update(&unsigned(&home.bundle(&build(2))), &()).unwrap();
    let status = home.manager().status().unwrap();
    assert!(status.release.unwrap().local_build);
    assert!(status.notes.iter().any(|note| note.message.contains("local build")));
}

#[test]
fn a_bundle_for_another_computer_or_format_is_refused() {
    let home = installed();
    let file = home.bundle(&build(2));
    let here = format!("\"processor\": \"{}\"", std::env::consts::ARCH);
    let there = format!("\"processor\": \"{}\"", "z".repeat(std::env::consts::ARCH.len()));
    replace(&file, &here, &there);
    assert_eq!(refusal(&home, &unsigned(&file)), Code::BundleForAnotherComputer);
    let file = home.bundle(&build(2));
    replace(&file, "\"format\": 1", "\"format\": 9");
    assert_eq!(refusal(&home, &unsigned(&file)), Code::BundleTooNew);
}

#[test]
fn an_older_bundle_is_refused_and_the_same_one_changes_nothing() {
    let home = installed();
    assert_eq!(refusal(&home, &unsigned(&home.bundle(&build(0)))), Code::BundleOlder);
    let same = home.manager().update(&unsigned(&home.bundle(&build(1))), &()).unwrap();
    assert_eq!(same.outcome, wordperch_manager_api::Outcome::AlreadyCurrent);
}

#[test]
fn a_bundle_that_cannot_open_the_data_is_refused() {
    let home = Home::new();
    home.install(&build(1).upgrading());
    assert_eq!(
        refusal(&home, &unsigned(&home.bundle(&build(2)))),
        Code::BundleCantOpenData
    );
}

#[test]
fn too_little_space_is_refused_before_anything_changes() {
    let home = installed();
    home.has_space(1024);
    assert_eq!(refusal(&home, &unsigned(&home.bundle(&build(2)))), Code::DiskSpace);
}

#[test]
fn a_manifest_that_reaches_outside_is_refused() {
    let home = Home::new();
    let file = home.bundle(&build(2));
    let mut text = Vec::new();
    for entry in tar::Archive::new(fs::File::open(&file).unwrap()).entries().unwrap() {
        let mut entry = entry.unwrap();
        if entry.path_bytes().as_ref() == b"manifest.json" {
            entry.read_to_end(&mut text).unwrap();
        }
    }
    let manifest = Manifest::parse(&text).unwrap();
    for path in ["../../.bashrc", "/etc/passwd", "web/../../x", "web/index.html"] {
        let mut changed = manifest.clone();
        changed.files[0].path = path.to_owned();
        let text = serde_json::to_vec(&changed).unwrap();
        assert_eq!(Manifest::parse(&text).unwrap_err().code, Code::BundleDamaged, "{path}");
    }
}

#[test]
fn a_link_hidden_among_the_files_is_refused() {
    let home = installed();
    let file = home.path("linked.tar");
    let mut out = tar::Builder::new(fs::File::create(&file).unwrap());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    out.append_link(&mut header, "wordperch", "/etc/passwd").unwrap();
    out.into_inner().unwrap();
    assert_eq!(refusal(&home, &unsigned(&file)), Code::BundleDamaged);
}
