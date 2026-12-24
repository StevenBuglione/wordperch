mod callbacks;
mod identity;
mod settings;

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, ensure};
use reqwest::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION, SET_COOKIE};
use reqwest::{Method, Url};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Value, json};

use super::{Context, Scenario, text};
use crate::Oidc;
use crate::client::{As, Reply};
use callbacks::{back_channel, callbacks, linking};
use identity::{administrators, only_linked};
use settings::{removal, settings};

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
            name: "oidc: an identity opens only the account it was linked to",
            run: only_linked,
        },
        Scenario {
            name: "oidc: the administrator group never opens the server",
            run: administrators,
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

fn link(cx: &Context<'_>, p: &Provider<'_>) -> anyhow::Result<()> {
    let (outcome, reply) = sign_in(cx, p, cx.reader(), true)?;
    ensure!(outcome == "oidc_linked", "linking ended with {outcome}");
    nobody_signed_in(&reply)
}

fn nobody_signed_in(reply: &Reply) -> anyhow::Result<()> {
    ensure!(
        Cookie::of(reply, "wordperch-reader").is_none() && Cookie::of(reply, "wordperch-owner").is_none(),
        "someone was signed in"
    );
    Ok(())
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
