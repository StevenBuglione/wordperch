use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::body_refusals;
use super::{Context, Scenario, coded, refused};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;

pub(super) const ADMIN: &str = "/api/v2/admin/plugins";
const DEVELOPER: &str = "/api/v2/admin/plugin-developer";
const REGISTRIES: &str = "/api/v2/admin/plugin-registries";
pub(super) const VIEWS: &str = "/api/v2/plugin-views";
const GREETER: &str = "fixture.greeter";
pub(super) const VIEW_LAB: &str = "fixture.views";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a plugin's admin routes are the owner's",
            run: admin_refusals,
        },
        Scenario {
            name: "a plugin's reader routes refuse who may not use them",
            run: reader_refusals,
        },
        Scenario {
            name: "a plugin installs, answers, upgrades and goes",
            run: lifecycle,
        },
        Scenario {
            name: "a plugin's views keep to the catalog",
            run: views,
        },
        Scenario {
            name: "a plugin that fails or guards an endpoint",
            run: guarded,
        },
    ]
}

pub(super) fn owner(cx: &Context<'_>) -> String {
    cx.owner_cookie()
}

pub(super) fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("plugins-tv").is_none() {
        pair_tv(cx, cx.reader(), "plugins-tv", "plugins-tv-id")?;
    }
    cx.state.get("plugins-tv").context("no TV paired")
}

fn developer(cx: &Context<'_>, on: bool) -> anyhow::Result<Reply> {
    cx.client
        .put(As::Cookie(&owner(cx)), DEVELOPER, &json!({ "on": on }))?
        .expect(200)
}

fn upload(cx: &Context<'_>, name: &str) -> anyhow::Result<Reply> {
    developer(cx, true)?;
    let (bytes, media) = cx.plugin_package(name)?;
    cx.client.post_raw(As::Cookie(&owner(cx)), ADMIN, media, &bytes)
}

pub(super) fn install(cx: &Context<'_>, name: &str, id: &str, permissions: &[&str]) -> anyhow::Result<String> {
    let uploaded = upload(cx, name)?.expect(201)?;
    ensure!(
        uploaded.json()?.at("status") == "AWAITING_APPROVAL",
        "{name} uploaded as {}",
        uploaded.json()?
    );
    let approved = cx
        .client
        .post(
            As::Cookie(&owner(cx)),
            &format!("{ADMIN}/{id}/approve"),
            &json!({"permissions": permissions}),
        )?
        .expect(200)?;
    Ok(approved.json()?.at("status").as_str().unwrap_or_default().to_owned())
}

pub(super) fn remove(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    cx.client
        .delete(As::Cookie(&owner(cx)), &format!("{ADMIN}/{id}?deleteData=true"))?
        .expect(204)?;
    Ok(())
}

fn found(listed: &Value, id: &str) -> Value {
    let plugins = listed.at("plugins").as_array();
    plugins
        .and_then(|all| all.iter().find(|plugin| plugin.at("id") == id))
        .cloned()
        .unwrap_or_default()
}

fn admin_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let owner = As::Cookie(&owner);
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(who, ADMIN)?, 403, "owner_required")?;
        refused(&cx.client.get(who, REGISTRIES)?, 403, "owner_required")?;
        refused(
            &cx.client.post_raw(who, ADMIN, "application/octet-stream", b"x")?,
            403,
            "owner_required",
        )?;
    }
    let listed = cx.client.get(owner, ADMIN)?.expect(200)?;
    ensure!(
        found(listed.json()?, GREETER).is_null(),
        "plugins at the start: {}",
        listed.json()?
    );
    cx.client.get(owner, REGISTRIES)?.expect(200)?;
    refused(
        &cx.client.send_payload(
            Method::POST,
            owner,
            ADMIN,
            Payload::Raw("application/octet-stream", b"x"),
            &[NO_ORIGIN],
        )?,
        403,
        "untrusted_origin",
    )?;
    coded(&cx.client.post_raw(owner, ADMIN, "text/plain", b"x")?, 415)?;
    let refusal = cx
        .client
        .post_raw(owner, ADMIN, "application/octet-stream", b"not a plugin")?;
    refused(&refusal, 422, "invalid_plugin")?;
    let huge = vec![0_u8; 64 * 1024 * 1024 + 1];
    refused(
        &cx.client.post_raw(owner, ADMIN, "application/octet-stream", &huge)?,
        413,
        "request_too_large",
    )?;
    developer_refusals(cx, owner)?;
    unknown_plugin(cx, owner)?;
    registry_refusals(cx, owner)
}

fn developer_refusals(cx: &Context<'_>, owner: As<'_>) -> anyhow::Result<()> {
    for who in [As::Nobody, cx.reader()] {
        refused(
            &cx.client.put(who, DEVELOPER, &json!({"on": true}))?,
            403,
            "owner_required",
        )?;
    }
    let malformed = cx.client.put(owner, DEVELOPER, &json!({"on": "yes"}))?;
    refused(&malformed, 400, "invalid_plugin_request")?;
    let off = developer(cx, false)?;
    ensure!(
        *off.json()?.at("developer") == json!({"on": false, "kept": false}),
        "{}",
        off.json()?
    );
    let (bytes, media) = cx.plugin_package("greeter-v1")?;
    refused(&cx.client.post_raw(owner, ADMIN, media, &bytes)?, 422, "invalid_plugin")
}

fn unknown_plugin(cx: &Context<'_>, owner: As<'_>) -> anyhow::Result<()> {
    let base = format!("{ADMIN}/fixture.missing");
    body_refusals(
        cx,
        owner,
        &Method::POST,
        &format!("{base}/approve"),
        2048,
        "invalid_plugin_request",
    )?;
    for body in [
        json!({}),
        json!({"permissions": [], "extra": 1}),
        json!({"permissions": "storage"}),
    ] {
        refused(
            &cx.client.post(owner, &format!("{base}/approve"), &body)?,
            400,
            "invalid_plugin_request",
        )?;
    }
    refused(
        &cx.client
            .post(owner, &format!("{base}/approve"), &json!({"permissions": []}))?,
        404,
        "plugin_not_found",
    )?;
    for action in ["enable", "disable"] {
        refused(
            &cx.client.post(owner, &format!("{base}/{action}"), &json!({}))?,
            404,
            "plugin_not_found",
        )?;
        refused(
            &cx.client
                .send(Method::POST, owner, &format!("{base}/{action}"), None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
    }
    let settings = format!("{base}/settings");
    body_refusals(cx, owner, &Method::PUT, &settings, 32_768, "invalid_plugin_request")?;
    refused(
        &cx.client.put(owner, &settings, &json!({"values": {"a": 1}}))?,
        400,
        "invalid_plugin_request",
    )?;
    refused(
        &cx.client.put(owner, &settings, &json!({"values": {"a": "b"}}))?,
        404,
        "plugin_not_found",
    )?;
    refused(&cx.client.delete(owner, &base)?, 404, "plugin_not_found")?;
    refused(&cx.client.delete(cx.reader(), &base)?, 403, "owner_required")?;
    Ok(())
}

fn registry_refusals(cx: &Context<'_>, owner: As<'_>) -> anyhow::Result<()> {
    body_refusals(cx, owner, &Method::POST, REGISTRIES, 65_536, "invalid_registry")?;
    let plain = json!({"label": "Plain", "url": "http://registry.example/index.json", "publicKeys": []});
    let refusal = cx.client.post(owner, REGISTRIES, &plain)?;
    ensure!(refusal.status >= 400, "an http registry was added: {}", refusal.status);
    refused(
        &cx.client.post(
            owner,
            REGISTRIES,
            &json!({"label": "x", "url": "https://r.example/", "extra": 1}),
        )?,
        400,
        "invalid_registry",
    )?;
    let missing = format!("{REGISTRIES}/missing");
    refused(&cx.client.delete(owner, &missing)?, 404, "registry_not_found")?;
    coded(&cx.client.get(owner, &format!("{missing}/listing"))?, 404)?;
    let install = format!("{missing}/install");
    body_refusals(cx, owner, &Method::POST, &install, 16_384, "invalid_plugin_request")?;
    let request = json!({"plugin": GREETER, "version": "1.0.0", "permissions": []});
    coded(&cx.client.post(owner, &install, &request)?, 404)?;
    refused(
        &cx.client.get(cx.reader(), &format!("{missing}/listing"))?,
        403,
        "owner_required",
    )?;
    Ok(())
}

fn reader_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let tv = tv(cx)?;
    refused(
        &cx.client.get(As::Nobody, "/api/v2/me/plugins")?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.get(As::Cookie(&owner), "/api/v2/me/plugins")?,
        401,
        "sign_in_required",
    )?;
    let mine = cx.client.get(cx.reader(), "/api/v2/me/plugins")?.expect(200)?;
    ensure!(mine.json()?.is_object(), "{}", mine.json()?);
    let choice = "/api/v2/me/plugins/fixture.missing";
    body_refusals(cx, cx.reader(), &Method::PUT, choice, 2048, "invalid_plugin_request")?;
    coded(&cx.client.put(cx.reader(), choice, &json!({"on": true}))?, 404)?;
    refused(
        &cx.client.put(As::Nobody, choice, &json!({"on": true}))?,
        401,
        "sign_in_required",
    )?;
    let endpoint = format!("/api/v2/plugins/{GREETER}/api/hello/Ada");
    refused(&cx.client.get(As::Nobody, &endpoint)?, 401, "sign_in_required")?;
    for who in [cx.reader(), As::Cookie(&tv), As::Cookie(&owner)] {
        refused(&cx.client.get(who, &endpoint)?, 404, "plugin_endpoint_not_found")?;
    }
    refused(
        &cx.client
            .send(Method::POST, cx.reader(), &endpoint, Some(&json!({})), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    view_refusals(cx, &owner, &tv)?;
    let suggestions = format!("/api/v2/books/{}/suggestions", cx.book);
    refused(&cx.client.get(As::Nobody, &suggestions)?, 401, "sign_in_required")?;
    let found = cx.client.get(cx.reader(), &suggestions)?.expect(200)?;
    ensure!(*found.json()?.at("suggestions") == json!([]), "{}", found.json()?);
    refused(
        &cx.client.get(As::Nobody, "/api/v2/providers")?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.get(As::Cookie(&owner), "/api/v2/providers")?,
        401,
        "sign_in_required",
    )?;
    let providers = cx.client.get(cx.reader(), "/api/v2/providers")?.expect(200)?;
    ensure!(providers.json()? == &json!([]), "{}", providers.json()?);
    Ok(())
}

fn view_refusals(cx: &Context<'_>, owner: &str, tv: &str) -> anyhow::Result<()> {
    for slot in ["", "?slot=", "?slot=Home", "?slot=book-detail"] {
        refused(
            &cx.client.get(cx.reader(), &format!("{VIEWS}{slot}"))?,
            422,
            "invalid_view_slot",
        )?;
    }
    refused(
        &cx.client.get(As::Nobody, &format!("{VIEWS}?slot=home"))?,
        401,
        "sign_in_required",
    )?;
    for who in [cx.reader(), As::Cookie(tv), As::Cookie(owner)] {
        let shown = cx.client.get(who, &format!("{VIEWS}?slot=home"))?.expect(200)?;
        ensure!(*shown.json()?.at("views") == json!([]), "{}", shown.json()?);
    }
    refused(
        &cx.client.get(cx.reader(), &format!("{VIEWS}?slot=book_detail"))?,
        404,
        "book_not_found",
    )?;
    let detail = format!("{VIEWS}?slot=book_detail&book={}", cx.book);
    refused(&cx.client.get(As::Cookie(owner), &detail)?, 401, "sign_in_required")?;
    cx.client.get(cx.reader(), &detail)?.expect(200)?;
    cx.client.get(As::Cookie(tv), &detail)?.expect(200)?;
    let action = format!("{VIEWS}/{VIEW_LAB}/counter/actions");
    body_refusals(cx, cx.reader(), &Method::POST, &action, 16_384, "invalid_view_action")?;
    refused(
        &cx.client
            .post(As::Nobody, &action, &json!({"slot": "settings", "action": "add"}))?,
        401,
        "sign_in_required",
    )?;
    for body in [
        json!({"slot": "attic", "action": "add"}),
        json!({"slot": "settings", "action": "Add"}),
        json!({"slot": "settings", "action": "a".repeat(41)}),
        json!({"slot": "settings", "action": "add", "value": "v".repeat(201)}),
        json!({"slot": "reader", "action": "add", "href": "h".repeat(513)}),
    ] {
        refused(
            &cx.client.post(cx.reader(), &action, &body)?,
            422,
            "invalid_view_action",
        )?;
    }
    refused(
        &cx.client.post(
            cx.reader(),
            &action,
            &json!({"slot": "settings", "action": "add", "x": 1}),
        )?,
        400,
        "invalid_view_action",
    )?;
    refused(
        &cx.client
            .post(cx.reader(), &action, &json!({"slot": "settings", "action": "add"}))?,
        404,
        "plugin_view_not_found",
    )
}

fn switched(cx: &Context<'_>, owner: &str, hello: &str) -> anyhow::Result<()> {
    let settings = format!("{ADMIN}/{GREETER}/settings");
    cx.client
        .put(As::Cookie(owner), &settings, &json!({"values": {}}))?
        .expect(200)?;
    let off = cx
        .client
        .post(As::Cookie(owner), &format!("{ADMIN}/{GREETER}/disable"), &json!({}))?;
    ensure!(
        off.expect(200)?.json()?.at("status") == "DISABLED",
        "greeter didn't turn off"
    );
    refused(&cx.client.get(cx.reader(), hello)?, 404, "plugin_endpoint_not_found")?;
    let on = cx
        .client
        .post(As::Cookie(owner), &format!("{ADMIN}/{GREETER}/enable"), &json!({}))?;
    ensure!(
        on.expect(200)?.json()?.at("status") == "ACTIVE",
        "greeter didn't turn on"
    );
    cx.client.get(cx.reader(), hello)?.expect(200)?;
    Ok(())
}

fn lifecycle(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let tv = tv(cx)?;
    let hello = format!("/api/v2/plugins/{GREETER}/api/hello/Ada");
    let uploaded = upload(cx, "greeter-v1")?.expect(201)?;
    ensure!(
        uploaded.json()?.at("status") == "AWAITING_APPROVAL",
        "{}",
        uploaded.json()?
    );
    refused(&cx.client.get(cx.reader(), &hello)?, 404, "plugin_endpoint_not_found")?;
    super::readers::counts_waiting_plugin(cx)?;
    let approve = format!("{ADMIN}/{GREETER}/approve");
    let wrong = cx.client.post(
        As::Cookie(&owner),
        &approve,
        &json!({"permissions": ["network:example.com"]}),
    )?;
    refused(&wrong, 422, "invalid_plugin_request")?;
    let approved = cx
        .client
        .post(As::Cookie(&owner), &approve, &json!({"permissions": ["storage"]}))?
        .expect(200)?;
    ensure!(approved.json()?.at("status") == "ACTIVE", "{}", approved.json()?);
    for who in [cx.reader(), As::Cookie(&tv), As::Cookie(&owner)] {
        cx.client.get(who, &hello)?.expect(200)?;
        cx.client.get(who, &format!("{hello}?b=2&a=1&b=3"))?.expect(200)?;
        let shown = cx.client.get(who, &format!("{VIEWS}?slot=home"))?.expect(200)?;
        ensure!(
            shown.json()?.at("views").at(0).at("view") == "greeting",
            "{}",
            shown.json()?
        );
    }
    for missing in ["hello", "hello/Ada/again", "Hello/Ada"] {
        refused(
            &cx.client
                .get(cx.reader(), &format!("/api/v2/plugins/{GREETER}/api/{missing}"))?,
            404,
            "plugin_endpoint_not_found",
        )?;
    }
    refused(
        &cx.client.post(cx.reader(), &hello, &json!({}))?,
        404,
        "plugin_endpoint_not_found",
    )?;
    switched(cx, &owner, &hello)?;
    let stopped = developer(cx, false)?;
    let stopped = found(stopped.json()?, GREETER);
    ensure!(
        stopped.at("status") == "DISABLED" && *stopped.at("reviewed") == json!(false),
        "{stopped}"
    );
    refused(&cx.client.get(cx.reader(), &hello)?, 404, "plugin_endpoint_not_found")?;
    developer(cx, true)?;
    cx.client.get(cx.reader(), &hello)?.expect(200)?;
    let upgraded = upload(cx, "greeter-v2")?.expect(201)?;
    ensure!(upgraded.json()?.at("status") == "ACTIVE", "{}", upgraded.json()?);
    let answer = cx.client.get(cx.reader(), &hello)?.expect(200)?;
    ensure!(answer.json()?.at("version") == 2, "{}", answer.json()?);
    cx.client.get(As::Cookie(&owner), ADMIN)?.expect(200)?;
    remove(cx, GREETER)?;
    refused(&cx.client.get(cx.reader(), &hello)?, 404, "plugin_endpoint_not_found")?;
    refused(
        &cx.client.delete(As::Cookie(&owner), &format!("{ADMIN}/{GREETER}"))?,
        404,
        "plugin_not_found",
    )?;
    let listed = cx.client.get(As::Cookie(&owner), ADMIN)?.expect(200)?;
    ensure!(found(listed.json()?, GREETER).is_null(), "{}", listed.json()?);
    Ok(())
}

fn act(cx: &Context<'_>, who: As<'_>, view: &str, body: &Value) -> anyhow::Result<Reply> {
    cx.client.post(who, &format!("{VIEWS}/{VIEW_LAB}/{view}/actions"), body)
}

fn counter_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    refused(
        &act(
            cx,
            cx.reader(),
            "counter",
            &json!({"slot": "settings", "action": "break"}),
        )?,
        502,
        "plugin_failed",
    )?;
    refused(
        &act(
            cx,
            cx.reader(),
            "counter",
            &json!({"slot": "settings", "action": "fly"}),
        )?,
        422,
        "undeclared_view_action",
    )?;
    refused(
        &act(cx, cx.reader(), "counter", &json!({"slot": "home", "action": "add"}))?,
        404,
        "plugin_view_not_found",
    )?;
    Ok(())
}

fn views(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let tv = tv(cx)?;
    ensure!(
        install(cx, "view-lab", VIEW_LAB, &[])? == "ACTIVE",
        "view lab didn't start"
    );
    let settings = format!("{VIEWS}?slot=settings");
    for (who, count) in [(cx.reader(), 1), (As::Cookie(&tv), 1), (As::Cookie(&owner), 2)] {
        let shown = cx.client.get(who, &settings)?.expect(200)?;
        let views = shown.json()?.at("views").as_array().map_or(0, Vec::len);
        ensure!(views == count, "{count} views expected: {}", shown.json()?);
    }
    let add = json!({"slot": "settings", "action": "add"});
    for who in [cx.reader(), As::Cookie(&tv), As::Cookie(&owner)] {
        act(cx, who, "counter", &add)?.expect(200)?;
    }
    counter_refusals(cx)?;
    let go = json!({"slot": "settings", "action": "go"});
    refused(&act(cx, cx.reader(), "owner", &go)?, 403, "owner_required")?;
    refused(&act(cx, As::Cookie(&tv), "owner", &go)?, 403, "owner_required")?;
    act(cx, As::Cookie(&owner), "owner", &go)?.expect(200)?;
    refused(
        &act(
            cx,
            As::Cookie(&owner),
            "unsafe",
            &json!({"slot": "settings", "action": "go"}),
        )?,
        422,
        "undeclared_view_action",
    )?;
    let place = format!("{VIEWS}?slot=reader&book={}&href=chapter-1.xhtml", cx.book);
    for who in [cx.reader(), As::Cookie(&tv)] {
        let shown = cx.client.get(who, &place)?.expect(200)?;
        let text = shown
            .json()?
            .at("views")
            .at(0)
            .at("node")
            .at("children")
            .at(0)
            .at("text")
            .clone();
        ensure!(text == "title=withheld", "{}", shown.json()?);
    }
    refused(&cx.client.get(As::Cookie(&owner), &place)?, 401, "sign_in_required")?;
    refused(
        &cx.client.get(cx.reader(), &format!("{VIEWS}?slot=reader"))?,
        404,
        "book_not_found",
    )?;
    let elsewhere = json!({"slot": "reader", "action": "go", "book": cx.book, "href": "chapter-2.xhtml"});
    refused(
        &act(cx, cx.reader(), "where", &elsewhere)?,
        422,
        "undeclared_view_action",
    )?;
    remove(cx, VIEW_LAB)
}

fn guarded(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let tv = tv(cx)?;
    ensure!(
        install(cx, "broken", "fixture.broken", &[])? == "FAILED",
        "broken started"
    );
    let listed = cx.client.get(As::Cookie(&owner), ADMIN)?.expect(200)?;
    ensure!(
        found(listed.json()?, "fixture.broken").at("problem").is_string(),
        "{}",
        listed.json()?
    );
    remove(cx, "fixture.broken")?;
    let status = install(cx, "boundary-lab", "fixture.boundary", &["network:127.0.0.1"])?;
    ensure!(status == "ACTIVE", "boundary lab is {status}");
    let guarded = "/api/v2/plugins/fixture.boundary/api/owner";
    for who in [cx.reader(), As::Cookie(&tv)] {
        refused(&cx.client.get(who, guarded)?, 403, "owner_required")?;
    }
    let answer = cx.client.get(As::Cookie(&owner), guarded)?.expect(200)?;
    ensure!(answer.json()? == &json!("for the owner"), "{}", answer.json()?);
    let suggestions = format!("/api/v2/books/{}/suggestions", cx.book);
    let found = cx.client.get(cx.reader(), &suggestions)?.expect(200)?;
    ensure!(*found.json()?.at("suggestions") == json!([]), "{}", found.json()?);
    remove(cx, "fixture.boundary")
}
