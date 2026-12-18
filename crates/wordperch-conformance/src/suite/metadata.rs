//! A reader's metadata work and an edition's fields (Kotlin `metadata/MetadataRoutes.kt`): batches, jobs and
//! schedules, the fields readers add and their bundles, and the owner's view of every job and of who curates.
//!
//! The install holds the rows `tests/integration/serve.py` seeds (`metadata_rows`): batch 1 with jobs 10 to 13 (job 13
//! stopped mid-run, which the start-up sweep blocks), shared batch 3 with job 14, schedule 41 running at `+01:00` with batch 2 and job 15,
//! schedule 42 shared and paused, schedule 43 a one-off in a region's zone; and the edition's fields. The reader may
//! use the local model `ollama` but curates nothing until the owner says so.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

fn id(n: u8) -> String {
    format!("5eed5000-0000-4000-8000-0000000000{n:02}")
}

fn op(n: u8) -> String {
    format!("5eed6000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    // The owner's list of every job comes first, while each job still has the time it was seeded with: later, jobs
    // changed by different scenarios within one second would list in either order.
    vec![
        Scenario {
            name: "the owner's metadata jobs and curators",
            run: owner,
        },
        Scenario {
            name: "metadata jobs are read, cancelled and retried",
            run: jobs,
        },
        Scenario {
            name: "metadata schedules are paused, moved and removed",
            run: schedules,
        },
        Scenario {
            name: "an edition's fields are read and edited",
            run: fields,
        },
        Scenario {
            name: "metadata bundles are exported and imported",
            run: bundles,
        },
        Scenario {
            name: "metadata batches and schedules wait for a reading provider",
            run: creating,
        },
    ]
}

fn jobs(cx: &Context<'_>) -> anyhow::Result<()> {
    let list = cx.client.get(cx.reader(), "/api/v2/metadata/batches")?.expect(200)?;
    ensure!(
        list.json()?["batches"].as_array().map(Vec::len) == Some(3),
        "batches: {}",
        list.json()?
    );
    let batch = cx
        .client
        .get(cx.reader(), &format!("/api/v2/metadata/batches/{}", id(1)))?
        .expect(200)?;
    ensure!(
        batch.json()?["blocked"] == 1,
        "the sweep blocks the stopped run: {}",
        batch.json()?
    );
    for path in ["batches/x", &format!("batches/{MISSING}")] {
        refused(
            &cx.client.get(cx.reader(), &format!("/api/v2/metadata/{path}"))?,
            404,
            "metadata_batch_not_found",
        )?;
    }
    let job = |n: u8| format!("/api/v2/metadata/jobs/{}", id(n));
    cx.client.get(cx.reader(), &job(10))?.expect(200)?;
    refused(
        &cx.client.get(cx.reader(), "/api/v2/metadata/jobs/x")?,
        404,
        "metadata_job_not_found",
    )?;
    let cancelled = cx
        .client
        .post(cx.reader(), &format!("{}/cancel", job(11)), &json!({}))?
        .expect(200)?;
    ensure!(
        cancelled.json()?["state"] == "cancelled",
        "cancelled: {}",
        cancelled.json()?
    );
    cx.client
        .post(cx.reader(), &format!("{}/cancel", job(11)), &json!({}))?
        .expect(200)?;
    let retried = cx
        .client
        .post(cx.reader(), &format!("{}/retry", job(12)), &json!({}))?
        .expect(200)?;
    ensure!(retried.json()?["attempt"] == 2, "retried: {}", retried.json()?);
    refused(
        &cx.client.post(cx.reader(), &format!("{}/retry", job(10)), &json!({}))?,
        409,
        "metadata_job_not_retryable",
    )?;
    refused(
        &cx.client.post(cx.reader(), &format!("{}/retry", job(14)), &json!({}))?,
        403,
        "curator_grant_required",
    )?;
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("/api/v2/metadata/jobs/{MISSING}/cancel"),
            &json!({}),
        )?,
        404,
        "metadata_job_not_found",
    )?;
    let cross = cx.client.send(
        Method::POST,
        cx.reader(),
        &format!("{}/cancel", job(12)),
        None,
        &[NO_ORIGIN],
    )?;
    refused(&cross, 403, "untrusted_origin")?;
    for path in ["/api/v2/metadata/batches", &job(10), "/api/v2/metadata/schedules"] {
        refused(&cx.client.get(As::Nobody, path)?, 401, "sign_in_required")?;
    }
    refused(
        &cx.client.post(As::Nobody, &format!("{}/cancel", job(12)), &json!({}))?,
        401,
        "sign_in_required",
    )?;
    Ok(())
}

fn patch(cx: &Context<'_>, path: &str, body: &Value) -> anyhow::Result<Reply> {
    cx.client.send(Method::PATCH, cx.reader(), path, Some(body), &[])
}

fn schedules(cx: &Context<'_>) -> anyhow::Result<()> {
    let list = cx.client.get(cx.reader(), "/api/v2/metadata/schedules")?.expect(200)?;
    ensure!(
        list.json()?.as_array().map(Vec::len) == Some(3),
        "schedules: {}",
        list.json()?
    );
    let one = format!("/api/v2/metadata/schedules/{}", id(41));
    let seen = cx.client.get(cx.reader(), &one)?.expect(200)?;
    ensure!(
        seen.json()?["nextRunLocal"].is_string(),
        "the next run: {}",
        seen.json()?
    );
    refused(
        &cx.client.get(cx.reader(), "/api/v2/metadata/schedules/x")?,
        404,
        "metadata_schedule_not_found",
    )?;
    refused(&patch(cx, &one, &json!({"etag": "old"}))?, 409, "schedule_changed")?;
    let moved = patch(cx, &one, &json!({"etag": "etag-1", "localTime": "10:30"}))?.expect(200)?;
    let mut etag = text(moved.json()?, "etag")?;
    for bad in [
        json!({"etag": etag, "localTime": "25:00"}),
        json!({"etag": etag, "zoneId": "+25:00"}),
    ] {
        refused(&patch(cx, &one, &bad)?, 422, "invalid_metadata_schedule")?;
    }
    let paused = patch(cx, &one, &json!({"etag": etag, "paused": true}))?.expect(200)?;
    etag = text(paused.json()?, "etag")?;
    let queued = cx
        .client
        .get(cx.reader(), &format!("/api/v2/metadata/jobs/{}", id(15)))?
        .expect(200)?;
    ensure!(
        queued.json()?["state"] == "cancelled",
        "pausing cancels its work: {}",
        queued.json()?
    );
    let shared = format!("/api/v2/metadata/schedules/{}", id(42));
    refused(
        &patch(cx, &shared, &json!({"etag": "etag-2", "paused": false}))?,
        403,
        "curator_grant_required",
    )?;
    // A paused schedule keeps its next run, written in the new zone: one `ZoneId.of` refuses fails as Kotlin's
    // exception does, with nothing changed; a region's writes it in that zone.
    // Kotlin's unhandled exception is a 500 the contract leaves out, so it is compared but not judged.
    for zone in ["Mars/Olympus", "+25:00", "Europe/Paris "] {
        let body = json!({"etag": etag, "zoneId": zone});
        cx.client
            .thrown(Method::PATCH, cx.reader(), &one, Payload::Json(&body))?
            .expect(500)?;
    }
    let howe = patch(cx, &one, &json!({"etag": etag, "zoneId": "Australia/Lord_Howe"}))?.expect(200)?;
    etag = text(howe.json()?, "etag")?;
    // A region's zone, then back to an offset from it.
    let region = patch(
        cx,
        &one,
        &json!({"etag": etag, "paused": false, "zoneId": "Europe/Paris"}),
    )?
    .expect(200)?;
    etag = text(region.json()?, "etag")?;
    patch(cx, &one, &json!({"etag": etag, "zoneId": "GMT+2"}))?.expect(200)?;
    let single = format!("/api/v2/metadata/schedules/{}", id(43));
    cx.client.get(cx.reader(), &single)?.expect(200)?;
    let cross = cx
        .client
        .send(Method::DELETE, cx.reader(), &single, None, &[NO_ORIGIN])?;
    refused(&cross, 403, "untrusted_origin")?;
    let deleted = cx.client.delete(cx.reader(), &single)?.expect(200)?;
    ensure!(deleted.json()?["deleted"] == true, "deleted: {}", deleted.json()?);
    refused(
        &cx.client.get(cx.reader(), &single)?,
        404,
        "metadata_schedule_not_found",
    )?;
    refused(
        &cx.client.delete(cx.reader(), &single)?,
        404,
        "metadata_schedule_not_found",
    )?;
    let left = cx.client.get(cx.reader(), "/api/v2/metadata/schedules")?.expect(200)?;
    ensure!(
        left.json()?.as_array().map(Vec::len) == Some(2),
        "schedules left: {}",
        left.json()?
    );
    Ok(())
}

/// Making a batch or a schedule with no reading provider (no plugin is one): the registry
/// refuses once the body and the reader are read, whatever the books, rule or zone, and nothing is written.
fn creating(cx: &Context<'_>) -> anyhow::Result<()> {
    let (batches, schedules) = ("/api/v2/metadata/batches", "/api/v2/metadata/schedules");
    let items = json!([{"seriesId": MISSING}, {"seriesId": MISSING, "editionId": null}]);
    let batch = json!({"operationId": "5ef05800-0000-4000-8000-000000000001", "items": items});
    let schedule = json!({"items": items, "rule": "daily", "localTime": "09:30", "zoneId": "Europe/Paris"});
    let before = made(cx)?;
    for (path, body) in [(batches, &batch), (schedules, &schedule)] {
        refused(
            &cx.client.post(cx.reader(), path, body)?,
            503,
            "local_provider_unavailable",
        )?;
        let mut named = body.clone();
        named["providerId"] = json!("ollama");
        named["remoteConsent"] = json!(true);
        refused(&cx.client.post(cx.reader(), path, &named)?, 404, "provider_not_found")?;
        refused(&cx.client.post(As::Nobody, path, body)?, 401, "sign_in_required")?;
        let cross = cx
            .client
            .send(Method::POST, cx.reader(), path, Some(body), &[NO_ORIGIN])?;
        refused(&cross, 403, "untrusted_origin")?;
        let form = cx.client.post_raw(cx.reader(), path, "text/plain", b"{}")?;
        refused(&form, 415, "expected_json")?;
        let large = json!({"items": [], "padding": "a".repeat(32_768)});
        refused(&cx.client.post(cx.reader(), path, &large)?, 413, "request_too_large")?;
    }
    let unknown = json!({"items": [], "rule": "daily", "localTime": "09:30", "zoneId": "Z", "extra": 1});
    refused(
        &cx.client.post(cx.reader(), schedules, &unknown)?,
        400,
        "invalid_metadata_schedule",
    )?;
    // kotlinx's own reading: no comma between members, a quoted boolean in capitals, a member named twice.
    let quirky = br#"{"operationId":"5ef05800-0000-4000-8000-000000000004" "items":[],"remoteConsent":"TRUE","providerId":null,"providerId":"p"}"#;
    refused(
        &cx.client.post_raw(cx.reader(), batches, "application/json", quirky)?,
        404,
        "provider_not_found",
    )?;
    let malformed = json!({"operationId": "x", "items": [], "providerId": "ollama"});
    refused(
        &cx.client.post(cx.reader(), batches, &malformed)?,
        422,
        "invalid_metadata_batch",
    )?;
    let (_, page) = permissions_page(cx)?;
    let owner = cx.owner_cookie();
    cx.client
        .put(As::Cookie(&owner), &page, &allowing(false, true))?
        .expect(200)?;
    let denied = cx.client.post(cx.reader(), batches, &batch);
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refused(&denied?, 403, "permission_denied")?;
    let after = made(cx)?;
    ensure!(after == before, "nothing was made: {before:?} then {after:?}");
    Ok(())
}

/// How many batches and schedules the reader has.
fn made(cx: &Context<'_>) -> anyhow::Result<(Option<usize>, Option<usize>)> {
    let batches = cx.client.get(cx.reader(), "/api/v2/metadata/batches")?.expect(200)?;
    let schedules = cx.client.get(cx.reader(), "/api/v2/metadata/schedules")?.expect(200)?;
    Ok((
        batches.json()?["batches"].as_array().map(Vec::len),
        schedules.json()?.as_array().map(Vec::len),
    ))
}

/// The reader's ID and the page where the owner sets their permissions.
fn permissions_page(cx: &Context<'_>) -> anyhow::Result<(String, String)> {
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let reader = text(me.json()?, "id")?;
    let page = format!("/api/v2/admin/readers/{reader}/permissions");
    Ok((reader, page))
}

fn allowing(metadata: bool, upload: bool) -> Value {
    json!({"libraries": null, "download": true, "upload": upload, "metadata": metadata, "intelligence": true,
        "dailyRequests": null, "monthlyRequests": null})
}

fn curator(cx: &Context<'_>, reader: &str, curator: bool) -> anyhow::Result<Reply> {
    cx.client.put(
        As::Cookie(&cx.owner_cookie()),
        &format!("/api/v2/admin/curator-grants/{reader}"),
        &json!({"curator": curator}),
    )
}

fn fields(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}/enrichments");
    let shown = cx.client.get(cx.reader(), &base)?.expect(200)?;
    ensure!(
        shown.json()?["fields"].as_array().map(Vec::len) == Some(2),
        "the fields: {}",
        shown.json()?
    );
    let summary = format!("{base}/summary%2Fchapter-1");
    let edit = json!({"expectedRevision": 1, "operationId": op(1), "valueText": "  Better.  "});
    let edited = patch(cx, &summary, &edit)?.expect(200)?;
    ensure!(
        edited.json()?["revision"] == 2 && edited.json()?["protected"] == true,
        "{}",
        edited.json()?
    );
    patch(cx, &summary, &edit)?.expect(200)?;
    refused(
        &patch(
            cx,
            &summary,
            &json!({"expectedRevision": 1, "operationId": op(1), "valueText": "x"}),
        )?,
        409,
        "operation_reused",
    )?;
    refused(
        &patch(
            cx,
            &summary,
            &json!({"expectedRevision": 1, "operationId": op(2), "valueText": "x"}),
        )?,
        409,
        "enrichment_conflict",
    )?;
    let fresh = json!({"expectedRevision": 1, "operationId": op(3)});
    refused(
        &patch(cx, &format!("{base}/no%2Fsuch"), &fresh)?,
        404,
        "enrichment_not_found",
    )?;
    slashed_keys(cx, &base, &summary, &fresh)?;
    for (path, body) in [
        (format!("{base}/ab"), fresh.clone()),
        (summary.clone(), json!({"expectedRevision": 2, "operationId": "x"})),
        (
            summary.clone(),
            json!({"expectedRevision": 2, "operationId": op(4), "valueText": "a".repeat(2001)}),
        ),
        (
            summary.clone(),
            json!({"expectedRevision": 2, "operationId": op(4), "audience": "all"}),
        ),
    ] {
        refused(&patch(cx, &path, &body)?, 422, "invalid_enrichment_edit")?;
    }
    let lantern = format!("{base}/characters%2Flantern");
    let accept =
        json!({"audience": "shared", "expectedRevision": 1, "operationId": op(5), "acceptCandidateRevision": 2});
    refused(&patch(cx, &lantern, &accept)?, 403, "curator_grant_required")?;
    let (reader, page) = permissions_page(cx)?;
    curator(cx, &reader, true)?.expect(200)?;
    let accepted = patch(cx, &lantern, &accept);
    curator(cx, &reader, false)?.expect(200)?;
    accepted?.expect(200)?;
    let owner = cx.owner_cookie();
    cx.client
        .put(As::Cookie(&owner), &page, &allowing(false, true))?
        .expect(200)?;
    let refusals = (|| {
        let body = json!({"expectedRevision": 2, "operationId": op(6), "valueText": "y"});
        refused(&patch(cx, &summary, &body)?, 403, "permission_denied")?;
        refused(
            &cx.client.post(
                cx.reader(),
                &format!("/api/v2/metadata/jobs/{}/cancel", id(12)),
                &json!({}),
            )?,
            403,
            "permission_denied",
        )?;
        cx.client.get(cx.reader(), &base)?.expect(200).map(|_| ())
    })();
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refusals?;
    refused(&cx.client.get(As::Nobody, &base)?, 401, "sign_in_required")?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{MISSING}/enrichments"))?,
        404,
        "book_not_found",
    )?;
    Ok(())
}

/// A trailing slash is one more, empty segment of the key (these once reached the fallback's bare 500): `ab/` is a key
/// of the right shape that no field has, `x/` and the empty key are too short. The contract names no such path, so
/// these are compared but not judged.
fn slashed_keys(cx: &Context<'_>, base: &str, summary: &str, fresh: &Value) -> anyhow::Result<()> {
    let slashed = |path: String| {
        cx.client
            .unlisted_payload(Method::PATCH, cx.reader(), &path, Payload::Json(fresh), &[])
    };
    for path in [format!("{summary}/"), format!("{base}/ab/")] {
        refused(&slashed(path)?, 404, "enrichment_not_found")?;
    }
    for path in [format!("{base}/"), format!("{base}/x/")] {
        refused(&slashed(path)?, 422, "invalid_enrichment_edit")?;
    }
    Ok(())
}

/// `crc32`, as ZIP headers keep it.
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

/// A ZIP of stored (uncompressed) entries, for bundles the servers never wrote.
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

fn bundles(cx: &Context<'_>) -> anyhow::Result<()> {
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

/// Bundles imported: one for an edition the server hasn't prepared, the reader's own, and refusals.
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
    ensure!(counted.json()?["unbound"] == 1, "a dry run: {}", counted.json()?);
    refused(
        &import(cx, "?dryRun=false", &unbound, None)?,
        422,
        "invalid_enrichment_import",
    )?;
    let kept = import(cx, "?dryRun=false", &unbound, Some(&op(10)))?.expect(200)?;
    ensure!(kept.json()?["unboundId"].is_string(), "kept unbound: {}", kept.json()?);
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

/// The reader's own export, back: one field unchanged, one over a protected field, one new and one whose quote
/// isn't the book's.
fn reimport(cx: &Context<'_>, export: &Reply, href: &str) -> anyhow::Result<()> {
    let line = export.json()?["zip"][0]["lines"][0]
        .as_str()
        .context("the export has no manifest")?;
    let mut own: Value = serde_json::from_str(line)?;
    let first = own["fields"][0].clone();
    ensure!(first.is_object(), "the export has no field: {own}");
    let mut changed = first.clone();
    changed["valueText"] = json!("Imported view.");
    let mut created = first.clone();
    created["fieldKey"] = json!("summary/imported");
    let quoted = json!({"quoteHref": href, "quoteStart": 0, "quoteEnd": 0, "quote": ""});
    let wrong = json!({"quoteHref": href, "quoteStart": 0, "quoteEnd": 1, "quote": "\u{1}"});
    for (key, value) in quoted.as_object().into_iter().flatten() {
        created[key] = value.clone();
    }
    let mut conflict = first.clone();
    conflict["fieldKey"] = json!("summary/wrong");
    for (key, value) in wrong.as_object().into_iter().flatten() {
        conflict[key] = value.clone();
    }
    own["fields"] = json!([first, changed, created, conflict]);
    let own = stored_zip(&[("manifest.json", own.to_string().as_bytes())]);
    let counted = import(cx, "", &own, None)?.expect(200)?;
    ensure!(
        counted.json()?["skipped"] == 1 && counted.json()?["conflict"] == 1 && counted.json()?["create"] == 1,
        "a dry run of the reader's own bundle: {}",
        counted.json()?
    );
    import(cx, "?dryRun=false", &own, Some(&op(11)))?.expect(200)?;
    Ok(())
}

fn owner(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let jobs = cx.client.get(owner, "/api/v2/admin/metadata/jobs")?.expect(200)?;
    ensure!(jobs.json()?["jobs"].is_array(), "the owner's jobs: {}", jobs.json()?);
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
