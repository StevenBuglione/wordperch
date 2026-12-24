use std::path::{Path, PathBuf};

use wordperch_content::cover::{Checked, Owner, Verdict, borrowed, check_file};
use wordperch_content::helper::{Helper, HelperError, Limits};

fn check(path: PathBuf) -> Result<Option<Checked>, HelperError> {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default());
    check_file(&helper, path)
}

fn repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn pictures(folder: &str) -> std::io::Result<Vec<(String, PathBuf)>> {
    let entries = std::fs::read_dir(repository(folder))?.collect::<Result<Vec<_>, _>>()?;
    let mut found: Vec<(String, PathBuf)> = entries
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "png" || kind == "jpg"))
        .map(|path| {
            (
                path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                path,
            )
        })
        .collect();
    found.sort();
    Ok(found)
}

const REPLACED: [Verdict; 2] = [Verdict::PrintedPage, Verdict::Blank];

#[test]
fn sample_covers_stay_and_sample_pages_are_found() {
    let samples = pictures("tests/fixtures/covers").expect("the samples");
    let mut wrong = Vec::new();
    for (name, path) in &samples {
        let verdict = check(path.clone()).expect("an answer").expect("a picture").verdict;
        if REPLACED.contains(&verdict) == name.starts_with("stays-") {
            wrong.push(format!("{name}: {verdict:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {}: {wrong:#?}", wrong.len(), samples.len());
    let pages = samples.iter().filter(|(name, _)| name.starts_with("page-")).count();
    assert!(pages > 0 && pages < samples.len(), "{pages} of {}", samples.len());
}

#[test]
fn public_domain_covers_stay_and_belong_to_their_own_books() {
    let covers = pictures("apps/flutter/assets/welcome").expect("the covers");
    let checked: Vec<(String, Checked)> = covers
        .into_iter()
        .map(|(name, path)| (name, check(path).expect("an answer").expect("a picture")))
        .collect();
    assert!(checked.len() > 10);
    for (name, cover) in &checked {
        assert!(!REPLACED.contains(&cover.verdict), "{name}: {:?}", cover.verdict);
    }
    let owners: Vec<Owner<'_>> = checked
        .iter()
        .map(|(name, cover)| Owner {
            print: &cover.print,
            author: name,
            series: None,
        })
        .collect();
    assert!(!borrowed(&owners).contains(&true));
}

#[test]
fn a_file_that_is_no_picture_has_no_answer() {
    assert_eq!(
        check(repository("tests/fixtures/ebooks/orchard.epub")).expect("an answer"),
        None
    );
    assert_eq!(
        check(repository("tests/fixtures/ebooks/missing.png")).expect("an answer"),
        None
    );
}
