//! The owner's readers (Kotlin `admin/AdminRoutes.kt` `GET /admin/overview` and `GET /admin/readers`, and
//! `auth/SignInRoutes.kt`): a reader's permissions page, the owner's change to it, handing a reader back to the
//! provider's groups, the email a reader signs in with at the provider, and unlinking their provider account.
//!
//! Every route refuses in Kotlin's order. The owner's pages make their reply private only once the reader is known,
//! so a reader missing then is refused with the private headers twice; every refusal before that carries them once.
//! Permissions, groups and sign-in emails are read from the database on every request by both servers, so nothing
//! here asks Kotlin to forget anything.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_accounts::permissions::{self, ReaderPermissions, Stored};
use wordperch_accounts::upstream::{self, Linked};
use wordperch_accounts::{Error, identity, now, oidc_sign_in, owner_readers, reader};
use wordperch_api::types::PluginStatus;
use wordperch_domain::kotlin;
use wordperch_library::catalog::query;
use wordperch_library::showcase::Showcase;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, owner_session, untrusted};
use super::script_keys;
use super::support::{error, failure_after_private};

/// One route, by method and path, with the reader it names.
#[derive(Debug, Clone)]
pub(super) enum Route {
    /// `GET /admin/overview`.
    Overview,
    /// `GET /admin/readers`.
    Readers,
    /// `GET /admin/readers/{id}/permissions`.
    Permissions(String),
    /// `PUT /admin/readers/{id}/permissions`.
    ChangePermissions(String),
    /// `DELETE /admin/readers/{id}/permissions`: back to the provider's groups.
    GroupPermissions(String),
    /// `PUT /admin/readers/{id}/sign-in`.
    SignInEmail(String),
    /// `DELETE /admin/readers/{id}/sign-in/oidc`.
    Unlink(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "admin/overview") => return Some(Route::Overview),
        (&Method::GET, "admin/readers") => return Some(Route::Readers),
        _ => {}
    }
    let (id, action) = local.strip_prefix("admin/readers/")?.split_once('/')?;
    let id = super::segment(id)?;
    Some(match (method, action) {
        (&Method::GET, "permissions") => Route::Permissions(id),
        (&Method::PUT, "permissions") => Route::ChangePermissions(id),
        (&Method::DELETE, "permissions") => Route::GroupPermissions(id),
        (&Method::PUT, "sign-in") => Route::SignInEmail(id),
        (&Method::DELETE, "sign-in/oidc") => Route::Unlink(id),
        _ => return None,
    })
}

/// Answers an owner's readers route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Overview => overview(api, &call.parts).await,
        Route::Readers => readers(api, &call.parts).await,
        Route::Permissions(id) => permissions(api, &call.parts, id).await,
        Route::ChangePermissions(id) => change_permissions(api, &mut call, id).await,
        Route::GroupPermissions(id) => group_permissions(api, &call.parts, id).await,
        Route::SignInEmail(id) => sign_in_email(api, &mut call, id).await,
        Route::Unlink(id) => unlink(api, &call.parts, id).await,
    };
    finish(call, Private::After, result)
}

/// What Admin's overview says (Kotlin `AdminOverview`, every field written).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    version: &'static str,
    uptime_seconds: u64,
    kavita_origin: Option<String>,
    books: Option<i32>,
    readers: i64,
    devices: i64,
    plugins: usize,
    plugins_waiting: usize,
    sign_in_covers: usize,
    health: Health,
}

/// `GET /admin/overview`. The plugins counted are the front door's; with plugins left to Kotlin, Kotlin answers.
async fn overview(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    if !api.config.runs_plugins() {
        return Err(Stop::Forward);
    }
    let served = api.library_served().await.ok_or(Stop::Forward)?;
    let counts = api
        .db(|store| store.read(|db| owner_readers::counts(db, now())))
        .await?;
    let books = counts.books.map_err(|_| Stop::Forward)?;
    let (plugins, plugins_waiting) = match api.plugin_host().await {
        None => (0, 0),
        Some(host) => {
            let listed = host
                .list()
                .map_err(|_| Stop::Fail(Error::Internal("the plugins could not be listed")))?;
            let waiting = listed
                .iter()
                .filter(|p| p.status == PluginStatus::AwaitingApproval)
                .count();
            (listed.len(), waiting)
        }
    };
    let connection = if served {
        api.db(|store| store.read(reader::active_connection)).await?
    } else {
        None
    };
    let (assets, state) = (api.config.assets.clone(), api.config.state.clone());
    let (covers, health) = tokio::task::spawn_blocking(move || {
        let covers = connection.map_or(0, |c| Showcase::new(&assets, &c).slots().len());
        (covers, health(&state))
    })
    .await
    .map_err(|_| Stop::Fail(Error::Internal("the overview could not be read")))?;
    Ok(ok(&Overview {
        version: wordperch_mcp::rpc::SERVER_VERSION.trim(),
        uptime_seconds: api.started.elapsed().as_secs(),
        kavita_origin: counts.origin,
        books,
        readers: counts.readers,
        devices: counts.devices,
        plugins,
        plugins_waiting,
        sign_in_covers: covers,
        health,
    }))
}

/// `GET /admin/readers`.
async fn readers(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let readers = api.db(|store| store.read(|db| owner_readers::list(db, now()))).await?;
    Ok(ok(&readers))
}

/// Kotlin's `uuidFormat` check on the path's reader, refused as a reader not found.
fn reader_id(id: &str) -> Result<(), Stop> {
    if wordperch_reading::remote::is_uuid(id) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure("provider_reader_not_found")))
    }
}

/// Kotlin's `sourceOwner`, then the reader's ID: the owner's script key, or a trusted `Origin` and the owner's
/// session. Any other key needs the `Origin` as a browser does.
async fn source_owner(api: &Arc<Api>, parts: &Parts, id: &str) -> Result<(), Stop> {
    if !script_keys::owner_key(parts) {
        let origin = parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
        if !api.trusted(origin) {
            return Err(untrusted());
        }
        owner_session(api, parts).await?;
    }
    reader_id(id)
}

/// `readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")` inside a route's transaction.
fn known(db: &rusqlite::Connection, id: &str) -> wordperch_accounts::Result<()> {
    owner_readers::name(db, id)?
        .map(drop)
        .ok_or(Error::Failure("provider_reader_not_found"))
}

/// `GET /admin/readers/{id}/permissions`.
async fn permissions(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    owner(api, parts).await?;
    reader_id(&id)?;
    page(api, id).await
}

/// One library ID as Kotlin's `ProviderIdSerializer` reads it: a primitive's content. A number that isn't a whole
/// one, whose text serde doesn't keep, is left to Kotlin with the rest of the body.
struct LibraryId(String);

impl<'de> Deserialize<'de> for LibraryId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::String(text) => Ok(Self(text)),
            Value::Number(n) if n.is_i64() || n.is_u64() => Ok(Self(n.to_string())),
            Value::Bool(b) => Ok(Self(b.to_string())),
            Value::Null => Ok(Self("null".into())),
            _ => Err(serde::de::Error::custom("ID expected")),
        }
    }
}

const fn yes() -> bool {
    true
}

/// `ReaderPermissions` as the owner sends it: Kotlin's default `Json`, so unknown keys are refused.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
struct PermissionsInput {
    #[serde(default)]
    libraries: Option<Vec<LibraryId>>,
    #[serde(default = "yes")]
    download: bool,
    #[serde(default = "yes")]
    upload: bool,
    #[serde(default = "yes")]
    metadata: bool,
    #[serde(default = "yes")]
    intelligence: bool,
    #[serde(default)]
    daily_requests: Option<i32>,
    #[serde(default)]
    monthly_requests: Option<i32>,
}

/// The longest library ID (`LibraryIds.MAX`) and the largest request limit (`ReaderPermissions.MAX_REQUESTS`).
const MAX_LIBRARY_ID: usize = 256 + 19;
const MAX_REQUESTS: i32 = 100_000;

impl PermissionsInput {
    /// The route's own check: at most 1,000 libraries, each `providerIdParam`, and `limitsValid()`.
    fn valid(&self) -> bool {
        let id = |id: &LibraryId| {
            !id.0.is_empty() && kotlin::utf16_len(&id.0) <= MAX_LIBRARY_ID && !id.0.chars().any(kotlin::is_iso_control)
        };
        let libraries = self
            .libraries
            .as_ref()
            .is_none_or(|l| l.len() <= 1000 && l.iter().all(id));
        let limit = |v: Option<i32>| v.is_none_or(|v| (1..=MAX_REQUESTS).contains(&v));
        let ordered = match (self.daily_requests, self.monthly_requests) {
            (Some(daily), Some(monthly)) => daily <= monthly,
            _ => true,
        };
        libraries && limit(self.daily_requests) && limit(self.monthly_requests) && ordered
    }

    fn stored(self) -> Stored {
        Stored {
            libraries: self.libraries.map(|l| l.into_iter().map(|id| id.0).collect()),
            download: self.download,
            upload: self.upload,
            metadata: self.metadata,
            intelligence: self.intelligence,
            daily_requests: self.daily_requests.map(i64::from),
            monthly_requests: self.monthly_requests.map(i64::from),
        }
    }
}

/// `PUT /admin/readers/{id}/permissions`: the owner's own choice, kept as theirs.
async fn change_permissions(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let input: PermissionsInput = call.json(16_384).await?;
    if !input.valid() {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_permissions",
        )));
    }
    let chosen = input.stored();
    let reader = id.clone();
    api.db(move |store| {
        store.write(|tx| {
            known(tx, &reader)?;
            permissions::write(tx, &reader, &chosen, now(), "owner")
        })
    })
    .await?;
    page(api, id).await
}

/// `DELETE /admin/readers/{id}/permissions`: the owner's choice dropped, the limits kept, and the rest from the
/// groups the provider last named (or everything, while no group is mapped).
async fn group_permissions(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts, &id).await?;
    let reader = id.clone();
    api.db(move |store| {
        store.write(|tx| {
            known(tx, &reader)?;
            let current = permissions::read_stored(tx, &reader)?;
            let now = now();
            let kept = Stored {
                daily_requests: current.daily_requests,
                monthly_requests: current.monthly_requests,
                ..Stored::default()
            };
            permissions::write(tx, &reader, &kept, now, "groups")?;
            identity::apply_groups(tx, &reader, &owner_readers::last_groups(tx, &reader)?, now)
        })
    })
    .await?;
    page(api, id).await
}

/// `ReaderSignInEmail`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmailInput {
    #[serde(default)]
    email: Option<String>,
}

/// `PUT /admin/readers/{id}/sign-in`: the email a provider account must have verified to be this reader's; blank
/// clears it.
async fn sign_in_email(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let input: EmailInput = call.json(1_024).await?;
    let email = match input.email.filter(|e| !kotlin::is_blank(e)) {
        None => None,
        Some(raw) => Some(
            identity::normal_email(&raw)
                .ok_or_else(|| Stop::Reply(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_email")))?,
        ),
    };
    let reader = id.clone();
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                known(tx, &reader)?;
                owner_readers::set_sign_in_email(tx, &reader, email.as_deref(), now())
            })
        })
        .await?;
    if !kept {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "email_in_use")));
    }
    page(api, id).await
}

/// `DELETE /admin/readers/{id}/sign-in/oidc`: the reader's provider accounts unlinked; either side can link again.
async fn unlink(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts, &id).await?;
    let reader = id.clone();
    api.db(move |store| {
        store.write(|tx| {
            known(tx, &reader)?;
            oidc_sign_in::unlink(tx, &reader)
        })
    })
    .await?;
    page(api, id).await
}

/// A library the reader's Kavita account lists (`ReaderLibrary`).
#[derive(Serialize)]
struct Library {
    id: Value,
    name: String,
}

/// The owner's view of one reader's permissions (Kotlin `ReaderPermissionsPage`, every field written).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    reader: String,
    name: String,
    permissions: ReaderPermissions,
    libraries: Vec<Library>,
    libraries_available: bool,
    oidc_linked: bool,
    sign_in_email: Option<String>,
    set_by: Option<String>,
    groups: Vec<String>,
    usage: wordperch_intelligence::usage::Summary,
}

/// What the page reads from the database: Kotlin's `permissionsPage` before it asks Kavita.
struct Facts {
    name: String,
    permissions: ReaderPermissions,
    linked: bool,
    email: Option<String>,
    set_by: Option<String>,
    groups: Vec<String>,
    usage: wordperch_intelligence::usage::Summary,
}

/// Kotlin's `permissionsPage`, made after the reply is private: a reader missing now is refused with the private
/// headers twice.
async fn page(api: &Arc<Api>, id: String) -> Result<Response, Stop> {
    let reader = id.clone();
    let read = api
        .db(move |store| {
            store.read(|db| {
                let usage = wordperch_intelligence::usage::summary(db, &reader, now())?;
                let name = owner_readers::name(db, &reader)?.ok_or(Error::Failure("provider_reader_not_found"))?;
                let linked = owner_readers::oidc_linked(db, &reader)?;
                let email = owner_readers::sign_in_email(db, &reader)?;
                let set_by = permissions::set_by(db, &reader)?;
                let mut groups = owner_readers::last_groups(db, &reader)?;
                groups.sort_by(|a, b| kotlin::compare(a, b));
                Ok(Facts {
                    name,
                    permissions: permissions::read(db, &reader)?,
                    linked,
                    email,
                    set_by,
                    groups,
                    usage,
                })
            })
        })
        .await;
    let read = read.map_err(|e| Stop::Reply(failure_after_private(&e)))?;
    let libraries = kavita_libraries(api, &id).await?;
    Ok(ok(&Page {
        reader: id,
        name: read.name,
        permissions: read.permissions,
        libraries_available: libraries.is_some(),
        libraries: libraries.unwrap_or_default(),
        oidc_linked: read.linked,
        sign_in_email: read.email,
        set_by: read.set_by,
        groups: read.groups,
        usage: read.usage,
    }))
}

/// Kotlin's `kavitaLibrariesOf`: the libraries the reader's own Kavita account lists, by name in lower case, or
/// `None` when they can't be listed now (no library served, the reader not active, no key, Kavita refusing or
/// unreachable, or another account behind the key). Production builds no library beside the first, so no other
/// library's sections are added.
async fn kavita_libraries(api: &Arc<Api>, id: &str) -> Result<Option<Vec<Library>>, Stop> {
    if !api.library_served().await.ok_or(Stop::Forward)? {
        return Ok(None);
    }
    let aead = api.aead().ok_or(Stop::Forward)?;
    let p = id.to_owned();
    let found = api
        .db(move |store| {
            store.read(
                |db| -> wordperch_accounts::Result<Option<(String, Linked, Option<String>)>> {
                    let Some(connection) = reader::active_connection(db)? else {
                        return Ok(None);
                    };
                    let linked = match upstream::scheduled(db, &p, &connection) {
                        Ok(linked) => linked,
                        Err(Error::Failure(_)) => return Ok(None),
                        Err(e) => return Err(e),
                    };
                    let base = owner_readers::active_source(db)?.map(|(_, base)| base);
                    Ok(Some((connection, linked, base)))
                },
            )
        })
        .await?;
    let Some((connection, linked, base)) = found else {
        return Ok(None);
    };
    let kavita = base.and_then(|b| api.kavita(&b)).ok_or(Stop::Forward)?;
    let upstream_id = linked.upstream_id.clone();
    let key = api
        .db(move |store| Ok(upstream::key(store, &aead, &linked, &connection, now())))
        .await?;
    let Ok(key) = key else { return Ok(None) };
    match kavita.linked(&key).await {
        Ok(account) if account.id == upstream_id => {}
        _ => return Ok(None),
    }
    let Ok(sections) = kavita.libraries(&key).await else {
        return Ok(None);
    };
    let upstream_id =
        |id: &str| !id.is_empty() && kotlin::utf16_len(id) <= 256 && !id.chars().any(kotlin::is_iso_control);
    if !sections.iter().all(|s| upstream_id(&s.id)) {
        return Ok(None);
    }
    let mut libraries: Vec<(String, Library)> = sections
        .into_iter()
        .map(|s| {
            let id = permissions::provider_id(&query::qualify(&s.id));
            (s.name.to_lowercase(), Library { id, name: s.name })
        })
        .collect();
    libraries.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    Ok(Some(libraries.into_iter().map(|(_, l)| l).collect()))
}

/// The machine's load as Admin shows it (Kotlin `ServerHealth`): the JVM's `OperatingSystemMXBean` and the state
/// folder's file store, read here from `/proc` and `statvfs`. Each value is `None` where it can't be read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Health {
    cpu_percent: Option<i64>,
    memory_percent: Option<i64>,
    disk_percent: Option<i64>,
    disk_used_bytes: Option<i64>,
    disk_total_bytes: Option<i64>,
}

fn health(state: &Path) -> Health {
    let disk = rustix::fs::statvfs(state).ok().and_then(|s| {
        let total = i64::try_from(s.f_blocks.checked_mul(s.f_frsize)?).ok()?;
        let usable = i64::try_from(s.f_bavail.checked_mul(s.f_frsize)?).ok()?;
        Some((total - usable, total))
    });
    Health {
        cpu_percent: cpu_percent(),
        memory_percent: memory_percent(),
        disk_percent: disk.and_then(|(used, total)| (total > 0).then(|| used * 100 / total)),
        disk_used_bytes: disk.map(|(used, _)| used),
        disk_total_bytes: disk.map(|(_, total)| total),
    }
}

/// The last `/proc/stat` sample: busy and total ticks of every CPU.
static CPU: Mutex<(u64, u64)> = Mutex::new((0, 0));

/// The share of the machine's CPU time spent busy since the last overview (since boot for the first), as the JDK's
/// `getCpuLoad()` measures it between calls: user, nice, system, IRQ and soft IRQ over those and idle and I/O wait.
fn cpu_percent() -> Option<i64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let ticks: Vec<u64> = stat
        .lines()
        .next()?
        .strip_prefix("cpu ")?
        .split_whitespace()
        .take(7)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [user, nice, system, idle, iowait, irq, softirq] = ticks[..] else {
        return None;
    };
    let busy = user + nice + system + irq + softirq;
    let total = busy + idle + iowait;
    let mut last = CPU.lock().unwrap_or_else(PoisonError::into_inner);
    let (busy_since, total_since) = (busy.saturating_sub(last.0), total.saturating_sub(last.1));
    *last = (busy, total);
    let percent = (busy_since.min(total_since) * 100)
        .checked_div(total_since)
        .unwrap_or(0);
    i64::try_from(percent).ok()
}

/// Memory in use as the JDK counts it: all of it but the free pages (`MemTotal` less `MemFree`).
fn memory_percent() -> Option<i64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let field = |name: &str| -> Option<i64> {
        info.lines()
            .find_map(|l| l.strip_prefix(name))?
            .trim()
            .strip_suffix("kB")?
            .trim()
            .parse()
            .ok()
    };
    let (total, free) = (field("MemTotal:")?, field("MemFree:")?);
    (total > 0).then(|| (total - free) * 100 / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const READER: &str = "5ef05d00-0000-4000-8000-000000000001";

    #[test]
    fn routes_name_the_reader() {
        assert!(matches!(route(&Method::GET, "admin/overview"), Some(Route::Overview)));
        assert!(matches!(route(&Method::GET, "admin/readers"), Some(Route::Readers)));
        let page = format!("admin/readers/{READER}/permissions");
        assert!(matches!(route(&Method::PUT, &page), Some(Route::ChangePermissions(id)) if id == READER));
        assert!(matches!(
            route(&Method::DELETE, &page),
            Some(Route::GroupPermissions(_))
        ));
        let unlink = format!("admin/readers/{READER}/sign-in/oidc");
        assert!(matches!(route(&Method::DELETE, &unlink), Some(Route::Unlink(_))));
        // Any ID is the route's: a malformed one is refused as a reader not found, as Kotlin does.
        assert!(matches!(
            route(&Method::GET, "admin/readers/x/permissions"),
            Some(Route::Permissions(_))
        ));
        assert!(route(&Method::POST, &page).is_none());
        assert!(route(&Method::GET, "admin/readers/x/other").is_none());
        assert!(route(&Method::PUT, "admin/overview").is_none());
    }

    fn input(body: &str) -> Result<PermissionsInput, serde_json::Error> {
        serde_json::from_str(body)
    }

    #[test]
    fn library_ids_are_read_as_kotlin_reads_them() {
        let read = input(r#"{"libraries": [1, "2", true, null, 18446744073709551615]}"#).unwrap();
        let ids: Vec<String> = read.libraries.unwrap().into_iter().map(|id| id.0).collect();
        assert_eq!(ids, ["1", "2", "true", "null", "18446744073709551615"]);
        // Left to Kotlin: a fraction, `-0`, an object, an unknown key, a limit that isn't a whole number.
        for body in [
            r#"{"libraries": [1.5]}"#,
            r#"{"libraries": [-0]}"#,
            r#"{"libraries": [{}]}"#,
            r#"{"other": 1}"#,
            r#"{"dailyRequests": 1.0}"#,
        ] {
            assert!(input(body).is_err(), "{body}");
        }
    }

    #[test]
    fn permissions_are_checked_as_the_route_does() {
        assert!(input("{}").unwrap().valid());
        assert!(
            input(r#"{"dailyRequests": 100000, "monthlyRequests": 100000}"#)
                .unwrap()
                .valid()
        );
        for body in [
            r#"{"dailyRequests": 0}"#,
            r#"{"monthlyRequests": 100001}"#,
            r#"{"dailyRequests": 9, "monthlyRequests": 8}"#,
            r#"{"libraries": [""]}"#,
            r#"{"libraries": ["a\u0001"]}"#,
        ] {
            assert!(!input(body).unwrap().valid(), "{body}");
        }
        let longest = format!(r#"{{"libraries": ["{}"]}}"#, "x".repeat(MAX_LIBRARY_ID));
        assert!(input(&longest).unwrap().valid());
        let longer = format!(r#"{{"libraries": ["{}"]}}"#, "x".repeat(MAX_LIBRARY_ID + 1));
        assert!(!input(&longer).unwrap().valid());
        let many = format!(r#"{{"libraries": [{}]}}"#, vec!["1"; 1001].join(","));
        assert!(!input(&many).unwrap().valid());
    }

    #[test]
    fn health_reads_this_machine() {
        let health = health(Path::new("/"));
        assert!(health.disk_total_bytes.unwrap_or(0) > 0);
        assert!(health.memory_percent.is_some_and(|p| (0..=100).contains(&p)));
    }
}
