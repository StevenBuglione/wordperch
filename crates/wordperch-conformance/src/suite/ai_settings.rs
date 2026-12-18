//! Settings → AI without running a model (#268, M8 slice 2): the owner's server settings and Intelligence usage, the
//! reader's receipts with OpenRouter's "Check again", a book kept away from remote models, and spending consents.
//!
//! `tests/integration/serve.py` seeds the receipts (`settings_rows`): OpenRouter requests of unknown charge whose
//! records the scenarios answer through the stand-in (`tests/integration/router.py`), one confirmed, one through
//! `OpenAI`, and a consent for `OpenAI`'s API. The vault scenarios (`suite::vault`) leave the stand-in's key linked; the
//! receipts remove it, turn readers' OpenRouter off again and leave every setting as they found it.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::signed_out;
use super::vault::{GOOD, LIST, credential};
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN};
use crate::receivers::Stand;

const SETTINGS: &str = "/api/v2/admin/settings";
const USAGE: &str = "/api/v2/me/intelligence/usage";
const MODEL: &str = "synthetic/lantern-small:free";
const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const ELSEWHERE: (&str, &str) = ("X-WordPerch-Reader", "someone-else");

fn seeded(n: u8) -> String {
    format!("5eed8000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the owner's server settings",
            run: server_settings,
        },
        Scenario {
            name: "readers' OpenRouter is the owner's to turn on",
            run: open_code,
        },
        Scenario {
            name: "receipts are checked again with OpenRouter",
            run: receipts,
        },
        Scenario {
            name: "a reader settles a receipt OpenRouter can't",
            run: resolve,
        },
        Scenario {
            name: "a book is kept from remote models",
            run: book_privacy,
        },
        Scenario {
            name: "spending consents",
            run: consents,
        },
        Scenario {
            name: "the owner reads every reader's usage",
            run: owner_usage,
        },
    ]
}

fn owner(cx: &Context<'_>) -> String {
    cx.owner_cookie()
}

fn change(cx: &Context<'_>, body: &Value) -> anyhow::Result<crate::client::Reply> {
    cx.client.put(As::Cookie(&owner(cx)), SETTINGS, body)
}

fn server_settings(cx: &Context<'_>) -> anyhow::Result<()> {
    let before = cx.client.get(As::Cookie(&owner(cx)), SETTINGS)?.expect(200)?;
    let before = before.json()?.clone();
    refused(&cx.client.get(cx.reader(), SETTINGS)?, 403, "owner_required")?;
    refused(&cx.client.get(As::Nobody, SETTINGS)?, 403, "owner_required")?;
    let renamed = change(cx, &json!({"name": " Den\tLibrary  ", "offlineCacheGb": 20}))?.expect(200)?;
    ensure!(
        renamed.json()?["name"] == "Den Library" && renamed.json()?["offlineCacheGb"] == 20,
        "{:?}",
        renamed.body
    );
    for bad in [
        json!({"name": ""}),
        json!({"name": "n".repeat(61)}),
        json!({"name": "Den\u{7}"}),
        json!({"offlineCacheGb": -1}),
        json!({"offlineCacheGb": 7}),
        json!({"offlineCacheGb": 100_000}),
    ] {
        refused(&change(cx, &bad)?, 400, "invalid_settings")?;
    }
    for odd in [json!({"lending": "yes"}), json!({"extra": true}), json!([])] {
        let reply = change(cx, &odd)?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    // The owner's session is no reader's, so it can't name itself the Codex operator.
    refused(
        &change(cx, &json!({"codexOperator": true}))?,
        409,
        "codex_operator_reader_required",
    )?;
    refused(
        &change(cx, &json!({"codexVoice": true}))?,
        409,
        "codex_voice_operator_required",
    )?;
    let body = json!({"name": "Elsewhere"});
    refused(
        &cx.client
            .send(Method::PUT, As::Cookie(&owner(cx)), SETTINGS, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(&cx.client.put(cx.reader(), SETTINGS, &body)?, 403, "owner_required")?;
    refused(&cx.client.put(As::Nobody, SETTINGS, &body)?, 403, "owner_required")?;
    let restore = json!({"name": before["name"], "offlineCacheGb": before["offlineCacheGb"],
        "claudeReaders": before["claudeReaders"], "codexVoice": false});
    let after = change(cx, &restore)?.expect(200)?;
    ensure!(after.json()? == &before, "{:?} after {before}", after.body);
    Ok(())
}

/// What `GET /me/ai` offers the reader: the server's routes, rebuilt when the settings change.
fn offered(cx: &Context<'_>) -> anyhow::Result<Value> {
    Ok(cx
        .client
        .get(cx.reader(), "/api/v2/me/ai")?
        .expect(200)?
        .json()?
        .clone())
}

fn open_code(cx: &Context<'_>) -> anyhow::Result<()> {
    let off = offered(cx)?;
    // Readers' OpenRouter runs free models only.
    refused(
        &change(
            cx,
            &json!({"readerOpenCode": {"on": true, "freeModel": "synthetic/paid"}}),
        )?,
        400,
        "invalid_settings",
    )?;
    let on = change(cx, &json!({"readerOpenCode": {"on": true, "freeModel": MODEL}}))?.expect(200)?;
    ensure!(
        on.json()?["readerOpenCode"] == json!({"on": true, "freeModel": MODEL, "fixed": false}),
        "{:?}",
        on.body
    );
    let now_on = offered(cx)?;
    ensure!(
        now_on != off,
        "turning readers' OpenRouter on changed nothing they see: {now_on}"
    );
    let half = change(cx, &json!({"readerOpenCode": {"freeModel": MODEL}}))?;
    ensure!(half.status == 200 || half.status >= 400, "{}", half.status);
    Ok(())
}

fn stand(cx: &Context<'_>) -> anyhow::Result<Stand> {
    Stand::new(cx.descriptor.receivers.as_ref().context("no stand-ins")?)
}

fn generation(reference: &str) -> String {
    format!("/openrouter/api/v1/generation?id={reference}")
}

fn receipt(cx: &Context<'_>, n: u8) -> anyhow::Result<Value> {
    let reply = cx
        .client
        .get(cx.reader(), &format!("{USAGE}/{}", seeded(n)))?
        .expect(200)?;
    Ok(reply.json()?.clone())
}

fn receipts(cx: &Context<'_>) -> anyhow::Result<()> {
    let stand = stand(cx)?;
    stand.clear("/openrouter/")?;
    let record = json!({"data": {"id": "gen-5eed8000billed", "model": MODEL, "total_cost": 0.000_123_4,
        "native_tokens_prompt": 812, "native_tokens_completion": 96, "usage": 0.000_123_4}});
    stand.answer(&generation("gen-5eed8000billed"), 200, &record.to_string(), 1)?;
    let billed = receipt(cx, 1)?;
    ensure!(
        billed["charge"] == "confirmed" && billed["cost"] == 124 && billed["inputTokens"] == 812,
        "{billed}"
    );
    let asked = stand.requests("/openrouter/")?;
    ensure!(
        asked.len() == 1 && asked[0].header("authorization") == Some(&*format!("Bearer {GOOD}")),
        "{asked:?}"
    );
    // No record, a name OpenRouter never gives, OpenAI's and one settled already: nothing is asked or changed.
    for n in [2, 4, 5, 6] {
        let seen = receipt(cx, n)?;
        ensure!(n == 6 || seen["charge"] == "unknown", "{seen}");
    }
    ensure!(
        stand.requests("/openrouter/")?.len() == 2,
        "only the record kept is asked"
    );
    // A key OpenRouter refuses is to be linked again.
    stand.answer(&generation("gen-5eed8000refused"), 401, r#"{"error":{"code":401}}"#, 1)?;
    ensure!(receipt(cx, 3)?["charge"] == "unknown", "a refused key");
    let list = cx.client.get(cx.reader(), LIST)?.expect(200)?;
    let key = credential(list.json()?, "openrouter").context("the key")?;
    ensure!(key["state"] == "needs_relink", "{key}");
    receipt_refusals(cx)?;
    // Without readers' OpenRouter nothing is asked.
    change(cx, &json!({"readerOpenCode": {"on": false, "freeModel": MODEL}}))?.expect(200)?;
    stand.clear("/openrouter/")?;
    ensure!(receipt(cx, 2)?["charge"] == "unknown", "an unknown charge");
    ensure!(stand.requests("/openrouter/")?.is_empty(), "OpenRouter was asked");
    cx.client
        .delete(cx.reader(), &format!("{LIST}/{}", text(key, "handle")?))?
        .expect(204)?;
    Ok(())
}

fn receipt_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    for id in [
        MISSING.to_owned(),
        "r".repeat(65),
        "5eed7000-0000-4000-8000-000000000021x".to_owned(),
    ] {
        refused(
            &cx.client.get(cx.reader(), &format!("{USAGE}/{id}"))?,
            404,
            "intelligence_receipt_not_found",
        )?;
    }
    for path in [USAGE.to_owned(), format!("{USAGE}/{}", seeded(1))] {
        signed_out(cx, &Method::GET, &path, None)?;
        refused(&cx.client.get(As::Cookie(&owner(cx)), &path)?, 401, "sign_in_required")?;
        let other = cx.client.send(Method::GET, cx.reader(), &path, None, &[ELSEWHERE])?;
        refused(&other, 403, "checkpoint_reader_changed")?;
    }
    let list = cx.client.get(cx.reader(), USAGE)?.expect(200)?;
    ensure!(list.json()?.is_array(), "{:?}", list.body);
    Ok(())
}

fn resolve(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{USAGE}/{}", seeded(2));
    let body = json!({"notCharged": true});
    refused(
        &cx.client
            .send(Method::PUT, cx.reader(), &path, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::PUT, &path, Some(&body))?;
    refused(
        &cx.client
            .send(Method::PUT, cx.reader(), &path, Some(&body), &[ELSEWHERE])?,
        403,
        "checkpoint_reader_changed",
    )?;
    for odd in [
        json!({"notCharged": "yes"}),
        json!({"notCharged": true, "extra": 1}),
        json!({}),
    ] {
        let reply = cx.client.put(cx.reader(), &path, &odd)?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    let settled = cx.client.put(cx.reader(), &path, &body)?.expect(200)?;
    ensure!(settled.json()?["resolution"] == "not_charged", "{:?}", settled.body);
    // Settled again, or taken back: the answer is the reader's until OpenRouter has a record.
    let back = cx
        .client
        .put(cx.reader(), &path, &json!({"notCharged": false}))?
        .expect(200)?;
    ensure!(back.json()?["resolution"].is_null(), "{:?}", back.body);
    cx.client.put(cx.reader(), &path, &body)?.expect(200)?;
    let confirmed = format!("{USAGE}/{}", seeded(6));
    refused(
        &cx.client.put(cx.reader(), &confirmed, &body)?,
        409,
        "intelligence_conflict",
    )?;
    let not_charged = cx.client.put(
        cx.reader(),
        &format!("{USAGE}/{}", seeded(5)),
        &json!({"notCharged": false}),
    )?;
    ensure!(matches!(not_charged.status, 200 | 400 | 409), "{}", not_charged.status);
    for id in [MISSING.to_owned(), "r".repeat(65)] {
        let reply = cx.client.put(cx.reader(), &format!("{USAGE}/{id}"), &body)?;
        ensure!(reply.status >= 400, "{id}: {}", reply.status);
    }
    Ok(())
}

fn book_privacy(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/me/books/{}/intelligence", cx.book);
    let private = cx
        .client
        .put(cx.reader(), &path, &json!({"revision": 0, "private": true}))?
        .expect(200)?;
    ensure!(
        private.json()? == &json!({"revision": 1, "private": true}),
        "{:?}",
        private.body
    );
    refused(
        &cx.client
            .put(cx.reader(), &path, &json!({"revision": 0, "private": false}))?,
        409,
        "intelligence_conflict",
    )?;
    let body = json!({"revision": 1, "private": false});
    refused(
        &cx.client
            .send(Method::PUT, cx.reader(), &path, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::PUT, &path, Some(&body))?;
    refused(
        &cx.client
            .send(Method::PUT, cx.reader(), &path, Some(&body), &[ELSEWHERE])?,
        403,
        "checkpoint_reader_changed",
    )?;
    refused(
        &cx.client
            .put(cx.reader(), &format!("/api/v2/me/books/{MISSING}/intelligence"), &body)?,
        404,
        "book_not_found",
    )?;
    for odd in [
        json!({"private": true}),
        json!({"revision": 1, "private": false, "x": 1}),
    ] {
        let reply = cx.client.put(cx.reader(), &path, &odd)?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    denied(cx, &path, &body)?;
    let public = cx.client.put(cx.reader(), &path, &body)?.expect(200)?;
    ensure!(
        public.json()? == &json!({"revision": 2, "private": false}),
        "{:?}",
        public.body
    );
    Ok(())
}

/// Without the Intelligence permission the book's setting is refused before the Origin is read.
fn denied(cx: &Context<'_>, path: &str, body: &Value) -> anyhow::Result<()> {
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let off = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner(cx)), &page, &off)?.expect(200)?;
    let refusals = (|| {
        refused(&cx.client.put(cx.reader(), path, body)?, 403, "permission_denied")?;
        let cross = cx
            .client
            .send(Method::PUT, cx.reader(), path, Some(body), &[NO_ORIGIN])?;
        refused(&cross, 403, "permission_denied")?;
        // Receipts and consents need no permission.
        cx.client.get(cx.reader(), USAGE)?.expect(200)?;
        cx.client
            .get(cx.reader(), "/api/v2/me/ai/openrouter/consent")?
            .expect(200)?;
        Ok::<_, anyhow::Error>(())
    })();
    cx.client.delete(As::Cookie(&owner(cx)), &page)?.expect(200)?;
    refusals
}

fn consents(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/me/ai/openrouter/consent";
    let terms = cx.client.get(cx.reader(), path)?.expect(200)?;
    ensure!(terms.json()?["consent"].is_null(), "{:?}", terms.body);
    let openai = cx
        .client
        .get(cx.reader(), "/api/v2/me/ai/openai/consent")?
        .expect(200)?;
    ensure!(openai.json()?["consent"]["revision"] == 1, "{:?}", openai.body);
    for bad in [
        json!({}),
        json!({"perTask": 0, "daily": 10}),
        json!({"perTask": 2_000_000, "daily": 2_000_000}),
        json!({"perTask": 500, "daily": 100}),
        json!({"perTask": 500}),
    ] {
        refused(
            &cx.client.put(cx.reader(), path, &bad)?,
            422,
            "intelligence_spend_invalid",
        )?;
    }
    refused(
        &cx.client.put(
            cx.reader(),
            "/api/v2/me/ai/openai/consent",
            &json!({"perTask": 5, "daily": 5}),
        )?,
        422,
        "intelligence_spend_invalid",
    )?;
    let accepted = cx
        .client
        .put(cx.reader(), path, &json!({"perTask": 20_000, "daily": 200_000}))?
        .expect(200)?;
    ensure!(accepted.json()?["revision"] == 1, "{:?}", accepted.body);
    refused(
        &cx.client
            .put(cx.reader(), path, &json!({"perTask": 20_000, "daily": 200_000}))?,
        409,
        "intelligence_conflict",
    )?;
    let raised = cx
        .client
        .put(
            cx.reader(),
            path,
            &json!({"perTask": 30_000, "daily": 300_000, "revision": 1}),
        )?
        .expect(200)?;
    ensure!(raised.json()?["revision"] == 2, "{:?}", raised.body);
    refused(
        &cx.client
            .put(cx.reader(), path, &json!({"perTask": 1, "daily": 1, "revision": 1}))?,
        409,
        "intelligence_conflict",
    )?;
    consent_refusals(cx, path)?;
    cx.client.delete(cx.reader(), path)?.expect(204)?;
    cx.client.delete(cx.reader(), path)?.expect(204)?;
    let after = cx.client.get(cx.reader(), path)?.expect(200)?;
    ensure!(after.json()? == terms.json()?, "{:?}", after.body);
    Ok(())
}

fn consent_refusals(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let body = json!({"perTask": 1, "daily": 1});
    for method in [Method::GET, Method::PUT, Method::DELETE] {
        let sent = (method == Method::PUT).then_some(&body);
        let unknown = cx
            .client
            .send(method.clone(), cx.reader(), "/api/v2/me/ai/claude/consent", sent, &[])?;
        refused(&unknown, 404, "ai_provider_not_found")?;
        refused(
            &cx.client.send(method.clone(), As::Nobody, path, sent, &[])?,
            401,
            "sign_in_required",
        )?;
        refused(
            &cx.client
                .send(method.clone(), As::Cookie("wordperch-display=forged"), path, sent, &[])?,
            403,
            "ai_sign_in_on_tv",
        )?;
        refused(
            &cx.client
                .send(method.clone(), As::Cookie("wordperch-reader=forged"), path, sent, &[])?,
            401,
            "sign_in_required",
        )?;
        if method != Method::GET {
            refused(
                &cx.client.send(method, cx.reader(), path, sent, &[NO_ORIGIN])?,
                403,
                "untrusted_origin",
            )?;
        }
    }
    let odd = cx
        .client
        .put(cx.reader(), path, &json!({"perTask": 1, "daily": 1, "x": 1}))?;
    ensure!(odd.status >= 400, "{}", odd.status);
    Ok(())
}

fn owner_usage(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/admin/intelligence/usage";
    let all = cx.client.get(As::Cookie(&owner(cx)), path)?.expect(200)?;
    ensure!(all.json()?.as_array().is_some_and(|r| !r.is_empty()), "{:?}", all.body);
    refused(&cx.client.get(cx.reader(), path)?, 403, "owner_required")?;
    refused(&cx.client.get(As::Nobody, path)?, 403, "owner_required")?;
    Ok(())
}
