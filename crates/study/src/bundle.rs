mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use sha2::{Digest as _, Sha256};
use wordperch_core::reading::anchor::valid_offsets;
use wordperch_store::Sqlite;
use wordperch_store::{Error, Result};
use wordperch_study_api::reading::Reading;

use crate::enrichments::{BUNDLE_FORMAT, Manifest, Portable};
use crate::grants::is_curator;
use wordperch_study_api::bundle::Import;
pub use wordperch_study_api::bundle::Summary;

fn stored(summary: &Summary) -> Result<String> {
    let mut value = serde_json::to_value(summary).map_err(|_| Error::Internal("a summary didn't write"))?;
    if summary.unbound_id.is_none()
        && let Some(map) = value.as_object_mut()
    {
        map.remove("unboundId");
    }
    Ok(value.to_string())
}

const MAX_ENTRIES: usize = 64;
const MAX_EXPANDED: usize = 4 * 1024 * 1024;
const LOCAL: &[u8] = b"PK\x03\x04";

fn invalid() -> Error {
    Error::Failure("invalid_enrichment_import")
}

fn manifest(zip: &[u8]) -> Result<Manifest> {
    let raw = entries(zip).ok().flatten().ok_or_else(invalid)?;
    let text = std::str::from_utf8(&raw).map_err(|_| invalid())?;
    wordperch_core::json::from_str(text).map_err(|_| invalid())
}

fn bytes_at<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at + N)?.try_into().ok()
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    bytes_at(b, at).map(|bytes| usize::from(u16::from_le_bytes(bytes)))
}

fn u32_at(b: &[u8], at: usize) -> Option<u64> {
    bytes_at(b, at).map(|bytes| u64::from(u32::from_le_bytes(bytes)))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    bytes_at(b, at).map(u64::from_le_bytes)
}

const ZIP64_MAGIC: u64 = 0xFFFF_FFFF;
const DESCRIPTOR: u64 = 0x0807_4b50;

struct Header<'a> {
    name: &'a str,
    method: usize,
    descriptor: bool,
    crc: u64,
    packed: u64,
    size: u64,
    data: usize,
}

fn header(zip: &[u8], at: usize) -> std::result::Result<Option<Header<'_>>, ()> {
    let Some(head) = zip.get(at..at + 30).filter(|h| h.starts_with(LOCAL)) else {
        return Ok(None);
    };
    let field16 = |at| u16_at(head, at).ok_or(());
    let field32 = |at| u32_at(head, at).ok_or(());
    let (flags, method) = (field16(6)?, field16(8)?);
    let name_end = at + 30 + field16(26)?;
    let name = std::str::from_utf8(zip.get(at + 30..name_end).ok_or(())?).map_err(|_| ())?;
    let descriptor = flags & 8 != 0;
    if flags & 1 != 0 || (descriptor && method != 8) {
        return Err(());
    }
    let (crc, mut packed, mut size) = (field32(14)?, field32(18)?, field32(22)?);
    let data = name_end + field16(28)?;
    let extra = zip.get(name_end..data).ok_or(())?;
    if !descriptor && (packed == ZIP64_MAGIC || size == ZIP64_MAGIC) {
        let mut off = 0;
        while off + 4 < extra.len() {
            let (Some(tag), Some(length)) = (u16_at(extra, off), u16_at(extra, off + 2)) else {
                break;
            };
            off += 4;
            if off + length > extra.len() {
                break;
            }
            if tag == 1
                && length >= 16
                && let (Some(wide_size), Some(wide_packed)) = (u64_at(extra, off), u64_at(extra, off + 8))
            {
                (size, packed) = (wide_size, wide_packed);
            }
            off += length;
        }
    }
    Ok(Some(Header {
        name,
        method,
        descriptor,
        crc,
        packed,
        size,
        data,
    }))
}

fn inflate(input: &[u8], limit: usize) -> Option<(Vec<u8>, usize)> {
    use miniz_oxide::inflate::stream::{InflateState, inflate};
    use miniz_oxide::{DataFormat, MZFlush, MZStatus};
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let (mut out, mut used) = (Vec::new(), 0);
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let step = inflate(&mut state, input.get(used..)?, &mut chunk, MZFlush::None);
        used += step.bytes_consumed;
        out.extend_from_slice(chunk.get(..step.bytes_written)?);
        if out.len() > limit {
            return None;
        }
        match step.status {
            Ok(MZStatus::StreamEnd) => return Some((out, used)),
            Ok(_) if step.bytes_consumed + step.bytes_written > 0 => {}
            _ => return None,
        }
    }
}

fn content(zip: &[u8], entry: &Header<'_>, limit: usize) -> Option<(Vec<u8>, usize)> {
    match entry.method {
        0 => {
            let end = entry.data.checked_add(usize::try_from(entry.size).ok()?)?;
            let bytes = zip.get(entry.data..end)?;
            let crc = u64::from(crc32fast::hash(bytes));
            (bytes.is_empty() || crc == entry.crc).then(|| (bytes.to_vec(), end))
        }
        8 => {
            let (out, used) = inflate(zip.get(entry.data..)?, limit)?;
            let mut end = entry.data + used;
            let (crc, packed, size) = if entry.descriptor {
                let d = zip.get(end..end + 16)?;
                let signed = u32_at(d, 0)? == DESCRIPTOR;
                let o = if signed { 4 } else { 0 };
                end += if signed { 16 } else { 12 };
                (u32_at(d, o)?, u32_at(d, o + 4)?, u32_at(d, o + 8)?)
            } else {
                (entry.crc, entry.packed, entry.size)
            };
            let right = u64::try_from(out.len()).is_ok_and(|length| length == size)
                && u64::try_from(used).is_ok_and(|length| length == packed)
                && crc == u64::from(crc32fast::hash(&out));
            right.then_some((out, end))
        }
        _ => None,
    }
}

fn entries(zip: &[u8]) -> std::result::Result<Option<Vec<u8>>, ()> {
    let (mut at, mut count, mut expanded, mut manifest) = (0, 0, 0, None);
    while let Some(entry) = header(zip, at)? {
        count += 1;
        let name = entry.name;
        if count > MAX_ENTRIES || name.starts_with('/') || name.contains("..") || name.contains('\\') {
            return Err(());
        }
        let (bytes, next) = content(zip, &entry, MAX_EXPANDED - expanded).ok_or(())?;
        expanded += bytes.len();
        if expanded > MAX_EXPANDED {
            return Err(());
        }
        if name == "manifest.json" {
            manifest = Some(bytes);
        }
        at = next;
    }
    Ok(manifest)
}

pub fn import<R: Reading<Sqlite>>(
    db: &Connection,
    principal: &str,
    zip: &[u8],
    import: Import<'_>,
    now: i64,
) -> Result<Summary> {
    let Import {
        audience,
        dry_run,
        operation,
    } = import;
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
            return wordperch_core::json::from_str(&result).map_err(|_| {
                Error::Unhandled(wordperch_core::thrown::unreadable_json(
                    &result,
                    wordperch_core::thrown::Start::Object,
                ))
            });
        }
    }
    let manifest = manifest(zip)?;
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
        Some(edition) => merge::<R>(db, principal, &edition, &manifest.fields, (audience, dry_run, sha), now)?,
    };
    if let (false, Some(op)) = (dry_run, operation) {
        db.execute(
            "INSERT INTO metadata_import_receipt(principal_id, operation_id, bundle_sha256, result_json, created_at)
            VALUES(?,?,?,?,?)",
            params![principal, op, summary.bundle_sha256, stored(&summary)?, now],
        )?;
    }
    Ok(summary)
}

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
        let id = wordperch_store::uuid()?;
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

fn quote_holds<R: Reading<Sqlite>>(db: &Connection, edition: &str, incoming: &Portable) -> Result<bool> {
    if incoming.quote_href.is_empty() {
        return Ok(true);
    }
    let text: Vec<u16> = R::evidence_text(db, edition, &incoming.quote_href)?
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
    Ok(text
        .get(start..end)
        .is_some_and(|quoted| quoted.iter().copied().eq(incoming.quote.encode_utf16())))
}

fn merge<R: Reading<Sqlite>>(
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
        if !quote_holds::<R>(db, edition, incoming)? {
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
        wordperch_core::zip::write(&[(name.to_owned(), data.to_vec())], 0).unwrap()
    }

    fn entry(flags: u16, method: u16, sums: (u32, u32, u32), name: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = LOCAL.to_vec();
        for half in [20, flags, method, 0, 0] {
            out.extend_from_slice(&half.to_le_bytes());
        }
        for word in [sums.0, sums.1, sums.2] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&u16::try_from(name.len()).unwrap().to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        out
    }

    pub(super) fn walks() -> Vec<(&'static str, Vec<u8>, bool)> {
        let text = br#"{"mode":"filtered","sourceSha256":"s","textVersion":"t","fields":[]}"#;
        let crc = crc32fast::hash(text);
        let len = u32::try_from(text.len()).unwrap();
        let packed = miniz_oxide::deflate::compress_to_vec(text, 6);
        let plen = u32::try_from(packed.len()).unwrap();
        let name = b"manifest.json";
        let mut signed = entry(8, 8, (0, 0, 0), name, &packed);
        for word in [0x0807_4b50, crc, plen, len] {
            signed.extend_from_slice(&word.to_le_bytes());
        }
        let mut unsigned = entry(8, 8, (0, 0, 0), name, &packed);
        for word in [crc, plen, len, 0] {
            unsigned.extend_from_slice(&word.to_le_bytes());
        }
        let mut short = entry(8, 8, (0, 0, 0), name, &packed);
        for word in [crc, plen, len] {
            short.extend_from_slice(&word.to_le_bytes());
        }
        let stored = entry(0, 0, (crc, 0, len), name, text);
        vec![
            ("stored", stored.clone(), true),
            (
                "stored, trailing bytes",
                [stored.clone(), b"PK\x03\x04 too short".to_vec()].concat(),
                true,
            ),
            ("deflated", entry(0, 8, (crc, plen, len), name, &packed), true),
            ("descriptor with signature", signed, true),
            ("descriptor without signature", unsigned, true),
            ("descriptor cut short", short, false),
            (
                "compressed size wrong",
                entry(0, 8, (crc, plen + 1, len), name, &packed),
                false,
            ),
            ("bad checksum", entry(0, 0, (crc ^ 1, len, len), name, text), false),
            ("encrypted", entry(1, 0, (crc, len, len), name, text), false),
            (
                "stored with a descriptor",
                entry(8, 0, (crc, len, len), name, text),
                false,
            ),
            ("another method", entry(0, 12, (crc, len, len), name, text), false),
            (
                "name not UTF-8",
                [entry(0, 0, (0, 0, 0), b"\xff", b""), stored.clone()].concat(),
                false,
            ),
            (
                "stored, data cut short",
                entry(0, 0, (crc, len, len), name, &text[..10]),
                false,
            ),
            (
                "empty stored entry, any checksum",
                [entry(0, 0, (7, 3, 0), b"a", b""), stored].concat(),
                true,
            ),
        ]
    }

    #[test]
    fn walks_a_bundle_as_the_jdk_does() {
        for (case, bundle, read) in walks() {
            assert_eq!(manifest(&bundle).is_ok(), read, "{case}");
        }
    }

    #[test]
    fn reads_a_plain_bundle_and_refuses_the_rest() {
        let manifest = br#"{"mode":"filtered","sourceSha256":"s","textVersion":"t","fields":[]}"#;
        let read = super::manifest(&zip("manifest.json", manifest)).unwrap();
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
        assert!(matches!(
            super::manifest(&zip("manifest.json", b"{")),
            Err(Error::Failure(_))
        ));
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
