//! Importing a metadata bundle (Kotlin `importEnrichmentBundle` and `parseSafeMetadataBundle`): the ZIP is read
//! entry by entry from its local headers, as `ZipInputStream` reads it, with at most 64 entries and 4 MiB expanded;
//! its `manifest.json` names the edition by its source and text version. Each field's quote is checked against that
//! edition's text before it is merged; a dry run only counts.
//!
//! Only a plainly laid-out ZIP is read here: an entry with a data descriptor, encryption, another compression method,
//! a bad checksum or sizes that don't add up is [`Imported::Forward`], left to Kotlin's reader before anything is
//! written. So is a manifest Rust's JSON reader refuses.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use wordperch_accounts::{Error, Result};
use wordperch_domain::reading::anchor::valid_offsets;

use crate::enrichments::{BUNDLE_FORMAT, Manifest, Portable};
use crate::grants::is_curator;

/// `MetadataImportSummary`. Stored in a receipt as Kotlin writes it, without a `null` `unboundId`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub dry_run: bool,
    pub bundle_sha256: String,
    pub create: i32,
    pub merge: i32,
    pub conflict: i32,
    pub protected: i32,
    pub skipped: i32,
    pub unbound: i32,
    #[serde(default)]
    pub unbound_id: Option<String>,
}

/// The receipt's text: `unboundId` only when there is one.
fn stored(summary: &Summary) -> Result<String> {
    let mut value = serde_json::to_value(summary).map_err(|_| Error::Internal("a summary didn't write"))?;
    if summary.unbound_id.is_none()
        && let Some(map) = value.as_object_mut()
    {
        map.remove("unboundId");
    }
    Ok(value.to_string())
}

/// What an import came to.
#[derive(Debug)]
pub enum Imported {
    Done(Summary),
    /// A bundle only Kotlin's reader reads as it does.
    Forward,
}

const MAX_ENTRIES: usize = 64;
const MAX_EXPANDED: usize = 4 * 1024 * 1024;
const LOCAL: &[u8] = b"PK\x03\x04";

fn invalid() -> Error {
    Error::Failure("invalid_enrichment_import")
}

/// What the walk through a bundle's entries found.
enum Walk {
    /// The last `manifest.json`'s bytes, if any.
    Read(Option<Vec<u8>>),
    /// A ZIP laid out in a way only Kotlin should read.
    Odd,
}

/// A bundle's manifest, read: `Ok(None)` for one Kotlin reads its own way.
fn manifest(zip: &[u8]) -> Result<Option<Manifest>> {
    let Walk::Read(raw) = entries(zip)? else {
        return Ok(None);
    };
    let raw = raw.ok_or_else(invalid)?;
    let text = std::str::from_utf8(&raw).map_err(|_| invalid())?;
    Ok(serde_json::from_str(text).ok())
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// `parseSafeMetadataBundle`'s walk through the entries.
fn entries(zip: &[u8]) -> Result<Walk> {
    let (mut at, mut count, mut expanded, mut manifest) = (0, 0, 0, None);
    while zip.get(at..at + 4) == Some(LOCAL) {
        count += 1;
        if count > MAX_ENTRIES {
            return Err(invalid());
        }
        let Some(head) = zip.get(at..at + 30) else {
            return Ok(Walk::Odd);
        };
        let (flags, method, crc) = (u16_at(head, 6), u16_at(head, 8), u32_at(head, 14));
        let (packed, size) = (u32_at(head, 18) as usize, u32_at(head, 22) as usize);
        let (name_end, data) = (
            at + 30 + u16_at(head, 26),
            at + 30 + u16_at(head, 26) + u16_at(head, 28),
        );
        if flags & 0x9 != 0 || !matches!(method, 0 | 8) || (method == 0 && packed != size) {
            return Ok(Walk::Odd);
        }
        let (Some(name), Some(bytes)) = (zip.get(at + 30..name_end), zip.get(data..data + packed)) else {
            return Ok(Walk::Odd);
        };
        let Ok(name) = std::str::from_utf8(name) else {
            return Ok(Walk::Odd);
        };
        if name.starts_with('/') || name.contains("..") || name.contains('\\') {
            return Err(invalid());
        }
        let content = if method == 0 {
            bytes.to_vec()
        } else {
            match miniz_oxide::inflate::decompress_to_vec_with_limit(bytes, MAX_EXPANDED - expanded + 1) {
                Ok(content) => content,
                Err(e) if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput => return Err(invalid()),
                Err(_) => return Ok(Walk::Odd),
            }
        };
        expanded += content.len();
        if expanded > MAX_EXPANDED {
            return Err(invalid());
        }
        if content.len() != size || crc32fast::hash(&content) != crc {
            return Ok(Walk::Odd);
        }
        if name == "manifest.json" {
            manifest = Some(content);
        }
        at = data + packed;
    }
    Ok(Walk::Read(manifest))
}

/// `importEnrichmentBundle`: the bundle's fields merged into the edition it was made from, as `audience`. With an
/// operation, a real import answers the same summary again for the same bundle; without a matching edition it is
/// kept unbound until one appears.
pub fn import(
    db: &Connection,
    principal: &str,
    zip: &[u8],
    audience: &str,
    dry_run: bool,
    operation: Option<&str>,
    now: i64,
) -> Result<Imported> {
    if !matches!(audience, "private" | "shared") {
        return Err(invalid());
    }
    if audience == "shared" && !is_curator(db, principal)? {
        return Err(Error::Failure("curator_grant_required"));
    }
    let sha = wordperch_crypto::tokens::to_hex(&Sha256::digest(zip));
    if !dry_run {
        let op = operation.ok_or_else(invalid)?;
        let receipt: Option<(String, String)> = db
            .query_row(
                "SELECT bundle_sha256, result_json FROM metadata_import_receipt WHERE principal_id=? AND operation_id=?",
                [principal, op],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((bundle, result)) = receipt {
            if bundle != sha {
                return Err(Error::Failure("operation_reused"));
            }
            return Ok(serde_json::from_str(&result).map_or(Imported::Forward, Imported::Done));
        }
    }
    let Some(manifest) = manifest(zip)? else {
        return Ok(Imported::Forward);
    };
    if manifest.format != BUNDLE_FORMAT {
        return Err(Error::Failure("unsupported_metadata_bundle"));
    }
    let edition: Option<String> = db
        .query_row(
            "SELECT id FROM reading_edition WHERE source_sha256=? AND text_version=? LIMIT 1",
            [&manifest.source_sha256, &manifest.text_version],
            |r| r.get(0),
        )
        .optional()?;
    let summary = match edition {
        None => unbound(db, principal, &manifest, sha, dry_run, now)?,
        Some(edition) => merge(db, principal, &edition, &manifest.fields, (audience, dry_run, sha), now)?,
    };
    if let (false, Some(op)) = (dry_run, operation) {
        db.execute(
            "INSERT INTO metadata_import_receipt(principal_id, operation_id, bundle_sha256, result_json, created_at)
            VALUES(?,?,?,?,?)",
            params![principal, op, summary.bundle_sha256, stored(&summary)?, now],
        )?;
    }
    Ok(Imported::Done(summary))
}

/// A bundle for an edition this server hasn't prepared: kept (unless a dry run) for when it is.
fn unbound(
    db: &Connection,
    principal: &str,
    manifest: &Manifest,
    sha: String,
    dry_run: bool,
    now: i64,
) -> Result<Summary> {
    let unbound_id = if dry_run {
        None
    } else {
        let id = wordperch_accounts::uuid()?;
        let json = serde_json::to_string(manifest).map_err(|_| Error::Internal("a manifest didn't write"))?;
        db.execute(
            "INSERT INTO metadata_unbound_import(id, principal_id, source_sha256, text_version, manifest_json, created_at)
            VALUES(?,?,?,?,?,?)",
            params![id, principal, manifest.source_sha256, manifest.text_version, json, now],
        )?;
        Some(id)
    };
    Ok(Summary {
        dry_run,
        bundle_sha256: sha,
        create: 0,
        merge: 0,
        conflict: 0,
        protected: 0,
        skipped: 0,
        unbound: i32::try_from(manifest.fields.len()).unwrap_or(i32::MAX),
        unbound_id,
    })
}

/// Whether `incoming`'s quote is the edition's text at its offsets.
fn quote_holds(db: &Connection, edition: &str, incoming: &Portable) -> Result<bool> {
    if incoming.quote_href.is_empty() {
        return Ok(true);
    }
    let text: Vec<u16> = wordperch_reading::evidence::evidence_text(db, edition, &incoming.quote_href)?
        .encode_utf16()
        .collect();
    if !valid_offsets(&text, incoming.quote_start, incoming.quote_end) {
        return Ok(false);
    }
    let (Ok(start), Ok(end)) = (
        usize::try_from(incoming.quote_start),
        usize::try_from(incoming.quote_end),
    ) else {
        return Ok(false);
    };
    Ok(text[start..end].iter().copied().eq(incoming.quote.encode_utf16()))
}

/// The fields merged into `edition`: skipped where nothing changed, a candidate over a protected field, created or
/// merged otherwise, and a conflict where the quote isn't the edition's.
fn merge(
    db: &Connection,
    principal: &str,
    edition: &str,
    fields: &[Portable],
    (audience, dry_run, sha): (&str, bool, String),
    now: i64,
) -> Result<Summary> {
    let owner = if audience == "shared" { "" } else { principal };
    let mut summary = Summary {
        dry_run,
        bundle_sha256: sha,
        create: 0,
        merge: 0,
        conflict: 0,
        protected: 0,
        skipped: 0,
        unbound: 0,
        unbound_id: None,
    };
    for incoming in fields {
        if !crate::enrichments::valid_key(&incoming.field_key) {
            return Err(invalid());
        }
        if !quote_holds(db, edition, incoming)? {
            summary.conflict += 1;
            continue;
        }
        let scope = (edition, audience, owner, incoming.field_key.as_str());
        let existing = crate::enrichments::latest(db, scope)?;
        if let Some(e) = &existing
            && e.value_text == incoming.value_text
            && e.quote == incoming.quote
            && e.max_input_href == incoming.max_input_href
            && e.max_input_end_utf16 == incoming.max_input_end_utf16
        {
            summary.skipped += 1;
            continue;
        }
        let guarded = existing.as_ref().is_some_and(|e| e.protected);
        if guarded {
            summary.protected += 1;
        } else if existing.is_none() {
            summary.create += 1;
        } else {
            summary.merge += 1;
        }
        if !dry_run {
            crate::enrichments::publish_imported(db, scope, principal, incoming, !guarded && incoming.protected, now)?;
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip(name: &str, data: &[u8]) -> Vec<u8> {
        wordperch_reading::zip::write(&[(name.to_owned(), data.to_vec())], 0).unwrap()
    }

    #[test]
    fn reads_a_plain_bundle_and_refuses_what_kotlin_refuses() {
        let manifest = br#"{"mode":"filtered","sourceSha256":"s","textVersion":"t","fields":[]}"#;
        let read = super::manifest(&zip("manifest.json", manifest)).unwrap().unwrap();
        assert_eq!(read.format, BUNDLE_FORMAT);
        assert!(matches!(
            super::manifest(&zip("other.json", manifest)),
            Err(Error::Failure(_))
        ));
        assert!(matches!(super::manifest(b"not a zip"), Err(Error::Failure(_))));
        assert!(matches!(
            super::manifest(&zip("../manifest.json", manifest)),
            Err(Error::Failure(_))
        ));
        // A manifest Rust's reader refuses is Kotlin's to answer.
        assert!(super::manifest(&zip("manifest.json", b"{")).unwrap().is_none());
        assert_eq!(
            stored(&Summary {
                dry_run: true,
                bundle_sha256: "x".into(),
                create: 0,
                merge: 0,
                conflict: 0,
                protected: 0,
                skipped: 0,
                unbound: 0,
                unbound_id: None,
            })
            .unwrap(),
            r#"{"dryRun":true,"bundleSha256":"x","create":0,"merge":0,"conflict":0,"protected":0,"skipped":0,"unbound":0}"#
        );
    }
}
