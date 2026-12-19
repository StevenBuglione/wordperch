use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{MISSING, allowing, curator, id, op, permissions_page};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;
use crate::suite::{Context, refused};

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let offset = u32::try_from(out.len()).unwrap_or(0);
        let (size, crc) = (u32::try_from(data.len()).unwrap_or(0), crc32(data));
        let name_len = u16::try_from(name.len()).unwrap_or(0);
        let mut common = Vec::new();
        common.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
        common.extend_from_slice(&crc.to_le_bytes());
        common.extend_from_slice(&size.to_le_bytes());
        common.extend_from_slice(&size.to_le_bytes());
        common.extend_from_slice(&name_len.to_le_bytes());
        common.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02\x14\x00");
        central.extend_from_slice(&common);
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let (start, length) = (
        u32::try_from(out.len()).unwrap_or(0),
        u32::try_from(central.len()).unwrap_or(0),
    );
    let count = u16::try_from(entries.len()).unwrap_or(0);
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06\x00\x00\x00\x00");
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn import(cx: &Context<'_>, query: &str, bundle: &[u8], key: Option<&str>) -> anyhow::Result<Reply> {
    let headers: Vec<(&str, &str)> = key.map(|k| ("Idempotency-Key", k)).into_iter().collect();
    cx.client.send_payload(
        Method::POST,
        cx.reader(),
        &format!("/api/v2/metadata/imports{query}"),
        Payload::Raw("application/zip", bundle),
        &headers,
    )
}

pub(super) fn bundles(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let exports = "/api/v2/metadata/exports";
    let export = cx
        .client
        .post(cx.reader(), exports, &json!({"editionId": edition}))?
        .expect(200)?;
    ensure!(
        export.header_values("content-disposition") == ["attachment; filename=wordperch-metadata.wordperch.zip"],
        "the export's name"
    );
    let full = json!({"editionId": edition, "mode": "curated-full", "revealSpoilers": true});
    cx.client.post(cx.reader(), exports, &full)?.expect(200)?;
    let consent = json!({"editionId": edition, "mode": "curated-full"});
    refused(
        &cx.client.post(cx.reader(), exports, &consent)?,
        403,
        "spoiler_consent_required",
    )?;
    let shared = json!({"editionId": edition, "mode": "curated-full", "revealSpoilers": true, "audience": "shared"});
    refused(
        &cx.client.post(cx.reader(), exports, &shared)?,
        403,
        "curator_grant_required",
    )?;
    refused(
        &cx.client
            .post(cx.reader(), exports, &json!({"editionId": edition, "mode": "all"}))?,
        422,
        "invalid_enrichment_export",
    )?;
    refused(
        &cx.client.post(cx.reader(), exports, &json!({"editionId": MISSING}))?,
        404,
        "book_not_found",
    )?;

    imports(cx, &export, &href)
}

fn imports(cx: &Context<'_>, export: &Reply, href: &str) -> anyhow::Result<()> {
    let manifest = |sha: &str, format: &str| {
        json!({"format": format, "mode": "filtered", "sourceSha256": sha, "textVersion": "t", "fields": [
            {"fieldKey": "summary/elsewhere", "origin": "imported", "valueText": "Elsewhere.", "quote": "",
             "quoteHref": "", "quoteStart": 0, "quoteEnd": 0, "maxInputSpineIndex": 0, "maxInputHref": "",
             "maxInputEndUtf16": 0, "language": "en", "recipe": "chapter_summary", "protected": false}]})
        .to_string()
    };
    let unbound = stored_zip(&[(
        "manifest.json",
        manifest("0".repeat(64).as_str(), "wordperch-metadata-bundle-v1").as_bytes(),
    )]);
    let counted = import(cx, "", &unbound, None)?.expect(200)?;
    ensure!(counted.json()?.at("unbound") == 1, "a dry run: {}", counted.json()?);
    refused(
        &import(cx, "?dryRun=false", &unbound, None)?,
        422,
        "invalid_enrichment_import",
    )?;
    let kept = import(cx, "?dryRun=false", &unbound, Some(&op(10)))?.expect(200)?;
    ensure!(
        kept.json()?.at("unboundId").is_string(),
        "kept unbound: {}",
        kept.json()?
    );
    import(cx, "?dryRun=false", &unbound, Some(&op(10)))?.expect(200)?;
    reimport(cx, export, href)?;
    let future = stored_zip(&[(
        "manifest.json",
        manifest("x", "wordperch-metadata-bundle-v9").as_bytes(),
    )]);
    refused(
        &import(cx, "?dryRun=false", &future, Some(&op(10)))?,
        409,
        "operation_reused",
    )?;
    refused(&import(cx, "", &future, None)?, 422, "unsupported_metadata_bundle")?;
    for bad in [
        b"not a zip".to_vec(),
        Vec::new(),
        stored_zip(&[("other.json", b"{}")]),
        stored_zip(&[("../manifest.json", b"{}")]),
        stored_zip(&[("manifest.json", &[0xff, 0xfe])]),
    ] {
        refused(&import(cx, "", &bad, None)?, 422, "invalid_enrichment_import")?;
    }
    refused(
        &import(cx, "?audience=all", &unbound, None)?,
        422,
        "invalid_enrichment_import",
    )?;
    refused(
        &import(cx, "?audience=shared", &unbound, None)?,
        403,
        "curator_grant_required",
    )?;
    let (_, page) = permissions_page(cx)?;
    let owner = cx.owner_cookie();
    cx.client
        .put(As::Cookie(&owner), &page, &allowing(true, false))?
        .expect(200)?;
    let denied = import(cx, "", &unbound, None);
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refused(&denied?, 403, "permission_denied")?;
    Ok(())
}

fn reimport(cx: &Context<'_>, export: &Reply, href: &str) -> anyhow::Result<()> {
    let line = export
        .json()?
        .at("zip")
        .at(0)
        .at("lines")
        .at(0)
        .as_str()
        .context("the export has no manifest")?;
    let mut own: Value = serde_json::from_str(line)?;
    let first = own.at("fields").at(0).clone();
    ensure!(first.is_object(), "the export has no field: {own}");
    let mut changed = first.clone();
    changed.put("valueText", json!("Imported view."))?;
    let mut created = first.clone();
    created.put("fieldKey", json!("summary/imported"))?;
    let quoted = json!({"quoteHref": href, "quoteStart": 0, "quoteEnd": 0, "quote": ""});
    let wrong = json!({"quoteHref": href, "quoteStart": 0, "quoteEnd": 1, "quote": "\u{1}"});
    for (key, value) in quoted.as_object().into_iter().flatten() {
        created.put(key, value.clone())?;
    }
    let mut conflict = first.clone();
    conflict.put("fieldKey", json!("summary/wrong"))?;
    for (key, value) in wrong.as_object().into_iter().flatten() {
        conflict.put(key, value.clone())?;
    }
    own.put("fields", json!([first, changed, created, conflict]))?;
    let own = stored_zip(&[("manifest.json", own.to_string().as_bytes())]);
    let counted = import(cx, "", &own, None)?.expect(200)?;
    ensure!(
        counted.json()?.at("skipped") == 1 && counted.json()?.at("conflict") == 1 && counted.json()?.at("create") == 1,
        "a dry run of the reader's own bundle: {}",
        counted.json()?
    );
    import(cx, "?dryRun=false", &own, Some(&op(11)))?.expect(200)?;
    Ok(())
}

pub(super) fn owner(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let jobs = cx.client.get(owner, "/api/v2/admin/metadata/jobs")?.expect(200)?;
    ensure!(jobs.json()?.at("jobs").is_array(), "the owner's jobs: {}", jobs.json()?);
    let job = |n: u8, action: &str| format!("/api/v2/admin/metadata/jobs/{}/{action}", id(n));
    cx.client.post(owner, &job(16, "cancel"), &json!({}))?.expect(200)?;
    cx.client.post(owner, &job(16, "retry"), &json!({}))?.expect(200)?;
    refused(
        &cx.client.post(owner, &job(10, "retry"), &json!({}))?,
        409,
        "metadata_job_not_retryable",
    )?;
    refused(
        &cx.client
            .post(owner, "/api/v2/admin/metadata/jobs/x/cancel", &json!({}))?,
        404,
        "metadata_job_not_found",
    )?;
    refused(
        &cx.client.post(
            owner,
            &format!("/api/v2/admin/metadata/jobs/{MISSING}/cancel"),
            &json!({}),
        )?,
        404,
        "metadata_job_not_found",
    )?;
    let curators = cx.client.get(owner, "/api/v2/admin/curator-grants")?.expect(200)?;
    ensure!(curators.json()?.is_array(), "curators: {}", curators.json()?);
    let (reader, _) = permissions_page(cx)?;
    refused(&curator(cx, MISSING, true)?, 404, "provider_reader_not_found")?;
    refused(&curator(cx, "x", true)?, 404, "provider_reader_not_found")?;
    curator(cx, &reader, true)?.expect(200)?;
    curator(cx, &reader, false)?.expect(200)?;
    let cross = cx
        .client
        .send(Method::POST, owner, &job(16, "retry"), None, &[NO_ORIGIN])?;
    refused(&cross, 403, "untrusted_origin")?;
    for who in [cx.reader(), As::Nobody] {
        refused(
            &cx.client.get(who, "/api/v2/admin/metadata/jobs")?,
            403,
            "owner_required",
        )?;
        refused(
            &cx.client.get(who, "/api/v2/admin/curator-grants")?,
            403,
            "owner_required",
        )?;
        refused(
            &cx.client.post(who, &job(16, "retry"), &json!({}))?,
            403,
            "owner_required",
        )?;
    }
    Ok(())
}
