mod bundles;
mod fields;

use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;
use bundles::{bundles, owner};
use fields::fields;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

fn id(n: u8) -> String {
    format!("5eed5000-0000-4000-8000-0000000000{n:02}")
}

fn op(n: u8) -> String {
    format!("5eed6000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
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

fn batches(cx: &Context<'_>) -> anyhow::Result<()> {
    let list = cx.client.get(cx.reader(), "/api/v2/metadata/batches")?.expect(200)?;
    ensure!(
        list.json()?.at("batches").as_array().map(Vec::len) == Some(3),
        "batches: {}",
        list.json()?
    );
    let batch = cx
        .client
        .get(cx.reader(), &format!("/api/v2/metadata/batches/{}", id(1)))?
        .expect(200)?;
    ensure!(
        batch.json()?.at("blocked") == 1,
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
    Ok(())
}

fn jobs(cx: &Context<'_>) -> anyhow::Result<()> {
    batches(cx)?;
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
        cancelled.json()?.at("state") == "cancelled",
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
    ensure!(retried.json()?.at("attempt") == 2, "retried: {}", retried.json()?);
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
        seen.json()?.at("nextRunLocal").is_string(),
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
        queued.json()?.at("state") == "cancelled",
        "pausing cancels its work: {}",
        queued.json()?
    );
    let shared = format!("/api/v2/metadata/schedules/{}", id(42));
    refused(
        &patch(cx, &shared, &json!({"etag": "etag-2", "paused": false}))?,
        403,
        "curator_grant_required",
    )?;
    for zone in ["Mars/Olympus", "+25:00", "Europe/Paris "] {
        let body = json!({"etag": etag, "zoneId": zone});
        cx.client
            .thrown(Method::PATCH, cx.reader(), &one, Payload::Json(&body))?
            .expect(500)?;
    }
    let howe = patch(cx, &one, &json!({"etag": etag, "zoneId": "Australia/Lord_Howe"}))?.expect(200)?;
    etag = text(howe.json()?, "etag")?;
    let region = patch(
        cx,
        &one,
        &json!({"etag": etag, "paused": false, "zoneId": "Europe/Paris"}),
    )?
    .expect(200)?;
    etag = text(region.json()?, "etag")?;
    patch(cx, &one, &json!({"etag": etag, "zoneId": "GMT+2"}))?.expect(200)?;
    schedule_deletion(cx)
}

fn schedule_deletion(cx: &Context<'_>) -> anyhow::Result<()> {
    let single = format!("/api/v2/metadata/schedules/{}", id(43));
    cx.client.get(cx.reader(), &single)?.expect(200)?;
    let cross = cx
        .client
        .send(Method::DELETE, cx.reader(), &single, None, &[NO_ORIGIN])?;
    refused(&cross, 403, "untrusted_origin")?;
    let deleted = cx.client.delete(cx.reader(), &single)?.expect(200)?;
    ensure!(deleted.json()?.at("deleted") == true, "deleted: {}", deleted.json()?);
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
        named.put("providerId", json!("ollama"))?;
        named.put("remoteConsent", json!(true))?;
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

fn made(cx: &Context<'_>) -> anyhow::Result<(Option<usize>, Option<usize>)> {
    let batches = cx.client.get(cx.reader(), "/api/v2/metadata/batches")?.expect(200)?;
    let schedules = cx.client.get(cx.reader(), "/api/v2/metadata/schedules")?.expect(200)?;
    Ok((
        batches.json()?.at("batches").as_array().map(Vec::len),
        schedules.json()?.as_array().map(Vec::len),
    ))
}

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
