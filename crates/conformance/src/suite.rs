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
mod diagnostics;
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
mod music;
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
mod speech;
mod stored;
mod study;
mod studying;
mod thrown;
mod tv;
mod vault;
mod voice;

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use crate::client::{As, Client, Reply};
use crate::json::Lookup as _;
use crate::{Descriptor, Server};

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

#[derive(Debug, Default)]
pub struct Shared {
    renewals: Mutex<HashMap<String, bool>>,
    waited: Mutex<Duration>,
}

impl Shared {
    pub fn waited(&self) -> Duration {
        *self.waited.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn wait(&self, time: Duration) {
        crate::clock::pause(time);
        *self.waited.lock().unwrap_or_else(std::sync::PoisonError::into_inner) += time;
    }

    fn renewed(&self, key: &str) -> Option<bool> {
        self.renewals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(key)
            .copied()
    }

    fn renew(&self, key: String, renew: bool) {
        self.renewals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, renew);
    }
}

mod oidc;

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
    other: Option<&'a Client>,
    paced: std::cell::RefCell<Vec<&'static str>>,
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
            other: None,
            paced: std::cell::RefCell::default(),
        }
    }

    #[must_use]
    pub const fn beside(mut self, other: &'a Client) -> Self {
        self.other = Some(other);
        self
    }

    fn reader(&self) -> As<'a> {
        As::Cookie(self.reader)
    }

    fn owner_cookie(&self) -> String {
        self.state
            .get("owner")
            .unwrap_or_else(|| self.descriptor.owner_cookie.clone())
    }

    pub fn plugin_package(&self, name: &str) -> anyhow::Result<(Vec<u8>, &'static str)> {
        let path = self
            .descriptor
            .plugin_fixtures
            .get(name)
            .and_then(|f| f.wasm.as_ref())
            .with_context(|| {
                format!("no WebAssembly build of plugin fixture {name}: build it first (docs/v2.0/platform/rust-server.md, M9)")
            })?;
        Ok((
            std::fs::read(path).with_context(|| format!("reading {}", path.display()))?,
            "application/wasm",
        ))
    }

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
        let href = manifest
            .json()?
            .at("blocks")
            .at(0)
            .at("href")
            .as_str()
            .context("the manifest has no block")?
            .to_owned();
        Ok((edition, href))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Scenario {
    pub name: &'static str,
    pub run: fn(&Context<'_>) -> anyhow::Result<()>,
}

fn basics() -> Vec<Scenario> {
    vec![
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
    ]
}

pub fn scenarios() -> Vec<Scenario> {
    let mut all = basics();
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
    all.extend(diagnostics::scenarios());
    all.extend(live::scenarios());
    all.extend(home::scenarios());
    all.extend(inbox::scenarios());
    all.extend(covers::scenarios());
    all.extend(export::scenarios());
    all.extend(owner::scenarios());
    all.extend(library::scenarios());
    all.extend(oidc::scenarios());
    all.extend(readers::scenarios());
    all.extend(jobs::scenarios());
    all.extend(study::scenarios());
    all.extend(intelligence::scenarios());
    all.extend(vault::scenarios());
    all.extend(ai_settings::scenarios());
    all.extend(agent_tokens::scenarios());
    all.extend(ai_tasks::scenarios());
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
    all.extend(search::scenarios());
    all.extend(mcp::scenarios().into_iter().chain(parsing::scenarios()));
    all.extend(prepare::scenarios());
    all.extend(push::scenarios());
    all.extend(plugins::scenarios());
    all.extend(plugin_access::scenarios());
    all.extend(speech::scenarios());
    all.extend(music::scenarios());
    all.extend(automations::scenarios());
    all.extend([detail::lent_scenario(), detail::late_scenario()]);
    all.extend(script_keys::scenarios());
    all.extend(thrown::scenarios());
    all.extend(kavita_key::scenarios());
    all.push(opds::limit_scenario());
    all.push(mcp::limit_scenario());
    all.extend(limits::scenarios());
    all.extend(last());
    all
}

fn last() -> Vec<Scenario> {
    let mut last = reader_data::scenarios();
    last.push(pairing::cleared_scenario());
    last
}

pub fn fresh_scenarios() -> Vec<Scenario> {
    library::fresh()
}

fn text(value: &Value, key: &str) -> anyhow::Result<String> {
    value
        .at(key)
        .as_str()
        .map(str::to_owned)
        .with_context(|| format!("no string {key} in {value}"))
}

fn nth<T>(items: &[T], n: usize) -> anyhow::Result<&T> {
    items.get(n).with_context(|| format!("no item {n} of {}", items.len()))
}

fn seeded(job: &Value) -> bool {
    job.at("title").as_str().is_some_and(|t| t.starts_with("Seeded: "))
}

fn coded(reply: &Reply, status: u16) -> anyhow::Result<String> {
    ensure!(
        reply.status == status,
        "expected HTTP {status}, got {} ({})",
        reply.status,
        reply.body.as_ref().map_or_else(String::new, Value::to_string)
    );
    text(reply.json()?, "code")
}

fn refused(reply: &Reply, status: u16, code: &str) -> anyhow::Result<()> {
    let got = coded(reply, status)?;
    ensure!(got == code, "expected {code}, got {got}");
    Ok(())
}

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
        me.json()?.at("role") == "reader",
        "the reader isn't a reader: {}",
        me.json()?
    );
    let owner = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/me")?
        .expect(200)?;
    ensure!(
        owner.json()?.at("role") == "instance_administrator",
        "the owner isn't the administrator: {}",
        owner.json()?
    );
    Ok(())
}

fn catalog(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client.wait_for(cx.reader(), "/api/v2/books", 30, |reply| {
        reply.status == 200 && reply.json().is_ok_and(|shelf| !shelf.at("counts").is_null())
    })?;
    let shelf = cx.client.get(cx.reader(), "/api/v2/books")?.expect(200)?;
    ensure!(
        shelf.json()?.at("books").as_array().is_some_and(|b| !b.is_empty()),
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
        list.json()?.at("bookmarks").as_array().is_some_and(|b| b.len() == 1),
        "one bookmark expected"
    );
    cx.client
        .delete(cx.reader(), &format!("/api/v2/bookmarks/{id}"))?
        .expect(204)?;
    coded(&cx.client.delete(cx.reader(), &format!("/api/v2/bookmarks/{id}"))?, 404)?;
    let list = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(
        list.json()?.at("bookmarks").as_array().is_some_and(Vec::is_empty),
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
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    Ok(())
}
