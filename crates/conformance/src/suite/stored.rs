use anyhow::{Context as _, ensure};
use serde_json::json;

use super::annotations::pair_tv;
use super::{Context, Scenario, refused, text};
use crate::client::As;
use crate::json::Lookup as _;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "an edition's stored text reads the same",
            run: stored_text,
        },
        Scenario {
            name: "a TV reads a section's text",
            run: section,
        },
        Scenario {
            name: "exporting a book's metadata needs downloads",
            run: export_permission,
        },
    ]
}

fn stored_text(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}");
    let manifest = cx.client.get(cx.reader(), &format!("{base}/manifest"))?.expect(200)?;
    let first = manifest.json()?.at("blocks").at(0);
    let id = text(first, "id")?;
    ensure!(first.at("href") == href.as_str(), "the first block's section: {first}");
    let block = cx
        .client
        .get(cx.reader(), &format!("{base}/blocks/{id}"))?
        .expect(200)?;
    ensure!(
        block.json()?.at("descriptor").at("id") == id.as_str() && block.json()?.at("text").is_string(),
        "the block: {}",
        block.json()?
    );
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/blocks/{MISSING}"))?,
        404,
        "book_not_found",
    )?;
    let publication = cx.client.get(cx.reader(), &format!("{base}/publication"))?;
    ensure!(
        matches!(publication.status, 200 | 204),
        "publication: {}",
        publication.status
    );
    let export = cx.client.get(cx.reader(), &format!("{base}/publication/export"))?;
    ensure!(export.status == publication.status, "export: {}", export.status);
    if export.status == 200 {
        ensure!(
            export.header_values("content-disposition") == ["attachment; filename=wordperch-publication.json"]
                && export.json()?.at("format") == "wordperch-publication-v1",
            "the export: {}",
            export.json()?
        );
    }
    for action in ["manifest", &format!("blocks/{id}"), "publication", "publication/export"] {
        let path = format!("{base}/{action}");
        for who in [
            "wordperch-reader=forged",
            "wordperch-reader=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        ] {
            refused(&cx.client.get(As::Cookie(who), &path)?, 401, "sign_in_required")?;
        }
        refused(&cx.client.get(As::Nobody, &path)?, 401, "sign_in_required")?;
        refused(
            &cx.client
                .get(cx.reader(), &format!("/api/v2/editions/{MISSING}/{action}"))?,
            404,
            "book_not_found",
        )?;
    }
    Ok(())
}

fn section(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "word-tv", "word-tv-id")?;
    let tv = cx.state.get("word-tv").context("no TV paired")?;
    let (edition, href) = cx.chapter()?;
    let path = format!("/api/v2/display/editions/{edition}/section");
    let found = cx
        .client
        .get(As::Cookie(&tv), &format!("{path}?href={href}"))?
        .expect(200)?;
    ensure!(
        found.json()?.at("href") == href.as_str() && found.json()?.at("text").is_string(),
        "the section: {}",
        found.json()?
    );
    for query in ["", "?href=", "?href=%20%09", "?other=1"] {
        refused(
            &cx.client.get(As::Cookie(&tv), &format!("{path}{query}"))?,
            422,
            "invalid_display_request",
        )?;
    }
    refused(
        &cx.client.get(As::Cookie(&tv), &format!("{path}?href=nowhere.xhtml"))?,
        404,
        "book_not_found",
    )?;
    refused(
        &cx.client.get(
            As::Cookie(&tv),
            &format!("/api/v2/display/editions/{MISSING}/section?href={href}"),
        )?,
        404,
        "book_not_found",
    )?;
    for who in [
        "wordperch-display=forged",
        "wordperch-display=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        refused(
            &cx.client.get(As::Cookie(who), &format!("{path}?href={href}"))?,
            401,
            "sign_in_required",
        )?;
    }
    refused(
        &cx.client.get(cx.reader(), &format!("{path}?href={href}"))?,
        401,
        "sign_in_required",
    )
}

fn no_downloads() -> serde_json::Value {
    json!({"libraries": null, "download": false, "upload": true, "metadata": true, "intelligence": true,
        "dailyRequests": null, "monthlyRequests": null})
}

fn export_permission(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let reader = text(me.json()?, "id")?;
    let owner = cx.owner_cookie();
    let page = format!("/api/v2/admin/readers/{reader}/permissions");
    cx.client.put(As::Cookie(&owner), &page, &no_downloads())?.expect(200)?;
    let export = format!("/api/v2/editions/{edition}/publication/export");
    let refusals = (|| {
        refused(&cx.client.get(cx.reader(), &export)?, 403, "permission_denied")?;
        refused(
            &cx.client
                .get(cx.reader(), &format!("/api/v2/editions/{edition}/manifest"))?,
            403,
            "download_denied",
        )?;
        refused(
            &cx.client
                .get(cx.reader(), &format!("/api/v2/editions/{edition}/publication"))?,
            403,
            "download_denied",
        )?;
        refused(&cx.client.get(As::Nobody, &export)?, 401, "sign_in_required")
    })();
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refusals?;
    let after = cx.client.get(cx.reader(), &export)?;
    ensure!(matches!(after.status, 200 | 204), "the export after: {}", after.status);
    Ok(())
}
