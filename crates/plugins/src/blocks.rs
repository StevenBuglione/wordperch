use serde::{Deserialize, Serialize};
use wordperch_artifacts::sha256;
use wordperch_artifacts::signing;
use wordperch_plugins_api::registry::Failure;
use wordperch_store::rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_store::{Store, StoreError};

use crate::package::Package;
use crate::registry::{Error, Pinned};
use crate::shelf::Blocked;
use crate::signed::{self, Kind, Signed};

pub const WORDPERCH: &str = "wordperch";
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockList {
    format: u32,
    serial: i64,
    #[serde(default)]
    keys: Vec<BlockedKey>,
    #[serde(default)]
    packages: Vec<BlockedPackage>,
    #[serde(default)]
    versions: Vec<BlockedVersion>,
}

impl BlockList {
    fn blocks(&self, key: &str) -> bool {
        self.keys.iter().any(|one| one.id == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockedKey {
    id: String,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockedPackage {
    sha256: String,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockedVersion {
    plugin: String,
    version: String,
    reason: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Subject<'a> {
    pub id: &'a str,
    pub version: &'a str,
    pub sha256: Option<&'a str>,
    pub registry: Option<&'a str>,
    pub key: Option<&'a str>,
}

#[derive(Debug, Clone, Default)]
pub struct Blocks {
    lists: Vec<(String, BlockList)>,
    origins: Vec<(String, String, String, String)>,
}

fn refuse(detail: &str) -> Failure {
    Failure::new("block_list_refused", 422, detail)
}

fn parse(body: &[u8]) -> Result<BlockList, Failure> {
    let list: BlockList = serde_json::from_slice(body).map_err(|_| refuse("The block list isn't readable."))?;
    if list.format != FORMAT || list.serial < 0 {
        return Err(refuse("The block list is in a format this server doesn't know."));
    }
    Ok(list)
}

pub(crate) fn blocked(reason: &str) -> Failure {
    Failure::new("plugin_blocked", 409, reason)
}

#[derive(Clone, Copy)]
struct Signer<'a> {
    key: &'a str,
    pinned: &'a Pinned,
}

impl Signer<'_> {
    fn takes_over(&self, db: &Connection, list: &BlockList, kept: Option<&str>) -> Result<bool, Error> {
        let kept = kept.map(|body| parse(body.as_bytes())).transpose()?;
        if kept.is_some_and(|kept| kept.blocks(self.key)) {
            return Err(refuse("The block list is signed by a key WordPerch has blocked.").into());
        }
        if list.keys.iter().any(|one| self.pinned.outranks(&one.id, self.key)) {
            return Err(refuse("A signing key can't block the one that takes over from it.").into());
        }
        let newest = signed::newest(db, Kind::Blocked, WORDPERCH)?;
        Ok(newest.is_some_and(|newest| {
            self.pinned.outranks(self.key, &newest.key) && (!self.pinned.has(&newest.key) || list.blocks(&newest.key))
        }))
    }
}

pub fn accept(store: &Store, source: &str, body: &[u8], now: i64) -> Result<bool, Error> {
    take(store, source, body, now, None)
}

pub(crate) fn accept_signed(
    store: &Store,
    source: &str,
    body: &[u8],
    now: i64,
    key: &str,
    pinned: &Pinned,
) -> Result<bool, Error> {
    if pinned.has(key) {
        take(store, WORDPERCH, body, now, Some(Signer { key, pinned }))
    } else {
        take(store, source, body, now, None)
    }
}

fn take(store: &Store, source: &str, body: &[u8], now: i64, by: Option<Signer<'_>>) -> Result<bool, Error> {
    let list = parse(body)?;
    let text = String::from_utf8(body.to_vec()).map_err(|_| refuse("The block list isn't readable."))?;
    store.write(|db| {
        let seen: Option<(i64, String)> = db
            .query_row(
                "SELECT serial, body FROM plugin_block_list WHERE source = ?",
                [source],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let kept = seen.as_ref().map(|(_, kept)| kept.as_str());
        let takes_over = by.map_or(Ok(false), |by| by.takes_over(db, &list, kept))?;
        if let Some((serial, kept)) = seen.filter(|_| !takes_over) {
            if list.serial < serial {
                return Err(refuse("The block list is older than the one this server already has.").into());
            }
            if list.serial == serial && kept != text {
                return Err(refuse("The block list changed without a new number.").into());
            }
            if list.serial == serial {
                return Ok(false);
            }
        }
        db.execute(
            "INSERT INTO plugin_block_list(source, serial, body, seen_at) VALUES (?,?,?,?)
             ON CONFLICT(source) DO UPDATE SET serial = excluded.serial, body = excluded.body, seen_at = excluded.seen_at",
            params![source, list.serial, text, now],
        )?;
        signed::forget(db, Kind::Blocked, source)?;
        if let Some(by) = by {
            let taken = Signed {
                serial: list.serial,
                digest: format!("sha256:{}", sha256(body)),
                key: by.key.to_owned(),
            };
            signed::keep(db, Kind::Blocked, source, &taken, now)?;
        }
        Ok(true)
    })
}

pub(crate) fn from_shelf(store: &Store, found: &Blocked, pinned: &Pinned, now: i64) -> Result<bool, Error> {
    let digest = format!("sha256:{}", sha256(&found.body));
    let signed = found
        .signature
        .as_deref()
        .and_then(|bundle| signing::signer(bundle, &digest, &pinned.keys));
    match signed {
        Some(key) => accept_signed(store, WORDPERCH, &found.body, now, &key, pinned),
        None if found.build => accept(store, WORDPERCH, &found.body, now),
        None => Err(refuse("The block list on the shelf isn't signed by WordPerch.").into()),
    }
}

fn read(db: &Connection) -> Result<Blocks, StoreError> {
    let mut statement = db.prepare("SELECT source, body FROM plugin_block_list ORDER BY source")?;
    let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    let mut lists = Vec::new();
    for row in rows {
        let (source, body) = row?;
        let list = parse(body.as_bytes()).map_err(|_| StoreError::Sqlite(rusqlite::Error::InvalidQuery))?;
        lists.push((source, list));
    }
    let mut statement = db.prepare("SELECT plugin_id, sha256, registry_id, key_id FROM plugin_registry_install")?;
    let origins = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(Blocks { lists, origins })
}

impl Blocks {
    pub fn of(store: &Store) -> Result<Self, StoreError> {
        store.read(read)
    }

    fn applying<'a>(&'a self, registry: Option<&'a str>) -> impl Iterator<Item = (&'a str, &'a BlockList)> {
        self.lists
            .iter()
            .map(|(source, list)| (source.as_str(), list))
            .filter(move |(source, _)| *source == WORDPERCH || Some(*source) == registry)
    }

    pub fn key(&self, registry: Option<&str>, key: &str) -> Option<String> {
        self.applying(registry).find_map(|(source, list)| {
            let found = list.keys.iter().find(|one| one.id == key)?;
            Some(said(source, "the key that signed this plugin", &found.reason))
        })
    }

    pub fn why(&self, subject: &Subject<'_>) -> Option<String> {
        if let Some(why) = subject.key.and_then(|key| self.key(subject.registry, key)) {
            return Some(why);
        }
        self.applying(subject.registry).find_map(|(source, list)| {
            let package = list
                .packages
                .iter()
                .find(|one| Some(one.sha256.as_str()) == subject.sha256)
                .map(|one| &one.reason);
            let version = list
                .versions
                .iter()
                .find(|one| one.plugin == subject.id && one.version == subject.version)
                .map(|one| &one.reason);
            Some(said(source, "this version", package.or(version)?))
        })
    }

    pub(crate) fn package(&self, package: &Package) -> Option<String> {
        let id = package.manifest.id.as_str();
        let origin = self
            .origins
            .iter()
            .find(|(plugin, sha256, _, _)| plugin == id && *sha256 == package.sha256);
        self.why(&Subject {
            id,
            version: &package.manifest.version,
            sha256: Some(&package.sha256),
            registry: origin.map(|(_, _, registry, _)| registry.as_str()),
            key: origin.map(|(_, _, _, key)| key.as_str()),
        })
    }
}

fn said(source: &str, what: &str, reason: &str) -> String {
    let who = if source == WORDPERCH {
        "WordPerch"
    } else {
        "The registry it came from"
    };
    format!("{who} blocked {what}: {}", reason.trim())
}
