//! Study work a reader keeps (Kotlin `study/StudyRoutes.kt`), the owner's local model and its grants, and the
//! passwords a reader makes for other reading apps (`library/ReadingApps.kt`).
//!
//! The install holds the study rows `tests/integration/serve.py` seeds (`study_rows`) in the first section of the
//! reader's book: questions 1 to 3 finished, 1 and 2 kept as notes, 4 queued and 5 stopped mid-run, which the start-up
//! sweep fails. No local model is configured, so making a question is refused and the owner's lists are empty. Each
//! scenario leaves what it adds behind in a state both servers reach alike.

use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, NO_ORIGIN};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

fn job(n: u8) -> String {
    format!("5eed1000-0000-4000-8000-0000000000{n:02}")
}

fn note(n: u8) -> String {
    format!("5eed2000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "study jobs are read and cancelled",
            run: study_jobs,
        },
        Scenario {
            name: "study notes are kept, revised and downloaded",
            run: study_notes,
        },
        Scenario {
            name: "study routes need Intelligence and a reader",
            run: study_access,
        },
        Scenario {
            name: "the owner's local model and its grants",
            run: local_model,
        },
        Scenario {
            name: "reading-app passwords are made and revoked",
            run: reading_apps,
        },
    ]
}

fn study_jobs(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}/study-jobs");
    let latest = cx
        .client
        .get(cx.reader(), &format!("{base}?href={href}"))?
        .expect(200)?;
    ensure!(
        latest.json()?["id"] == job(5).as_str() && latest.json()?["state"] == "failed",
        "the latest job is the one the sweep failed: {}",
        latest.json()?
    );
    cx.client
        .get(cx.reader(), &format!("{base}?href=elsewhere.xhtml"))?
        .expect(204)?;
    refused(&cx.client.get(cx.reader(), &base)?, 422, "invalid_anchor")?;
    let long = "a".repeat(1025);
    refused(
        &cx.client.get(cx.reader(), &format!("{base}?href={long}"))?,
        422,
        "invalid_anchor",
    )?;
    let done = cx.client.get(cx.reader(), &format!("{base}/{}", job(1)))?.expect(200)?;
    ensure!(
        done.json()?["result"]["href"] == href.as_str(),
        "a finished job: {}",
        done.json()?
    );
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/nope"))?,
        404,
        "study_job_not_found",
    )?;
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/{MISSING}"))?,
        404,
        "study_job_not_found",
    )?;
    let queued = format!("{base}/{}", job(4));
    let cross = cx
        .client
        .send(Method::DELETE, cx.reader(), &queued, None, &[NO_ORIGIN])?;
    refused(&cross, 403, "untrusted_origin")?;
    let cancelled = cx.client.delete(cx.reader(), &queued)?.expect(200)?;
    ensure!(
        cancelled.json()?["state"] == "cancelled",
        "cancelling: {}",
        cancelled.json()?
    );
    // Cancelling again, or a job that already ended, answers it as it is.
    cx.client.delete(cx.reader(), &queued)?.expect(200)?;
    let ended = cx
        .client
        .delete(cx.reader(), &format!("{base}/{}", job(3)))?
        .expect(200)?;
    ensure!(ended.json()?["state"] == "succeeded", "an ended job: {}", ended.json()?);
    refused(
        &cx.client.delete(cx.reader(), &format!("{base}/x"))?,
        404,
        "study_job_not_found",
    )?;
    refused(
        &cx.client.get(
            cx.reader(),
            &format!("/api/v2/editions/{MISSING}/study-jobs/{}", job(1)),
        )?,
        404,
        "book_not_found",
    )?;
    // Making a question needs a local model.
    let asked = cx.client.post(
        cx.reader(),
        &base,
        &json!({"href": href, "consent": true, "operationId": MISSING}),
    )?;
    refused(&asked, 503, "local_provider_unavailable")?;
    Ok(())
}

fn revise(cx: &Context<'_>, path: &str, body: &Value) -> anyhow::Result<crate::client::Reply> {
    cx.client.post(cx.reader(), path, body)
}

fn study_notes(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}/study-notes");
    let list = cx.client.get(cx.reader(), &base)?.expect(200)?;
    ensure!(
        list.json()?.as_array().is_some_and(|n| n.len() >= 2),
        "the notes: {}",
        list.json()?
    );
    // A job already kept answers its note; a finished one is kept anew; one with no question can't be.
    let kept = cx
        .client
        .post(cx.reader(), &base, &json!({"jobId": job(1)}))?
        .expect(200)?;
    ensure!(
        kept.json()?["id"] == note(1).as_str(),
        "the kept note: {}",
        kept.json()?
    );
    let new = cx
        .client
        .post(cx.reader(), &base, &json!({"jobId": job(3)}))?
        .expect(200)?;
    ensure!(new.json()?["revision"] == 1, "a new note: {}", new.json()?);
    refused(
        &cx.client.post(cx.reader(), &base, &json!({"jobId": job(4)}))?,
        409,
        "study_note_needs_result",
    )?;
    refused(
        &cx.client.post(cx.reader(), &base, &json!({"jobId": "x"}))?,
        422,
        "invalid_reading_batch",
    )?;
    refused(
        &cx.client.post(cx.reader(), &base, &json!({"jobId": MISSING}))?,
        404,
        "study_job_not_found",
    )?;
    coded(&cx.client.post_raw(cx.reader(), &base, "text/plain", b"{}")?, 415)?;
    // A body Kotlin's reader refuses is a 400 with the route's code.
    refused(
        &cx.client
            .post(cx.reader(), &base, &json!({"jobId": job(1), "more": 1}))?,
        400,
        "invalid_reading_batch",
    )?;

    let one = format!("{base}/{}", note(1));
    let history = cx.client.get(cx.reader(), &format!("{one}/history"))?.expect(200)?;
    ensure!(
        history.json()?.as_array().map(Vec::len) == Some(2),
        "history: {}",
        history.json()?
    );
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/x/history"))?,
        404,
        "study_note_not_found",
    )?;
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/{MISSING}/history"))?,
        404,
        "study_note_not_found",
    )?;

    revisions(cx, &base, &one)
}

/// A note's reflections changed and restored, and its download.
fn revisions(cx: &Context<'_>, base: &str, one: &str) -> anyhow::Result<()> {
    let revisions = format!("{one}/revisions");
    let change =
        json!({"revision": 2, "operationId": "5eed4000-0000-4000-8000-000000000001", "reflection": "  Now I see.  "});
    let changed = revise(cx, &revisions, &change)?.expect(200)?;
    ensure!(
        changed.json()?["revision"] == 3 && changed.json()?["reflection"] == "Now I see.",
        "a reflection: {}",
        changed.json()?
    );
    revise(cx, &revisions, &change)?.expect(200)?;
    let reused = json!({"revision": 2, "operationId": "5eed4000-0000-4000-8000-000000000001", "reflection": "Other"});
    refused(&revise(cx, &revisions, &reused)?, 409, "operation_reused")?;
    let stale = json!({"revision": 2, "operationId": "5eed4000-0000-4000-8000-000000000002", "reflection": "Late"});
    refused(&revise(cx, &revisions, &stale)?, 409, "study_note_changed")?;
    for restore in [9, 3] {
        let far =
            json!({"revision": 3, "operationId": "5eed4000-0000-4000-8000-000000000003", "restoreRevision": restore});
        refused(&revise(cx, &revisions, &far)?, 404, "study_note_revision_not_found")?;
    }
    let back = json!({"revision": 3, "operationId": "5eed4000-0000-4000-8000-000000000004", "restoreRevision": 2});
    let restored = revise(cx, &revisions, &back)?.expect(200)?;
    ensure!(
        restored.json()?["reflection"] == "A first thought.",
        "restored: {}",
        restored.json()?
    );
    // The first reflection, carried over from an older note, comes back once there is a later one.
    let old = format!("{base}/{}/revisions", note(2));
    let later = json!({"revision": 1, "operationId": "5eed4000-0000-4000-8000-000000000006", "reflection": "Later."});
    revise(cx, &old, &later)?.expect(200)?;
    let first = json!({"revision": 2, "operationId": "5eed4000-0000-4000-8000-000000000005", "restoreRevision": 1});
    let original = revise(cx, &old, &first)?.expect(200)?;
    ensure!(
        original.json()?["reflection"] == "Kept from the old notebook.",
        "the first reflection: {}",
        original.json()?
    );
    for bad in [
        json!({"revision": 4, "operationId": "x", "reflection": "a"}),
        json!({"revision": 0, "operationId": MISSING, "reflection": "a"}),
        json!({"revision": 4, "operationId": MISSING}),
        json!({"revision": 4, "operationId": MISSING, "reflection": "a", "restoreRevision": 2}),
        json!({"revision": 4, "operationId": MISSING, "reflection": "a".repeat(1801)}),
        json!({"revision": 4, "operationId": MISSING, "reflection": "a\u{0}"}),
    ] {
        refused(&revise(cx, &revisions, &bad)?, 422, "invalid_study_note_change")?;
    }
    let ok = json!({"revision": 4, "operationId": MISSING, "reflection": "a"});
    refused(
        &revise(cx, &format!("{base}/x/revisions"), &ok)?,
        404,
        "study_note_not_found",
    )?;
    let cross = cx
        .client
        .send(Method::POST, cx.reader(), &revisions, Some(&ok), &[NO_ORIGIN])?;
    refused(&cross, 403, "untrusted_origin")?;

    let markdown = cx.client.get(cx.reader(), &format!("{one}/markdown"))?.expect(200)?;
    ensure!(
        markdown.header_values("content-disposition") == [format!("attachment; filename=wordperch-{}.md", note(1))],
        "the download's name: {:?}",
        markdown.header_values("content-disposition")
    );
    cx.client
        .get(cx.reader(), &format!("{base}/{}/markdown", note(2)))?
        .expect(200)?;
    refused(
        &cx.client.get(cx.reader(), &format!("{base}/{MISSING}/markdown"))?,
        404,
        "study_note_not_found",
    )?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{MISSING}/study-notes"))?,
        404,
        "book_not_found",
    )?;
    Ok(())
}

fn study_access(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}");
    let paths = [
        format!("{base}/study-notes"),
        format!("{base}/study-notes/{}/history", note(1)),
        format!("{base}/study-notes/{}/markdown", note(1)),
        format!("{base}/study-jobs/{}", job(1)),
    ];
    for path in &paths {
        refused(&cx.client.get(As::Nobody, path)?, 401, "sign_in_required")?;
        refused(
            &cx.client.get(As::Cookie("wordperch-reader=forged"), path)?,
            401,
            "sign_in_required",
        )?;
        refused(
            &cx.client.get(As::Cookie(&cx.owner_cookie()), path)?,
            401,
            "sign_in_required",
        )?;
    }
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let denied = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &denied)?.expect(200)?;
    let refusals = (|| {
        for path in &paths {
            refused(&cx.client.get(cx.reader(), path)?, 403, "permission_denied")?;
        }
        // The permission is checked first, before the Origin.
        let cross = cx.client.send(
            Method::DELETE,
            cx.reader(),
            &format!("{base}/study-jobs/{}", job(1)),
            None,
            &[NO_ORIGIN],
        )?;
        refused(&cross, 403, "permission_denied")?;
        refused(&cx.client.get(As::Nobody, &paths[0])?, 401, "sign_in_required")
    })();
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refusals?;
    cx.client.get(cx.reader(), &paths[0])?.expect(200)?;
    Ok(())
}

fn local_model(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let models = cx.client.get(owner, "/api/v2/admin/intelligence")?.expect(200)?;
    ensure!(models.json()? == &json!([]), "no local model: {}", models.json()?);
    let grants = "/api/v2/admin/local-provider/grants";
    let list = cx.client.get(owner, grants)?.expect(200)?;
    ensure!(list.json()? == &json!([]), "no grants: {}", list.json()?);
    refused(
        &cx.client.get(owner, &format!("{grants}?model=ollama"))?,
        404,
        "provider_not_found",
    )?;
    let one = format!("{grants}/{MISSING}");
    let body = json!({"enabled": true});
    refused(&cx.client.put(owner, &one, &body)?, 503, "local_provider_unavailable")?;
    refused(
        &cx.client.put(owner, &format!("{one}?model=ollama"), &body)?,
        404,
        "provider_not_found",
    )?;
    refused(
        &cx.client.send(Method::PUT, owner, &one, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    for who in [cx.reader(), As::Nobody] {
        refused(
            &cx.client.get(who, "/api/v2/admin/intelligence")?,
            403,
            "owner_required",
        )?;
        refused(&cx.client.get(who, grants)?, 403, "owner_required")?;
        refused(&cx.client.put(who, &one, &body)?, 403, "owner_required")?;
    }
    Ok(())
}

fn reading_apps(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/me/reading-apps";
    let list = cx.client.get(cx.reader(), path)?.expect(200)?;
    let seeded = &list.json()?["passwords"];
    ensure!(
        seeded[0]["downloads"] == 2 && seeded[0]["recent"].as_array().map(Vec::len) == Some(2),
        "the seeded passwords: {seeded}"
    );
    let created = cx
        .client
        .post(cx.reader(), path, &json!({"label": "  Kobo  "}))?
        .expect(201)?;
    let id = text(&created.json()?["password"], "id")?;
    ensure!(
        created.json()?["password"]["label"] == "Kobo",
        "made: {}",
        created.json()?
    );
    for bad in [
        json!({"label": " "}),
        json!({"label": "x".repeat(61)}),
        json!({"label": "a\u{7}"}),
    ] {
        refused(&cx.client.post(cx.reader(), path, &bad)?, 422, "invalid_reading_app")?;
    }
    refused(
        &cx.client.post(cx.reader(), path, &json!({"name": "Kobo"}))?,
        400,
        "invalid_reading_app",
    )?;
    let mut made = vec![id.clone()];
    // Twenty in use at once: the seeded one, the one above and eighteen more.
    for n in 0..18 {
        let more = cx
            .client
            .post(cx.reader(), path, &json!({"label": format!("App {n}")}))?
            .expect(201)?;
        made.push(text(&more.json()?["password"], "id")?);
    }
    refused(
        &cx.client.post(cx.reader(), path, &json!({"label": "One more"}))?,
        429,
        "reading_app_limit",
    )?;
    for id in &made {
        cx.client.delete(cx.reader(), &format!("{path}/{id}"))?.expect(204)?;
    }
    // Revoking again changes nothing; another reader's or an unknown password isn't found.
    cx.client.delete(cx.reader(), &format!("{path}/{id}"))?.expect(204)?;
    refused(
        &cx.client.delete(cx.reader(), &format!("{path}/{MISSING}"))?,
        404,
        "reading_app_not_found",
    )?;
    let long = "a".repeat(65);
    refused(
        &cx.client.delete(cx.reader(), &format!("{path}/{long}"))?,
        404,
        "reading_app_not_found",
    )?;
    let cross = cx.client.send(
        Method::POST,
        cx.reader(),
        path,
        Some(&json!({"label": "x"})),
        &[NO_ORIGIN],
    )?;
    refused(&cross, 403, "untrusted_origin")?;
    refused(&cx.client.get(As::Nobody, path)?, 401, "sign_in_required")?;
    refused(
        &cx.client.get(As::Cookie("wordperch-reader=forged"), path)?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.post(As::Nobody, path, &json!({"label": "x"}))?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.delete(As::Nobody, &format!("{path}/{id}"))?,
        401,
        "sign_in_required",
    )?;
    Ok(())
}
