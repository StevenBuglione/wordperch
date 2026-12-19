use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::identity::Identity as _;
use wordperch_accounts_api::oidc_sign_in::OidcSignIn as _;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_intelligence_api::usage::UsageCalls as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_plugins_api::host::Host as _;
use wordperch_reading_api::remote::Remote as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_accounts_api::permissions;
use wordperch_accounts_api::permissions::{ReaderPermissions, Stored};
use wordperch_accounts_api::upstream::Linked;
use wordperch_contract::types::PluginStatus;
use wordperch_core::json::Literal as LibraryId;
use wordperch_core::utf16;
use wordperch_library_api::showcase::Covers as _;
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, owner_session, untrusted};
use super::script_keys;
use super::support::{error, failure_after_private};
use crate::Ports;
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Overview,
    Readers,
    Permissions(String),
    ChangePermissions(String),
    GroupPermissions(String),
    SignInEmail(String),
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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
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
    Ok(finish(Private::After, result))
}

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

async fn overview<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let served = api.serves_library().await;
    let counts = api
        .db(|store| store.read(|db| S::AccountsOwnerReaders::counts(db, now())))
        .await?;
    let books = counts.books;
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
        api.db(|store| store.read(S::AccountsReader::active_connection)).await?
    } else {
        None
    };
    let (assets, state) = (api.config.assets.clone(), api.config.state.clone());
    let (covers, health) = tokio::task::spawn_blocking(move || {
        let covers = connection.map_or(0, |c| S::LibraryShowcase::new(&assets, &c).slots().len());
        (covers, health(&state))
    })
    .await
    .map_err(|_| Stop::Fail(Error::Internal("the overview could not be read")))?;
    Ok(ok(&Overview {
        version: wordperch_mcp_api::rpc::SERVER_VERSION.trim(),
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

async fn readers<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let readers = api
        .db(|store| store.read(|db| S::AccountsOwnerReaders::list(db, now())))
        .await?;
    Ok(ok(&readers))
}

fn reader_id<S: Services>(id: &str) -> Result<(), Stop> {
    if S::ReadingRemote::is_uuid(id) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure("provider_reader_not_found")))
    }
}

async fn source_owner<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: &str) -> Result<(), Stop> {
    if !script_keys::owner_key(parts) {
        let origin = parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
        if !api.trusted(origin) {
            return Err(untrusted());
        }
        owner_session(api, parts).await?;
    }
    reader_id::<S>(id)
}

fn known<S: Services>(db: &rusqlite::Connection, id: &str) -> wordperch_store::Result<()> {
    S::AccountsOwnerReaders::name(db, id)?
        .map(drop)
        .ok_or(Error::Failure("provider_reader_not_found"))
}

async fn permissions<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    owner(api, parts).await?;
    reader_id::<S>(&id)?;
    page(api, id).await
}

const fn yes() -> bool {
    true
}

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

const MAX_LIBRARY_ID: usize = 256 + 19;
const MAX_REQUESTS: i32 = 100_000;

impl PermissionsInput {
    fn valid(&self) -> bool {
        let id = |id: &LibraryId| {
            !id.0.is_empty() && utf16::utf16_len(&id.0) <= MAX_LIBRARY_ID && !id.0.chars().any(utf16::is_iso_control)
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

async fn change_permissions<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let input: PermissionsInput = call.json(16_384, "invalid_permissions").await?;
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
            known::<S>(tx, &reader)?;
            S::AccountsPermissions::write(tx, &reader, &chosen, now(), "owner")
        })
    })
    .await?;
    page(api, id).await
}

async fn group_permissions<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts, &id).await?;
    let reader = id.clone();
    api.db(move |store| {
        store.write(|tx| {
            known::<S>(tx, &reader)?;
            let current = S::AccountsPermissions::read_stored(tx, &reader)?;
            let now = now();
            let kept = Stored {
                daily_requests: current.daily_requests,
                monthly_requests: current.monthly_requests,
                ..Stored::default()
            };
            S::AccountsPermissions::write(tx, &reader, &kept, now, "groups")?;
            S::AccountsIdentity::apply_groups(tx, &reader, &S::AccountsOwnerReaders::last_groups(tx, &reader)?, now)
        })
    })
    .await?;
    page(api, id).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmailInput {
    #[serde(default)]
    email: Option<String>,
}

async fn sign_in_email<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let input: EmailInput = call.json(1_024, "invalid_email").await?;
    let email = match input.email.filter(|e| !utf16::is_blank(e)) {
        None => None,
        Some(raw) => Some(
            S::AccountsIdentity::normal_email(&raw)
                .ok_or_else(|| Stop::Reply(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_email")))?,
        ),
    };
    let reader = id.clone();
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                known::<S>(tx, &reader)?;
                S::AccountsOwnerReaders::set_sign_in_email(tx, &reader, email.as_deref(), now())
            })
        })
        .await?;
    if !kept {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "email_in_use")));
    }
    page(api, id).await
}

async fn unlink<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts, &id).await?;
    let reader = id.clone();
    api.db(move |store| {
        store.write(|tx| {
            known::<S>(tx, &reader)?;
            S::AccountsOidcSignIn::unlink(tx, &reader)
        })
    })
    .await?;
    page(api, id).await
}

#[derive(Serialize)]
struct Library {
    id: Value,
    name: String,
}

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
    usage: wordperch_intelligence_api::usage::Summary,
}

struct Facts {
    name: String,
    permissions: ReaderPermissions,
    linked: bool,
    email: Option<String>,
    set_by: Option<String>,
    groups: Vec<String>,
    usage: wordperch_intelligence_api::usage::Summary,
}

async fn page<S: Services>(api: &Arc<Api<S>>, id: String) -> Result<Response, Stop> {
    let reader = id.clone();
    let read = api
        .db(move |store| {
            store.read(|db| {
                let usage = S::AiUsage::summary::<Ports<S>>(db, &reader, now())?;
                let name =
                    S::AccountsOwnerReaders::name(db, &reader)?.ok_or(Error::Failure("provider_reader_not_found"))?;
                let linked = S::AccountsOwnerReaders::oidc_linked(db, &reader)?;
                let email = S::AccountsOwnerReaders::sign_in_email(db, &reader)?;
                let set_by = S::AccountsPermissions::set_by(db, &reader)?;
                let mut groups = S::AccountsOwnerReaders::last_groups(db, &reader)?;
                groups.sort_by(|a, b| utf16::compare(a, b));
                Ok(Facts {
                    name,
                    permissions: S::AccountsPermissions::read(db, &reader)?,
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

async fn kavita_libraries<S: Services>(api: &Arc<Api<S>>, id: &str) -> Result<Option<Vec<Library>>, Stop> {
    if !api.serves_library().await {
        return Ok(None);
    }
    let Some(aead) = api.aead() else { return Ok(None) };
    let p = id.to_owned();
    let found = api
        .db(move |store| {
            store.read(
                |db| -> wordperch_store::Result<Option<(String, Linked, Option<String>)>> {
                    let Some(connection) = S::AccountsReader::active_connection(db)? else {
                        return Ok(None);
                    };
                    let linked = match S::AccountsUpstream::scheduled(db, &p, &connection) {
                        Ok(linked) => linked,
                        Err(Error::Failure(_)) => return Ok(None),
                        Err(e) => return Err(e),
                    };
                    let base = S::AccountsOwnerReaders::active_source(db)?.map(|(_, base)| base);
                    Ok(Some((connection, linked, base)))
                },
            )
        })
        .await?;
    let Some((connection, linked, base)) = found else {
        return Ok(None);
    };
    let Some(kavita) = base.and_then(|b| api.kavita(&b)) else {
        return Ok(None);
    };
    let upstream_id = linked.upstream_id.clone();
    let key = api
        .db(move |store| Ok(S::AccountsUpstream::key(store, &aead, &linked, &connection, now())))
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
        |id: &str| !id.is_empty() && utf16::utf16_len(id) <= 256 && !id.chars().any(utf16::is_iso_control);
    if !sections.iter().all(|s| upstream_id(&s.id)) {
        return Ok(None);
    }
    let mut libraries: Vec<(String, Library)> = sections
        .into_iter()
        .map(|s| {
            let id = permissions::provider_id(&S::LibraryCatalogQuery::qualify(&s.id));
            (s.name.to_lowercase(), Library { id, name: s.name })
        })
        .collect();
    libraries.sort_by(|a, b| utf16::compare(&a.0, &b.0));
    Ok(Some(libraries.into_iter().map(|(_, l)| l).collect()))
}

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

static CPU: Mutex<(u64, u64)> = Mutex::new((0, 0));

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
        assert!(matches!(
            route(&Method::GET, "admin/readers/x/permissions"),
            Some(Route::Permissions(_))
        ));
        assert!(route(&Method::POST, &page).is_none());
        assert!(route(&Method::GET, "admin/readers/x/other").is_none());
        assert!(route(&Method::PUT, "admin/overview").is_none());
    }

    fn input(body: &str) -> Result<PermissionsInput, wordperch_core::json::Error> {
        wordperch_core::json::from_str(body)
    }

    #[test]
    fn library_ids_are_any_primitives_content() {
        let read = input(r#"{"libraries": [1, "2", true, null, 18446744073709551615, 1.50, -0, TRUE]}"#).unwrap();
        let ids: Vec<String> = read.libraries.unwrap().into_iter().map(|id| id.0).collect();
        assert_eq!(
            ids,
            ["1", "2", "true", "null", "18446744073709551615", "1.50", "-0", "TRUE"]
        );
        for body in [r#"{"libraries": [{}]}"#, r#"{"other": 1}"#, r#"{"dailyRequests": 1.0}"#] {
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
