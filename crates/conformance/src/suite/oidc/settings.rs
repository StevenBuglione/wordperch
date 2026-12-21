use anyhow::ensure;
use reqwest::Method;
use serde_json::json;

use super::{CALLBACK, LOGOUT, Provider, READER_GROUP, START, no_store};
use crate::client::As;
use crate::json::Lookup as _;
use crate::suite::{Context, coded};

fn shown(cx: &Context<'_>, p: &Provider<'_>, owner: As<'_>) -> anyhow::Result<()> {
    let page = cx.client.get(owner, "/api/v2/admin/sign-in")?.expect(200)?;
    no_store(&page)?;
    let body = page.json()?;
    let callback = format!("{}{CALLBACK}", cx.client.origin);
    let expected = [
        ("source", json!("admin")),
        ("issuer", json!(p.oidc.issuer)),
        ("clientId", json!(p.oidc.client_id)),
        ("name", json!(p.oidc.name)),
        ("hasSecret", json!(true)),
        ("adminGroups", json!([p.oidc.admin_group])),
        ("readerGroups", json!([])),
        ("redirectUri", json!(callback)),
        ("logoutUri", json!(format!("{}{LOGOUT}", cx.client.origin))),
        ("passwordSignIn", json!(true)),
        ("passwordSignInForced", json!(false)),
    ];
    for (key, value) in expected {
        ensure!(*body.at(key) == value, "{key} is {}, not {value}", body.at(key));
    }
    ensure!(body.get("clientSecret").is_none(), "the client secret left the server");
    ensure!(coded(&cx.client.get(cx.reader(), "/api/v2/admin/sign-in")?, 403)? == "owner_required");
    ensure!(coded(&cx.client.get(As::Nobody, "/api/v2/admin/sign-in")?, 403)? == "owner_required");
    let methods = cx.client.get(As::Nobody, "/api/v2/auth/methods")?.expect(200)?;
    ensure!(
        *methods.json()? == json!({"wordPerch": true, "kavita": true, "oidc": {"name": p.oidc.name}}),
        "methods: {}",
        methods.json()?
    );
    Ok(())
}

pub(super) fn settings(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let cookie = cx.owner_cookie();
    let owner = || As::Cookie(&cookie);
    shown(cx, &p, owner())?;

    let elsewhere = cx.client.send(
        Method::PUT,
        owner(),
        "/api/v2/admin/sign-in",
        Some(&p.settings(true)),
        &[("Origin", "https://elsewhere.example")],
    )?;
    ensure!(coded(&elsewhere, 403)? == "untrusted_origin");
    let mut wrong = p.settings(false);
    wrong.put("issuer", json!("ftp://provider.invalid"))?;
    ensure!(coded(&cx.client.put(owner(), "/api/v2/admin/sign-in", &wrong)?, 422)? == "oidc_misconfigured");

    let off = cx
        .client
        .put(owner(), "/api/v2/admin/sign-in/password", &json!({"on": false}))?
        .expect(200)?;
    ensure!(off.json()?.at("passwordSignIn") == false, "password sign-in stayed on");
    let methods = cx.client.get(As::Nobody, "/api/v2/auth/methods")?.expect(200)?;
    ensure!(
        methods.json()?.at("kavita") == false,
        "methods still offer Kavita: {}",
        methods.json()?
    );
    ensure!(coded(&cx.client.delete(owner(), "/api/v2/admin/sign-in")?, 409)? == "password_sign_in_required");
    cx.client
        .put(owner(), "/api/v2/admin/sign-in/password", &json!({"on": true}))?
        .expect(200)?;

    let duplicate = json!([{"group": READER_GROUP}, {"group": READER_GROUP}]);
    ensure!(
        coded(
            &cx.client.put(owner(), "/api/v2/admin/sign-in/groups", &duplicate)?,
            422
        )? == "invalid_permissions"
    );
    let groups = cx
        .client
        .put(
            owner(),
            "/api/v2/admin/sign-in/groups",
            &json!([{"group": READER_GROUP, "download": false}]),
        )?
        .expect(200)?;
    let saved = groups.json()?.at("groups");
    ensure!(
        *saved
            == json!([{"group": READER_GROUP, "libraries": null, "download": false, "upload": true,
                       "metadata": true, "intelligence": true}]),
        "groups: {saved}"
    );
    Ok(())
}

pub(super) fn removal(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let removed = cx
        .client
        .delete(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/sign-in")?
        .expect(200)?;
    let body = removed.json()?;
    ensure!(
        body.at("source").is_null() && body.at("issuer").is_null() && body.at("hasSecret") == false,
        "the provider stayed: {body}"
    );
    ensure!(
        coded(
            &cx.client.put(
                As::Cookie(&cx.owner_cookie()),
                "/api/v2/admin/sign-in/password",
                &json!({"on": false})
            )?,
            409
        )? == "oidc_required"
    );
    let methods = cx.client.get(As::Nobody, "/api/v2/auth/methods")?.expect(200)?;
    ensure!(
        *methods.json()? == json!({"wordPerch": true, "kavita": true, "oidc": null}),
        "methods: {}",
        methods.json()?
    );
    ensure!(coded(&cx.client.get(As::Nobody, START)?, 404)? == "oidc_not_configured");
    let mine = cx.client.get(cx.reader(), "/api/v2/me/sign-in")?.expect(200)?;
    ensure!(
        *mine.json()? == json!({"kavita": true, "oidc": null, "linked": null}),
        "me/sign-in: {}",
        mine.json()?
    );

    let saved = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            "/api/v2/admin/sign-in",
            &p.settings(true),
        )?
        .expect(200)?;
    ensure!(saved.json()?.at("hasSecret") == true && saved.json()?.at("source") == "admin");
    let kept = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            "/api/v2/admin/sign-in",
            &p.settings(false),
        )?
        .expect(200)?;
    ensure!(
        kept.json()?.at("hasSecret") == true,
        "saving without a secret dropped it"
    );
    let methods = cx.client.get(As::Nobody, "/api/v2/auth/methods")?.expect(200)?;
    ensure!(methods.json()?.at("oidc").at("name") == p.oidc.name.as_str());
    Ok(())
}
