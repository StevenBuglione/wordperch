use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wordperch_plugin::manifest;

use crate::package::{MAX_PACKAGE, inspect, sha256};
use crate::release::hex;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const METADATA: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Listing {
    format: u32,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    file: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    format: u32,
    revision: String,
    sdk: String,
    files: BTreeMap<String, String>,
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("a shelf object must be a file".into());
    }
    let mut bytes = Vec::new();
    file.take(u64::try_from(limit)? + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("shelf file too large".into());
    }
    Ok(bytes)
}

fn checked(list: &[u8], blocked: &[u8]) -> Result<Vec<Item>> {
    let listing: Listing = serde_json::from_slice(list)?;
    let blocks: serde_json::Value = serde_json::from_slice(blocked)?;
    let mut ids = BTreeSet::new();
    if listing.format != 1
        || blocks.get("format").and_then(serde_json::Value::as_u64) != Some(1)
        || !(1..=500).contains(&listing.items.len())
    {
        return Err("unsupported or empty shelf".into());
    }
    for item in &listing.items {
        if !manifest::id(&item.id) || !ids.insert(&item.id) || item.file != format!("{}.wasm", item.id) {
            return Err("invalid or duplicate shelf item".into());
        }
    }
    Ok(listing.items)
}

fn validate(package: &[u8], item: &Item) -> Result<()> {
    let inspection = inspect(package, false);
    if !inspection.report.ok() || inspection.manifest.is_none_or(|m| m.id != item.id) {
        return Err(format!("invalid component for {}", item.id).into());
    }
    Ok(())
}

impl Lock {
    fn valid(&self) -> bool {
        self.format == 1
            && self.revision.len() == 40
            && self.revision.bytes().all(|b| b.is_ascii_hexdigit())
            && hex(&self.sdk)
            && self.files.values().all(|hash| hex(hash))
    }

    fn record(&mut self, output: &Path, file: &str, bytes: &[u8]) -> Result<()> {
        let digest = sha256(bytes);
        fs::write(output.join("objects").join(&digest), bytes)?;
        self.files.insert(file.to_owned(), digest);
        Ok(())
    }

    fn object(&self, input: &Path, file: &str, limit: usize) -> Result<Vec<u8>> {
        let digest = self.files.get(file).ok_or("file absent from shelf lock")?;
        let bytes = read(&input.join("objects").join(digest), limit)?;
        if sha256(&bytes) != *digest {
            return Err(format!("changed shelf object for {file}").into());
        }
        Ok(bytes)
    }
}

fn stage<T>(output: &Path, build: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    if output.try_exists()? {
        return Err("choose a new directory for the shelf".into());
    }
    let temporary = output.with_file_name(format!(".wordperch-shelf-{}", std::process::id()));
    fs::create_dir(&temporary)?;
    let result = build(&temporary).and_then(|value| {
        fs::rename(&temporary, output)?;
        Ok(value)
    });
    if result.is_err() {
        drop(fs::remove_dir_all(temporary));
    }
    result
}

pub fn snapshot(input: &Path, revision: &str, sdk: &str, output: &Path) -> Result<String> {
    let mut lock = Lock {
        format: 1,
        revision: revision.to_owned(),
        sdk: sdk.to_owned(),
        files: BTreeMap::new(),
    };
    if !lock.valid() {
        return Err("expected a Git revision and SDK SHA-256".into());
    }
    let listing = read(&input.join("shelf.json"), METADATA)?;
    let blocked = read(&input.join("blocked.json"), METADATA)?;
    let items = checked(&listing, &blocked)?;
    stage(output, |folder| {
        fs::create_dir(folder.join("objects"))?;
        lock.record(folder, "shelf.json", &listing)?;
        lock.record(folder, "blocked.json", &blocked)?;
        for item in items {
            let bytes = read(&input.join(&item.file), MAX_PACKAGE)?;
            validate(&bytes, &item)?;
            lock.record(folder, &item.file, &bytes)?;
        }
        let mut document = serde_json::to_vec_pretty(&lock)?;
        document.push(b'\n');
        fs::write(folder.join("shelf.lock"), &document)?;
        Ok(sha256(&document))
    })
}

pub fn restore(input: &Path, expected: &str, output: &Path) -> Result<()> {
    let bytes = read(&input.join("shelf.lock"), METADATA)?;
    if expected != sha256(&bytes) {
        return Err("incorrect shelf lock digest".into());
    }
    let lock: Lock = serde_json::from_slice(&bytes)?;
    if !lock.valid() {
        return Err("invalid snapshot metadata".into());
    }
    let listing = lock.object(input, "shelf.json", METADATA)?;
    let blocked = lock.object(input, "blocked.json", METADATA)?;
    let items = checked(&listing, &blocked)?;
    if lock.files.len() != items.len() + 2 {
        return Err("unexpected files in shelf".into());
    }
    stage(output, |folder| {
        fs::write(folder.join("shelf.json"), listing)?;
        fs::write(folder.join("blocked.json"), blocked)?;
        for item in items {
            let bytes = lock.object(input, &item.file, MAX_PACKAGE)?;
            validate(&bytes, &item)?;
            fs::write(folder.join(item.file), bytes)?;
        }
        Ok(())
    })
}
