use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, bail, ensure};
use reqwest::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION, SET_COOKIE};
use reqwest::{Method, Url};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Value, json};

use super::{Context, Scenario, coded, text};
use crate::Oidc;
use crate::client::{As, Reply};
use crate::json::Lookup as _;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "oidc: the owner's sign-in settings",
            run: settings,
        },
        Scenario {
            name: "oidc: removing and restoring the provider",
            run: removal,
        },
        Scenario {
            name: "oidc: a verified email links a reader at first sign-in",
            run: email_link,
        },
        Scenario {
            name: "oidc: the administrator group signs in the owner",
            run: owner_group,
        },
        Scenario {
            name: "oidc: a callback must come back to the browser that started it",
            run: callbacks,
        },
        Scenario {
            name: "oidc: a signed-in reader links and unlinks an account",
            run: linking,
        },
        Scenario {
            name: "oidc: back-channel logout",
            run: back_channel,
        },
    ]
}

const START: &str = "/api/v2/auth/oidc/start";
const CALLBACK: &str = "/api/v2/auth/oidc/callback";
const LOGOUT: &str = "/api/v2/auth/oidc/backchannel-logout";
const BINDING_PATH_ATTRIBUTE: &str = "Path=/api/v2/auth/oidc";
const BINDING: &str = "wordperch-oidc";
const READER_EMAIL: &str = "conformance-reader@example.test";
const READER_GROUP: &str = "conformance-readers";

struct Provider<'a> {
    oidc: &'a Oidc,
    http: reqwest::blocking::Client,
}

impl<'a> Provider<'a> {
    fn of(cx: &Context<'a>) -> anyhow::Result<Option<Self>> {
        let Some(oidc) = cx.descriptor.oidc.as_ref() else {
            return Ok(None);
        };
        let http = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        Ok(Some(Self { oidc, http }))
    }

    fn control(&self, action: &str, body: &Value) -> anyhow::Result<Value> {
        let reply = self
            .http
            .post(format!("{}/{action}", self.oidc.control))
            .json(body)
            .send()
            .with_context(|| format!("the stand-in's {action}"))?
            .error_for_status()?;
        Ok(reply.json()?)
    }

    fn user(&self, sub: &str, email: Option<&str>, groups: &[&str], sid: &str) -> anyhow::Result<()> {
        self.control(
            "user",
            &json!({"sub": sub, "email": email, "email_verified": true, "name": sub, "groups": groups, "sid": sid}),
        )
        .map(drop)
    }

    fn logout_token(&self, sub: Option<&str>, sid: Option<&str>, jti: &str) -> anyhow::Result<String> {
        let reply = self.control("logout-token", &json!({"sub": sub, "sid": sid, "jti": jti}))?;
        text(&reply, "logout_token")
    }

    fn settings(&self, secret: bool) -> Value {
        let mut body = json!({
            "issuer": self.oidc.issuer, "clientId": self.oidc.client_id, "name": self.oidc.name,
            "roleClaim": "groups", "adminGroups": [self.oidc.admin_group], "readerGroups": [],
        });
        if secret && let Some(fields) = body.as_object_mut() {
            fields.insert("clientSecret".to_owned(), json!(self.oidc.client_secret));
        }
        body
    }

    fn authorize(&self, cx: &Context<'_>, started: &Started) -> anyhow::Result<String> {
        let reply = self.http.get(started.location.clone()).send()?;
        ensure!(
            reply.status().as_u16() == 302,
            "the stand-in refused the authorization: {} {}",
            reply.status(),
            reply.text().unwrap_or_default()
        );
        let back = header(reply.headers(), &LOCATION)?;
        let target = back
            .strip_prefix(&cx.client.origin)
            .with_context(|| format!("the provider sent the browser to {back}, not to {}", cx.client.origin))?;
        ensure!(target.starts_with(&format!("{CALLBACK}?")), "not the callback: {back}");
        let query = query(&Url::parse(&back)?);
        ensure!(query.contains_key("code"), "the provider sent no code: {back}");
        ensure!(
            query.get("state") == started.query.get("state"),
            "the state didn't come back: {back}"
        );
        Ok(target.to_owned())
    }
}

struct Started {
    location: Url,
    query: HashMap<String, String>,
    binding: String,
}

impl Started {
    fn nonce(&self) -> anyhow::Result<&str> {
        self.query
            .get("nonce")
            .map(String::as_str)
            .context("the sign-in started with no nonce")
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn header(headers: &reqwest::header::HeaderMap, name: &reqwest::header::HeaderName) -> anyhow::Result<String> {
    Ok(headers
        .get(name)
        .with_context(|| format!("no {name} header"))?
        .to_str()?
        .to_owned())
}

fn query(url: &Url) -> HashMap<String, String> {
    url.query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

#[derive(Debug)]
struct Cookie {
    value: String,
    attributes: Vec<String>,
}

impl Cookie {
    fn of(reply: &Reply, name: &str) -> Option<Self> {
        reply
            .headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|header| {
                let mut parts = header.split(';').map(str::trim);
                let value = parts.next()?.strip_prefix(name)?.strip_prefix('=')?.to_owned();
                Some(Self {
                    value,
                    attributes: parts.map(str::to_owned).collect(),
                })
            })
    }

    fn has(&self, name: &str, wanted: &[&str]) -> anyhow::Result<()> {
        for attribute in wanted {
            ensure!(
                self.attributes.iter().any(|a| a == attribute),
                "{name} lacks {attribute}: {:?}",
                self.attributes
            );
        }
        ensure!(
            !self
                .attributes
                .iter()
                .any(|a| a.eq_ignore_ascii_case("secure") || a.to_ascii_lowercase().starts_with("domain=")),
            "{name} is Secure or has a Domain over plain HTTP: {:?}",
            self.attributes
        );
        Ok(())
    }

    fn token(&self) -> anyhow::Result<&str> {
        ensure!(
            self.value.len() == 43
                && self
                    .value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "not a session token: {}",
            self.value
        );
        Ok(&self.value)
    }
}

fn no_store(reply: &Reply) -> anyhow::Result<()> {
    let cache = header(&reply.headers, &CACHE_CONTROL)?;
    ensure!(cache == "no-store", "Cache-Control is {cache}");
    Ok(())
}

fn database(cx: &Context<'_>) -> anyhow::Result<Connection> {
    let server = cx
        .descriptor
        .servers
        .iter()
        .find(|s| s.origin.trim_end_matches('/') == cx.client.origin)
        .context("the descriptor doesn't list this server")?;
    let db = Connection::open_with_flags(
        &server.database,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(db)
}

type Pending = (String, Option<String>, i64, i64, i64);

fn pending(cx: &Context<'_>, nonce: &str) -> anyhow::Result<Option<Pending>> {
    Ok(database(cx)?
        .query_row(
            "SELECT code_verifier,principal_id,expires_at,length(state_verifier),length(binding_verifier) \
             FROM oidc_pending WHERE nonce=?1",
            [nonce],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?)
}

fn start(cx: &Context<'_>, p: &Provider<'_>, who: As<'_>, link: bool) -> anyhow::Result<Started> {
    let target = if link {
        format!("{START}?intent=link")
    } else {
        START.to_owned()
    };
    let reply = cx.client.get(who, &target)?.expect(302)?;
    no_store(&reply)?;
    let location = Url::parse(&header(&reply.headers, &LOCATION)?)?;
    ensure!(
        location.as_str().starts_with(&format!("{}/authorize?", p.oidc.issuer)),
        "start sent the browser to {location}"
    );
    let q = query(&location);
    let callback = format!("{}{CALLBACK}", cx.client.origin);
    let expect = [
        ("response_type", "code"),
        ("client_id", p.oidc.client_id.as_str()),
        ("redirect_uri", callback.as_str()),
        ("scope", "openid profile email"),
        ("code_challenge_method", "S256"),
    ];
    for (name, value) in expect {
        ensure!(
            q.get(name).map(String::as_str) == Some(value),
            "{name} is {:?}, not {value}",
            q.get(name)
        );
    }
    for name in ["state", "nonce", "code_challenge"] {
        ensure!(
            q.get(name).is_some_and(|v| v.len() == 43),
            "{name} isn't a 43-character token: {:?}",
            q.get(name)
        );
    }
    let cookie = Cookie::of(&reply, BINDING).context("start set no binding cookie")?;
    cookie.has(
        BINDING,
        &["Max-Age=600", BINDING_PATH_ATTRIBUTE, "HttpOnly", "SameSite=Lax"],
    )?;
    let binding = format!("{BINDING}={}", cookie.token()?);
    Ok(Started {
        location,
        query: q,
        binding,
    })
}

fn result(reply: &Reply) -> anyhow::Result<String> {
    ensure!(reply.status == 302, "expected a redirect, got HTTP {}", reply.status);
    no_store(reply)?;
    let location = header(&reply.headers, &LOCATION)?;
    location
        .strip_prefix("/reader/?signin=")
        .map(str::to_owned)
        .with_context(|| format!("the sign-in ended at {location}"))
}

fn callback(cx: &Context<'_>, target: &str, binding: Option<&str>) -> anyhow::Result<(String, Reply)> {
    let reply = cx.client.get(binding.map_or(As::Nobody, As::Cookie), target)?;
    let cleared = Cookie::of(&reply, BINDING).context("the callback didn't clear the binding cookie")?;
    ensure!(cleared.value.is_empty(), "the binding cookie was set again");
    cleared.has(
        BINDING,
        &[
            "Max-Age=0",
            "Expires=Thu, 01 Jan 1970 00:00:00 GMT",
            BINDING_PATH_ATTRIBUTE,
            "HttpOnly",
            "SameSite=Lax",
        ],
    )?;
    Ok((result(&reply)?, reply))
}

fn sign_in(cx: &Context<'_>, p: &Provider<'_>, who: As<'_>, link: bool) -> anyhow::Result<(String, Reply)> {
    let started = start(cx, p, who, link)?;
    let target = p.authorize(cx, &started)?;
    callback(cx, &target, Some(&started.binding))
}

fn reader_cookie(reply: &Reply) -> anyhow::Result<String> {
    let cookie = Cookie::of(reply, "wordperch-reader").context("no reader cookie")?;
    cookie.has(
        "wordperch-reader",
        &["Max-Age=34560000", "Path=/", "HttpOnly", "SameSite=Strict"],
    )?;
    Ok(format!("wordperch-reader={}", cookie.token()?))
}

fn logout_post(cx: &Context<'_>, content_type: &str, body: String) -> anyhow::Result<Reply> {
    cx.client.send(
        Method::POST,
        As::Nobody,
        LOGOUT,
        Some(&Value::String(body)),
        &[("Content-Type", content_type)],
    )
}

fn logout(cx: &Context<'_>, token: &str) -> anyhow::Result<()> {
    let reply = logout_post(cx, "application/x-www-form-urlencoded", format!("logout_token={token}"))?.expect(200)?;
    no_store(&reply)?;
    let kind = header(&reply.headers, &CONTENT_TYPE)?;
    ensure!(kind == "text/plain; charset=UTF-8", "the logout reply is {kind}");
    Ok(())
}

fn reader_id(cx: &Context<'_>) -> anyhow::Result<String> {
    text(cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?, "id")
}

fn settings(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let cookie = cx.owner_cookie();
    let owner = || As::Cookie(&cookie);
    let page = cx.client.get(owner(), "/api/v2/admin/sign-in")?.expect(200)?;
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
        *methods.json()? == json!({"kavita": true, "oidc": {"name": p.oidc.name}}),
        "methods: {}",
        methods.json()?
    );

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

fn removal(cx: &Context<'_>) -> anyhow::Result<()> {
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
        *methods.json()? == json!({"kavita": true, "oidc": null}),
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

fn email_link(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let reader = reader_id(cx)?;
    ensure!(coded(&cx.client.get(As::Nobody, &format!("{START}?intent=elsewhere"))?, 400)? == "invalid_oidc_intent");
    let named = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/sign-in"),
            &json!({"email": READER_EMAIL}),
        )?
        .expect(200)?;
    ensure!(named.json()?.at("signInEmail") == READER_EMAIL);

    p.user(
        "conformance-reader",
        Some(&READER_EMAIL.to_uppercase()),
        &[READER_GROUP],
        "conformance-reader-session-1",
    )?;
    let started = start(cx, &p, As::Nobody, false)?;
    let nonce = started.nonce()?;
    let (verifier, principal, expires, state, binding) =
        pending(cx, nonce)?.context("start wrote no pending sign-in")?;
    ensure!(
        verifier.len() == 43 && principal.is_none(),
        "pending: {verifier} {principal:?}"
    );
    ensure!(
        (now() + 590..=now() + 610).contains(&expires),
        "the pending sign-in expires at {expires}"
    );
    ensure!(
        state == 32 && binding == 32,
        "only SHA-256 verifiers are kept: {state} {binding}"
    );
    let target = p.authorize(cx, &started)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "signed_in", "the sign-in ended with {outcome}");
    ensure!(pending(cx, nonce)?.is_none(), "the pending sign-in stayed");
    ensure!(
        Cookie::of(&reply, "wordperch-owner").is_none(),
        "a reader was made the owner"
    );
    let cookie = reader_cookie(&reply)?;

    let me = cx.client.get(As::Cookie(&cookie), "/api/v2/me")?.expect(200)?;
    ensure!(text(me.json()?, "id")? == reader, "the provider signed in someone else");
    let mine = cx.client.get(As::Cookie(&cookie), "/api/v2/me/sign-in")?.expect(200)?;
    let linked = mine.json()?.at("linked");
    ensure!(
        linked.at("linkedAt").is_i64() && linked.at("signedInAt").is_i64(),
        "not linked: {}",
        mine.json()?
    );
    let page = cx
        .client
        .get(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/permissions"),
        )?
        .expect(200)?;
    let page = page.json()?;
    ensure!(
        page.at("setBy") == "groups" && *page.at("groups") == json!([READER_GROUP]) && page.at("oidcLinked") == true,
        "permissions page: {page}"
    );
    ensure!(
        page.at("permissions").at("download") == false,
        "the group's permissions weren't applied: {page}"
    );

    logout(
        cx,
        &p.logout_token(Some("conformance-reader"), None, "conformance-email-link")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    Ok(())
}

fn owner_group(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let sid = "conformance-owner-session-1";
    p.user(
        "conformance-owner",
        Some("conformance-owner@example.test"),
        &[p.oidc.admin_group.as_str(), "someone-else"],
        sid,
    )?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "the sign-in ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "an unlinked account got a reader session"
    );
    let cookie = Cookie::of(&reply, "wordperch-owner").context("no owner cookie")?;
    cookie.has(
        "wordperch-owner",
        &["Max-Age=28800", "Path=/", "HttpOnly", "SameSite=Strict"],
    )?;
    let owner = format!("wordperch-owner={}", cookie.token()?);
    let me = cx.client.get(As::Cookie(&owner), "/api/v2/me")?.expect(200)?;
    ensure!(me.json()?.at("role") == "instance_administrator", "me: {}", me.json()?);
    cx.client
        .get(As::Cookie(&owner), "/api/v2/admin/sign-in")?
        .expect(200)?;

    logout(cx, &p.logout_token(None, Some(sid), "conformance-owner-group")?)?;
    coded(&cx.client.get(As::Cookie(&owner), "/api/v2/admin/sign-in")?, 403)?;
    cx.client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/sign-in")?
        .expect(200)?;
    Ok(())
}

fn callbacks(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    p.user(
        "conformance-reader",
        Some(READER_EMAIL),
        &[READER_GROUP],
        "conformance-reader-session-2",
    )?;
    let started = start(cx, &p, As::Nobody, false)?;
    let target = p.authorize(cx, &started)?;

    let mut forged = Url::parse(&format!("{}{target}", cx.client.origin))?;
    let pairs: Vec<(String, String)> = forged
        .query_pairs()
        .map(|(k, v)| {
            let v = if k == "state" { "A".repeat(43) } else { v.into_owned() };
            (k.into_owned(), v)
        })
        .collect();
    forged.query_pairs_mut().clear().extend_pairs(pairs);
    let forged = &forged.as_str()[cx.client.origin.len()..];
    let (outcome, reply) = callback(cx, forged, Some(&started.binding))?;
    ensure!(outcome == "oidc_state_invalid", "a forged state ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "a forged state signed in"
    );
    ensure!(
        pending(cx, started.nonce()?)?.is_some(),
        "a forged state spent the real one"
    );

    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "signed_in", "the sign-in ended with {outcome}");
    let cookie = reader_cookie(&reply)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "oidc_state_invalid", "a replayed state ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "a replayed state signed in"
    );

    let started = start(cx, &p, As::Nobody, false)?;
    let target = p.authorize(cx, &started)?;
    let (outcome, _) = callback(cx, &target, None)?;
    ensure!(
        outcome == "oidc_state_invalid",
        "a callback without the binding ended with {outcome}"
    );
    let (outcome, _) = callback(cx, &target, Some(&started.binding))?;
    ensure!(
        outcome == "oidc_state_invalid",
        "a state refused once worked after: {outcome}"
    );

    p.control("token-failure", &json!({"status": 503, "count": 1}))?;
    let (outcome, _) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "oidc_code_rejected", "a refused code ended with {outcome}");
    p.control("expire", &json!({"id_tokens": true}))?;
    let expired = sign_in(cx, &p, As::Nobody, false);
    p.control("expire", &json!({"id_tokens": false}))?;
    let (outcome, _) = expired?;
    ensure!(
        outcome == "oidc_token_expired",
        "an expired ID token ended with {outcome}"
    );

    logout(
        cx,
        &p.logout_token(Some("conformance-reader"), None, "conformance-callbacks")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;
    Ok(())
}

fn linking(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let reader = reader_id(cx)?;
    let refused = cx.client.get(As::Nobody, &format!("{START}?intent=link"))?;
    ensure!(result(&refused)? == "sign_in_required");
    ensure!(
        Cookie::of(&refused, BINDING).is_none(),
        "a refused start set the binding cookie"
    );

    p.user("conformance-reader-2", None, &[], "conformance-reader-2-session")?;
    let started = start(cx, &p, cx.reader(), true)?;
    let (_, principal, ..) = pending(cx, started.nonce()?)?.context("no pending link")?;
    ensure!(
        principal.as_deref() == Some(reader.as_str()),
        "the link is for {principal:?}"
    );
    let target = p.authorize(cx, &started)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "oidc_linked", "linking ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none() && Cookie::of(&reply, "wordperch-owner").is_none(),
        "linking signed someone in"
    );
    let mine = cx.client.get(cx.reader(), "/api/v2/me/sign-in")?.expect(200)?;
    ensure!(
        mine.json()?.at("linked").at("linkedAt").is_i64() && mine.json()?.at("linked").at("signedInAt").is_null(),
        "me/sign-in: {}",
        mine.json()?
    );
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(
        outcome == "signed_in",
        "the linked account's sign-in ended with {outcome}"
    );
    let cookie = reader_cookie(&reply)?;
    logout(
        cx,
        &p.logout_token(None, Some("conformance-reader-2-session"), "conformance-linking")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;

    let elsewhere = cx.client.send(
        Method::DELETE,
        cx.reader(),
        "/api/v2/me/sign-in/oidc",
        None,
        &[("Origin", "https://elsewhere.example")],
    )?;
    coded(&elsewhere, 403)?;
    let unlinked = cx.client.delete(cx.reader(), "/api/v2/me/sign-in/oidc")?.expect(204)?;
    no_store(&unlinked)?;
    let mine = cx.client.get(cx.reader(), "/api/v2/me/sign-in")?.expect(200)?;
    ensure!(mine.json()?.at("linked").is_null(), "still linked: {}", mine.json()?);
    let (outcome, _) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(
        outcome == "oidc_not_linked",
        "an unlinked account's sign-in ended with {outcome}"
    );

    let cleared = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/sign-in"),
            &json!({"email": null}),
        )?
        .expect(200)?;
    ensure!(cleared.json()?.at("signInEmail").is_null() && cleared.json()?.at("oidcLinked") == false);
    cx.client
        .put(
            As::Cookie(&cx.owner_cookie()),
            "/api/v2/admin/sign-in/groups",
            &json!([]),
        )?
        .expect(200)?;
    Ok(())
}

fn back_channel(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let owner_cookie = |reply: &Reply| -> anyhow::Result<String> {
        let cookie = Cookie::of(reply, "wordperch-owner").context("no owner cookie")?;
        Ok(format!("wordperch-owner={}", cookie.token()?))
    };
    p.user(
        "conformance-owner",
        None,
        &[p.oidc.admin_group.as_str()],
        "conformance-owner-session-2",
    )?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "the sign-in ended with {outcome}");
    let first = owner_cookie(&reply)?;
    let token = p.logout_token(Some("conformance-owner"), None, "conformance-back-channel-1")?;
    logout(cx, &token)?;
    coded(&cx.client.get(As::Cookie(&first), "/api/v2/admin/sign-in")?, 403)?;

    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "signing in again ended with {outcome}");
    let second = owner_cookie(&reply)?;
    logout(cx, &token)?;
    cx.client
        .get(As::Cookie(&second), "/api/v2/admin/sign-in")?
        .expect(200)?;

    let form = "application/x-www-form-urlencoded";
    let json_body = logout_post(cx, "application/json", json!({"logout_token": token}).to_string())?;
    ensure!(coded(&json_body, 415)? == "expected_form");
    let oversized = logout_post(cx, form, format!("logout_token={}", "a".repeat(40_000)))?;
    ensure!(coded(&oversized, 413)? == "request_too_large");
    ensure!(coded(&logout_post(cx, form, "token=nothing".into())?, 400)? == "invalid_request");
    let fresh = p.logout_token(Some("conformance-owner"), None, "conformance-back-channel-2")?;
    let Some((signed, signature)) = fresh.rsplit_once('.') else {
        bail!("not a JWT: {fresh}")
    };
    let flipped = if signature.starts_with('A') { "B" } else { "A" };
    let tampered = format!("{signed}.{flipped}{}", &signature[1..]);
    ensure!(
        coded(&logout_post(cx, form, format!("logout_token={tampered}"))?, 400)? == "invalid_request",
        "a tampered token was accepted"
    );
    cx.client
        .get(As::Cookie(&second), "/api/v2/admin/sign-in")?
        .expect(200)?;

    logout(cx, &fresh)?;
    coded(&cx.client.get(As::Cookie(&second), "/api/v2/admin/sign-in")?, 403)?;
    Ok(())
}
