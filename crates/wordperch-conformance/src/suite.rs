//! The scenarios: what any WordPerch server must do, said through HTTP only.
//!
//! Each scenario runs in order against a freshly prepared install (`tests/integration/serve.py`). Scenarios that
//! write leave the install as they found it where they can, so a comparison sees the same state on both servers;
//! where they can't (a recovered owner, a new reader), they leave what later scenarios start from in [`State`].
//! Every reply is also judged against the contract by the client.
//!
//! Rate limits are installation-wide per server process, so every scenario that calls a limited route first asks
//! [`Context::pace`] for room in the bucket's window, and the rate-limit scenario runs last.

mod admission;
mod agent_tokens;
mod agents;
mod ai_accounts;
mod ai_settings;
mod ai_tasks;
mod annotations;
mod ask;
mod ask_accounts;
mod assistant;
mod automations;
mod books;
mod catalog;
mod catalog_sync;
mod covers;
mod detail;
mod export;
mod fallback;
pub mod home;
mod inbox;
mod intelligence;
pub mod jobs;
mod kavita_key;
mod keys;
mod leases;
mod library;
mod limits;
mod live;
mod mcp;
mod metadata;
mod opds;
mod owner;
mod pairing;
mod parsing;
mod plugin_access;
pub mod plugins;
pub mod prepare;
mod principals;
mod push;
mod reader_data;
mod readers;
mod reading;
mod recovery;
mod retired;
mod script_keys;
mod search;
mod settings;
mod stored;
mod study;
mod studying;
mod thrown;
mod tv;
mod vault;
mod voice;

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use crate::client::{As, Client, Reply};
use crate::{Descriptor, Server};

/// What one server's scenarios leave for the later ones: cookies made along the way, by name.
#[derive(Debug, Default)]
pub struct State {
    values: Mutex<BTreeMap<&'static str, String>>,
}

impl State {
    pub fn get(&self, name: &str) -> Option<String> {
        self.values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
            .cloned()
    }

    pub fn set(&self, name: &'static str, value: String) {
        self.values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name, value);
    }
}

/// Decisions both servers of a comparison must take alike, made by whichever runs the scenario first.
#[derive(Debug, Default)]
pub struct Shared {
    decisions: Mutex<HashMap<String, (bool, bool)>>,
}

impl Shared {
    /// The first server's answer for `key`; the first server's own is `mine`.
    fn decide(&self, key: String, mine: (bool, bool)) -> (bool, bool) {
        *self
            .decisions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(key)
            .or_insert(mine)
    }
}

mod oidc;

/// The state a scenario needs.
#[derive(Debug)]
pub struct Context<'a> {
    pub client: &'a Client,
    pub descriptor: &'a Descriptor,
    pub server: &'a Server,
    pub state: &'a State,
    pub shared: &'a Shared,
    pub scenario: &'static str,
    pub reader: &'a str,
    pub book: &'a str,
    /// How many times this scenario has paced a bucket so far: each pace has a decision of its own.
    paced: std::cell::Cell<u32>,
}

impl<'a> Context<'a> {
    pub fn new(
        client: &'a Client,
        descriptor: &'a Descriptor,
        server: &'a Server,
        state: &'a State,
        shared: &'a Shared,
        scenario: &'static str,
    ) -> Self {
        Self {
            client,
            descriptor,
            server,
            state,
            shared,
            scenario,
            reader: &descriptor.reader_cookie,
            book: &descriptor.book,
            paced: std::cell::Cell::new(0),
        }
    }

    fn reader(&self) -> As<'a> {
        As::Cookie(self.reader)
    }

    /// The owner's session cookie: the prepared one, until a recovery replaces it.
    fn owner_cookie(&self) -> String {
        self.state
            .get("owner")
            .unwrap_or_else(|| self.descriptor.owner_cookie.clone())
    }

    /// The package of plugin fixture `name` this server installs, with its upload media type: the WebAssembly
    /// component where the front door runs plugins, else the JAR Kotlin loads (#269, [`Server::runs_wasm`]). Fails
    /// when that build of the fixture isn't there.
    pub fn plugin_package(&self, name: &str) -> anyhow::Result<(Vec<u8>, &'static str)> {
        let fixture = self.descriptor.plugin_fixtures.get(name);
        let (path, media, build) = if self.server.runs_wasm() {
            (fixture.and_then(|f| f.wasm.as_ref()), "application/wasm", "WebAssembly")
        } else {
            (fixture.and_then(|f| f.jar.as_ref()), "application/java-archive", "JAR")
        };
        let path = path.with_context(|| {
            format!("no {build} build of plugin fixture {name}: build it first (docs/v2.0/platform/rust-server.md, M9)")
        })?;
        Ok((
            std::fs::read(path).with_context(|| format!("reading {}", path.display()))?,
            media,
        ))
    }

    /// The prepared book's edition and its first chapter.
    fn chapter(&self) -> anyhow::Result<(String, String)> {
        let copy = self
            .client
            .send(
                Method::POST,
                self.reader(),
                &format!("/api/v2/books/{}/prepare", self.book),
                None,
                &[],
            )?
            .expect(200)?;
        let edition = text(copy.json()?, "editionId")?;
        let manifest = self
            .client
            .get(self.reader(), &format!("/api/v2/editions/{edition}/manifest"))?
            .expect(200)?;
        let href = manifest.json()?["blocks"][0]["href"]
            .as_str()
            .context("the manifest has no block")?
            .to_owned();
        Ok((edition, href))
    }
}

/// One named check.
#[derive(Debug, Clone, Copy)]
pub struct Scenario {
    pub name: &'static str,
    pub run: fn(&Context<'_>) -> anyhow::Result<()>,
}

/// Every scenario, in the order they run.
pub fn scenarios() -> Vec<Scenario> {
    let mut all = vec![
        Scenario {
            name: "health and release",
            run: health,
        },
        Scenario {
            name: "refusals keep the error shape",
            run: refusals,
        },
        Scenario {
            name: "cross-site writes are refused",
            run: cross_site,
        },
        Scenario {
            name: "the reader's account",
            run: account,
        },
        Scenario {
            name: "catalog, home and search",
            run: catalog,
        },
        Scenario {
            name: "opening a book",
            run: opening,
        },
        Scenario {
            name: "bookmarks land once and go",
            run: bookmarks,
        },
        Scenario {
            name: "highlights and shelves",
            run: collections,
        },
        Scenario {
            name: "owner pages are the owner's",
            run: owner_only,
        },
        Scenario {
            name: "a second sign-in, then signing out",
            run: sessions,
        },
    ];
    // Ktor's own replies, which the front door hands to Kotlin (#270); they change nothing.
    all.extend(fallback::scenarios());
    all.extend(recovery::scenarios());
    all.extend(principals::scenarios());
    all.extend(pairing::scenarios());
    all.extend(admission::scenarios());
    all.extend(catalog_sync::scenarios());
    all.extend(keys::scenarios());
    all.extend(settings::scenarios());
    all.extend(annotations::scenarios());
    all.extend(books::scenarios());
    all.extend(reading::scenarios());
    all.extend(stored::scenarios());
    all.extend(tv::scenarios());
    all.extend(leases::scenarios());
    all.extend(catalog::scenarios().into_iter().chain(retired::scenarios()));
    all.extend(detail::scenarios());
    all.extend(live::scenarios());
    all.extend(home::scenarios());
    all.extend(inbox::scenarios());
    all.extend(covers::scenarios());
    all.extend(export::scenarios());
    all.extend(owner::scenarios());
    all.extend(library::scenarios());
    all.extend(oidc::scenarios());
    all.extend(readers::scenarios());
    // Before `prepare`: the pages jobs it leaves end in whichever second each server draws them, so they would list
    // in another order on each.
    all.extend(jobs::scenarios());
    all.extend(study::scenarios());
    all.extend(intelligence::scenarios());
    all.extend(vault::scenarios());
    all.extend(ai_settings::scenarios());
    all.extend(agent_tokens::scenarios());
    all.extend(ai_tasks::scenarios());
    // Before `ai_accounts`, which lets readers have accounts: no model can answer these.
    all.extend(ask::scenarios());
    all.extend(studying::scenarios());
    all.extend(agents::scenarios());
    all.extend(ai_accounts::scenarios());
    all.extend(ask_accounts::scenarios());
    all.extend(studying::accounts());
    all.extend(voice::scenarios());
    all.extend(metadata::scenarios());
    all.extend(opds::scenarios());
    all.extend(assistant::scenarios());
    // After `assistant`: the first reader has read The Lantern's chapter, so its people are met.
    all.extend(search::scenarios());
    // `parsing` after `mcp`, `metadata` and `covers`: it uses the agent's token, a bundle no edition holds, the
    // filled wall.
    all.extend(mcp::scenarios().into_iter().chain(parsing::scenarios()));
    // Late: they leave the book with an edition of each format (see `prepare`).
    all.extend(prepare::scenarios());
    all.extend(push::scenarios());
    all.extend(plugins::scenarios());
    all.extend(plugin_access::scenarios());
    all.extend(automations::scenarios());
    // Late: a book lent to the second reader, who started it in `inbox`; then the first reader's reading counted up
    // to their place.
    all.extend([detail::lent_scenario(), detail::late_scenario()]);
    // After `keys`, whose owner keys it makes room among; late, so its note and bookmark come and go unseen.
    all.extend(script_keys::scenarios());
    // Late: the second reader signs in again, and readers' OpenRouter is briefly one Kotlin can't build.
    all.extend(thrown::scenarios());
    all.extend(kavita_key::scenarios());
    // Last: they leave the reading-app, agent and sign-in buckets empty for up to a minute.
    all.push(opds::limit_scenario());
    all.push(mcp::limit_scenario());
    all.extend(limits::scenarios());
    all.extend(last());
    all
}

/// After everything: they forget the prepared book for the first reader and delete the second reader's profile, then
/// clear the pairings that have ended.
fn last() -> Vec<Scenario> {
    let mut last = reader_data::scenarios();
    last.push(pairing::cleared_scenario());
    last
}

/// The scenarios for the fresh install (`Descriptor::fresh`), in the order they run.
pub fn fresh_scenarios() -> Vec<Scenario> {
    library::fresh()
}

fn text(value: &Value, key: &str) -> anyhow::Result<String> {
    value[key]
        .as_str()
        .map(str::to_owned)
        .with_context(|| format!("no string {key} in {value}"))
}

/// A job `serve.py` seeded for Admin → Jobs (`suite::jobs`), which other scenarios' waits pass by.
fn seeded(job: &Value) -> bool {
    job["title"].as_str().is_some_and(|t| t.starts_with("Seeded: "))
}

/// Every refusal carries `{"code": "..."}`.
fn coded(reply: &Reply, status: u16) -> anyhow::Result<String> {
    ensure!(
        reply.status == status,
        "expected HTTP {status}, got {} ({})",
        reply.status,
        reply.body.as_ref().map_or_else(String::new, Value::to_string)
    );
    text(reply.json()?, "code")
}

/// A refusal with exactly this status and code.
fn refused(reply: &Reply, status: u16, code: &str) -> anyhow::Result<()> {
    let got = coded(reply, status)?;
    ensure!(got == code, "expected {code}, got {got}");
    Ok(())
}

/// A cookie the reply set, as `name=value`.
fn cookie(reply: &Reply, name: &str) -> anyhow::Result<String> {
    reply
        .cookie(name)
        .filter(|c| c.len() > name.len() + 1)
        .with_context(|| format!("the reply set no {name} cookie"))
}

fn health(cx: &Context<'_>) -> anyhow::Result<()> {
    let ready = cx.client.get(As::Nobody, "/health/ready")?;
    ensure!(ready.status == 200, "not ready: {}", ready.status);
    let release = cx.client.get(As::Nobody, "/api/v2/release")?.expect(200)?;
    ensure!(release.json()?.get("version").is_some(), "release has no version");
    cx.client.get(As::Nobody, "/api/v2/setup/status")?.expect(200)?;
    cx.client.get(As::Nobody, "/api/v2/auth/methods")?.expect(200)?;
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    coded(&cx.client.get(As::Nobody, "/api/v2/me")?, 401)?;
    coded(&cx.client.get(As::Nobody, "/api/v2/books")?, 401)?;
    coded(
        &cx.client.get(As::Cookie("wordperch-reader=forged"), "/api/v2/books")?,
        401,
    )?;
    coded(
        &cx.client
            .get(cx.reader(), "/api/v2/books/00000000-0000-0000-0000-000000000000")?,
        404,
    )?;
    // The Kavita stand-in accepts any key, so only a malformed request is refused here.
    cx.pace("reader-sign-in", 1)?;
    let empty = cx.client.post(As::Nobody, "/api/v2/auth/kavita", &json!({"key": ""}))?;
    ensure!(empty.status >= 400, "an empty key signed in: {}", empty.status);
    text(empty.json()?, "code")?;
    Ok(())
}

fn cross_site(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let reply = cx.client.send(
        Method::POST,
        cx.reader(),
        &format!("/api/v2/books/{}/bookmarks", cx.book),
        Some(&json!({"href": href, "offset": 3, "excerpt": "x"})),
        &[("Origin", "https://elsewhere.example")],
    )?;
    coded(&reply, 403)?;
    Ok(())
}

fn account(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?["role"] == "reader",
        "the reader isn't a reader: {}",
        me.json()?
    );
    let owner = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/me")?
        .expect(200)?;
    ensure!(
        owner.json()?["role"] == "instance_administrator",
        "the owner isn't the administrator: {}",
        owner.json()?
    );
    Ok(())
}

fn catalog(cx: &Context<'_>) -> anyhow::Result<()> {
    // The first list after start-up may still be indexing; it says so with `counts: null`.
    let deadline = Instant::now() + Duration::from_secs(30);
    let shelf = loop {
        let shelf = cx.client.get(cx.reader(), "/api/v2/books")?.expect(200)?;
        if !shelf.json()?["counts"].is_null() {
            break shelf;
        }
        if Instant::now() > deadline {
            bail!("the catalog didn't finish indexing");
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    ensure!(
        shelf.json()?["books"].as_array().is_some_and(|b| !b.is_empty()),
        "the shelf is empty"
    );
    cx.client
        .get(cx.reader(), &format!("/api/v2/books/{}", cx.book))?
        .expect(200)?;
    cx.client.get(cx.reader(), "/api/v2/home")?.expect(200)?;
    cx.client.get(cx.reader(), "/api/v2/search?q=lantern")?.expect(200)?;
    cx.client.get(cx.reader(), "/api/v2/series")?.expect(200)?;
    cx.client.get(cx.reader(), "/api/v2/authors")?.expect(200)?;
    Ok(())
}

fn opening(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let again = cx.chapter()?;
    ensure!(
        again == (edition.clone(), href.clone()),
        "preparing twice gave another edition"
    );
    cx.client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/markup?href={href}"))?
        .expect(200)?;
    let progress = cx
        .client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/progress"))?;
    ensure!(matches!(progress.status, 200 | 204), "progress: {}", progress.status);
    Ok(())
}

fn bookmarks(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let path = format!("/api/v2/books/{}/bookmarks", cx.book);
    let body = json!({"href": href, "offset": 7, "excerpt": "The lantern"});
    let first = cx.client.post(cx.reader(), &path, &body)?.expect(201)?;
    let id = text(first.json()?, "id")?;
    let second = cx.client.post(cx.reader(), &path, &body)?.expect(201)?;
    ensure!(text(second.json()?, "id")? == id, "the same place was bookmarked twice");
    let list = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(
        list.json()?["bookmarks"].as_array().is_some_and(|b| b.len() == 1),
        "one bookmark expected"
    );
    cx.client
        .delete(cx.reader(), &format!("/api/v2/bookmarks/{id}"))?
        .expect(204)?;
    coded(&cx.client.delete(cx.reader(), &format!("/api/v2/bookmarks/{id}"))?, 404)?;
    let list = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(
        list.json()?["bookmarks"].as_array().is_some_and(Vec::is_empty),
        "the bookmark stayed"
    );
    Ok(())
}

fn collections(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client.get(cx.reader(), "/api/v2/highlights")?.expect(200)?;
    cx.client.get(cx.reader(), "/api/v2/me/shelves")?.expect(200)?;
    Ok(())
}

fn owner_only(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/readers")?
        .expect(200)?;
    coded(&cx.client.get(cx.reader(), "/api/v2/admin/readers")?, 403)?;
    // Without any session, owner pages answer 403, like a reader's.
    coded(&cx.client.get(As::Nobody, "/api/v2/admin/readers")?, 403)?;
    Ok(())
}

fn sessions(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("reader-sign-in", 1)?;
    let signed = cx
        .client
        .post(As::Nobody, "/api/v2/auth/kavita", &json!({"key": "synthetic-reader"}))?
        .expect(200)?;
    let cookie = cookie(&signed, "wordperch-reader")?;
    cx.client.get(As::Cookie(&cookie), "/api/v2/me")?.expect(200)?;
    cx.client
        .send(Method::POST, As::Cookie(&cookie), "/api/v2/auth/logout", None, &[])?
        .expect(204)?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;
    // The first session is untouched.
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    Ok(())
}
