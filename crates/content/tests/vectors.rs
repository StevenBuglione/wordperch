#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::print_stderr
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_content::blocks::hex;

#[path = "vectors/books.rs"]
mod books;
#[path = "vectors/comic.rs"]
mod comic;
#[path = "vectors/ebooks.rs"]
mod ebooks;
#[path = "vectors/fonts.rs"]
mod fonts;
#[path = "vectors/java.rs"]
mod java;
#[path = "vectors/pdf.rs"]
mod pdf;
#[path = "vectors/zip.rs"]
mod zip;

use books::epub_answer;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/formats")
}

fn fixture(name: &str) -> Value {
    let path = root().join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}"))
}

fn opt_str(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> usize {
        ((self.next() >> 1) % n) as usize
    }
}

fn digest(lines: impl Iterator<Item = String>) -> (usize, String) {
    let mut sha = Sha256::new();
    let mut count = 0;
    for line in lines {
        sha.update(line.as_bytes());
        sha.update(b"\n");
        count += 1;
    }
    (count, hex(&sha.finalize()))
}

fn check_sweep(sweep: &Value, lines: impl Iterator<Item = String>) {
    let (count, sha) = digest(lines);
    let name = str_of(&sweep["name"]);
    assert_eq!(count as u64, sweep["count"].as_u64().unwrap(), "{name}");
    assert_eq!(
        sha,
        str_of(&sweep["sha256"]),
        "{name}: the Rust output differs from JDK 17's"
    );
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
fn ranges(value: &Value) -> BTreeSet<u32> {
    value
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r[0].as_u64().unwrap() as u32..=r[1].as_u64().unwrap() as u32)
        .collect()
}

fn every_code_point(name: &str, expected: &BTreeSet<u32>, test: impl Fn(u32) -> bool) {
    let wrong: Vec<String> = (0..=0x10_FFFF)
        .filter(|&cp| test(cp) != expected.contains(&cp))
        .map(|cp| format!("U+{cp:04X}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{name} differs from JDK 17 at {} code points: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
}
fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
fn book_vectors() -> Vec<(String, Value)> {
    let mut found = Vec::new();
    let mut pending = vec![root().join("books")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push((
                    path.display().to_string(),
                    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap(),
                ));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(found.len() > 20, "expected a vector for every fixture book");
    found
}
fn book_input(book: &Value) -> PathBuf {
    let input = str_of(&book["input"]);
    match input.strip_prefix("corpus/") {
        Some(_) => root().join(input),
        None => root().join("..").join(input),
    }
}
fn first_difference(path: &str, got: &Value, expected: &Value) -> Option<String> {
    match (got, expected) {
        (Value::Object(a), Value::Object(b)) => b
            .keys()
            .chain(a.keys())
            .find_map(|k| first_difference(&format!("{path}.{k}"), a.get(k).unwrap_or(&Value::Null), &b[k])),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let all: Vec<String> = a
                .iter()
                .zip(b)
                .enumerate()
                .filter_map(|(i, (x, y))| first_difference(&format!("{path}[{i}]"), x, y))
                .take(10)
                .collect();
            (!all.is_empty()).then(|| all.join("\n"))
        }
        (Value::String(a), Value::String(b)) if a != b => {
            let at = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
            let around = |s: &str| s.chars().skip(at.saturating_sub(30)).take(80).collect::<String>();
            Some(format!(
                "{path} at char {at}:\n  got:      {:?}\n  expected: {:?}",
                around(a),
                around(b)
            ))
        }
        _ if got != expected => {
            let short = |v: &Value| v.to_string().chars().take(300).collect::<String>();
            Some(format!(
                "{path}:\n  got:      {}\n  expected: {}",
                short(got),
                short(expected)
            ))
        }
        _ => None,
    }
}
