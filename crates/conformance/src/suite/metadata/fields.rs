use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{MISSING, allowing, curator, id, op, patch, permissions_page};
use crate::client::{As, Payload};
use crate::json::Lookup as _;
use crate::suite::{Context, refused};

fn edit_refusals(cx: &Context<'_>, base: &str, summary: &str) -> anyhow::Result<()> {
    refused(
        &patch(
            cx,
            summary,
            &json!({"expectedRevision": 1, "operationId": op(1), "valueText": "x"}),
        )?,
        409,
        "operation_reused",
    )?;
    refused(
        &patch(
            cx,
            summary,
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
    slashed_keys(cx, base, summary, &fresh)?;
    for (path, body) in [
        (format!("{base}/ab"), fresh.clone()),
        (summary.to_owned(), json!({"expectedRevision": 2, "operationId": "x"})),
        (
            summary.to_owned(),
            json!({"expectedRevision": 2, "operationId": op(4), "valueText": "a".repeat(2001)}),
        ),
        (
            summary.to_owned(),
            json!({"expectedRevision": 2, "operationId": op(4), "audience": "all"}),
        ),
    ] {
        refused(&patch(cx, &path, &body)?, 422, "invalid_enrichment_edit")?;
    }
    Ok(())
}

pub(super) fn fields(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}/enrichments");
    let shown = cx.client.get(cx.reader(), &base)?.expect(200)?;
    ensure!(
        shown.json()?.at("fields").as_array().map(Vec::len) == Some(2),
        "the fields: {}",
        shown.json()?
    );
    let summary = format!("{base}/summary%2Fchapter-1");
    let edit = json!({"expectedRevision": 1, "operationId": op(1), "valueText": "  Better.  "});
    let edited = patch(cx, &summary, &edit)?.expect(200)?;
    ensure!(
        edited.json()?.at("revision") == 2 && edited.json()?.at("protected") == true,
        "{}",
        edited.json()?
    );
    patch(cx, &summary, &edit)?.expect(200)?;
    edit_refusals(cx, &base, &summary)?;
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
