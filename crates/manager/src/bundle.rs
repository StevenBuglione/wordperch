mod manifest;
mod pack;
mod unpack;

use std::fs::File;
use std::io::{self, Read, Seek as _, SeekFrom};
use std::path::Path;

use sha2::{Digest as _, Sha256};
use wordperch_artifacts::signing::{self, Keys};
use wordperch_manager_api::{Code, Problem, Trust};

pub use manifest::{Database, Listed, Manifest, Packed};
pub(crate) use manifest::{is_news, order};
pub use pack::{Contents, pack, sign};

pub const FORMAT: u32 = 1;
pub const MANAGER: &str = "wordperch";
pub const MANIFEST: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.json.sigstore";
pub const FILES: &str = "files.tar.zst";
const MAX_MANIFEST: u64 = 8 * 1024 * 1024;
const MAX_SIGNATURE: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy)]
struct Span {
    start: u64,
    bytes: u64,
}

#[derive(Debug)]
pub struct Bundle {
    file: File,
    manager: Span,
    files: Span,
    pub manifest: Manifest,
    pub manifest_text: Vec<u8>,
    pub signature: Option<Vec<u8>>,
    pub signed_by: Option<String>,
}

pub fn database_versions() -> Vec<u64> {
    let numbers = wordperch_store::migrations().iter();
    let mut versions: Vec<u64> = numbers
        .filter_map(|migration| migration.version.as_str().split('.').next()?.parse().ok())
        .collect();
    versions.sort_unstable();
    versions
}

pub(crate) fn damaged(why: &str) -> Problem {
    Problem::new(
        Code::BundleDamaged,
        format!("This isn't a whole WordPerch bundle: {why}."),
    )
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    wordperch_crypto::tokens::to_hex(bytes)
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn digest(mut reader: impl Read) -> io::Result<(String, u64)> {
    let mut sha = Sha256::new();
    let mut buffer = vec![0_u8; 128 * 1024];
    let mut total = 0_u64;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok((hex(&sha.finalize()), total));
        }
        sha.update(buffer.get(..count).unwrap_or_default());
        total = total.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
    }
}

impl Bundle {
    pub fn open(path: &Path, keys: &Keys, trust: Trust) -> Result<Self, Problem> {
        let mut file = open_file(path)?;
        let length = file.metadata().map_err(|error| missing(path, &error))?.len();
        let entries = entries(&mut file, length)?;
        let [(MANAGER, manager), (MANIFEST, manifest), rest @ ..] = entries.as_slice() else {
            return Err(damaged("it doesn't start with the manager and the manifest"));
        };
        let (signature, files) = match rest {
            [(FILES, files)] => (None, files),
            [(SIGNATURE, signature), (FILES, files)] => (Some(signature), files),
            _ => return Err(damaged("its files are missing")),
        };
        let manifest_text = read(&mut file, *manifest, MAX_MANIFEST)?;
        let signature = signature
            .map(|span| read(&mut file, *span, MAX_SIGNATURE))
            .transpose()?;
        let signed_by = check_signature(&manifest_text, signature.as_deref(), keys, trust)?;
        let manifest = Manifest::parse(&manifest_text)?;
        Ok(Self {
            file,
            manager: *manager,
            files: *files,
            manifest,
            manifest_text,
            signature,
            signed_by,
        })
    }

    pub fn check_contents(&mut self) -> Result<(), Problem> {
        for (what, span, packed) in [
            ("the manager", self.manager, &self.manifest.manager),
            ("its files", self.files, &self.manifest.files_archive),
        ] {
            let wrong = || damaged(&format!("{what} don't match the manifest"));
            if span.bytes != packed.bytes {
                return Err(wrong());
            }
            self.file.seek(SeekFrom::Start(span.start)).map_err(|_| wrong())?;
            let (sha256, bytes) = digest((&self.file).take(span.bytes)).map_err(|_| wrong())?;
            if bytes != packed.bytes || sha256 != packed.sha256 {
                return Err(wrong());
            }
        }
        Ok(())
    }

    pub fn is_local(&self) -> bool {
        self.signed_by.is_none()
    }
}

fn missing(path: &Path, error: &io::Error) -> Problem {
    Problem::new(
        Code::BundleMissing,
        format!("Can't read the bundle at {}: {error}.", path.display()),
    )
}

fn open_file(path: &Path) -> Result<File, Problem> {
    let file = File::open(path).map_err(|error| missing(path, &error))?;
    let found = file.metadata().map_err(|error| missing(path, &error))?;
    if found.is_file() {
        Ok(file)
    } else {
        Err(missing(path, &io::Error::other("it isn't a file")))
    }
}

fn entries(file: &mut File, length: u64) -> Result<Vec<(&'static str, Span)>, Problem> {
    let unreadable = |_| damaged("it isn't a complete tar file");
    file.seek(SeekFrom::Start(0)).map_err(unreadable)?;
    let mut archive = tar::Archive::new(&*file);
    let mut found = Vec::new();
    for entry in archive.entries_with_seek().map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = [MANAGER, MANIFEST, SIGNATURE, FILES]
            .into_iter()
            .find(|name| entry.path_bytes().as_ref() == name.as_bytes())
            .ok_or_else(|| damaged("it holds something else as well"))?;
        let span = Span {
            start: entry.raw_file_position(),
            bytes: entry.size(),
        };
        let whole = span.start.checked_add(span.bytes).is_some_and(|end| end <= length);
        if !entry.header().entry_type().is_file() || !whole {
            return Err(damaged("it stops too early"));
        }
        found.push((name, span));
        if found.len() > 4 {
            return Err(damaged("it holds something twice"));
        }
    }
    Ok(found)
}

fn read(file: &mut File, span: Span, limit: u64) -> Result<Vec<u8>, Problem> {
    let unreadable = |_| damaged("a part of it can't be read");
    if span.bytes > limit {
        return Err(damaged("its manifest is too large"));
    }
    file.seek(SeekFrom::Start(span.start)).map_err(unreadable)?;
    let mut bytes = Vec::new();
    file.take(span.bytes).read_to_end(&mut bytes).map_err(unreadable)?;
    Ok(bytes)
}

fn check_signature(
    manifest: &[u8],
    signature: Option<&[u8]>,
    keys: &Keys,
    trust: Trust,
) -> Result<Option<String>, Problem> {
    match (signature, trust) {
        (Some(signature), _) => signing::signer(signature, &format!("sha256:{}", sha256(manifest)), keys)
            .map(Some)
            .ok_or_else(|| {
                Problem::new(
                    Code::BundleSignatureUnknown,
                    "The bundle's signature isn't from a key this installation trusts.",
                )
            }),
        (None, Trust::Unsigned) => Ok(None),
        (None, Trust::Signed) => Err(Problem::new(Code::BundleUnsigned, "This bundle isn't signed.")),
    }
}
