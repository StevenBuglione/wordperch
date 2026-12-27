mod checkup;
mod watch;

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_backup_storage_api::Choices as _;
use wordperch_contract::types as t;
use wordperch_core::language::Language;
use wordperch_jobs_api::Backup as _;
use wordperch_jobs_api::alerts::{AlertKind, Alerts as _, Finding, SNOOZE};
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::inbox::told::Told;
use wordperch_library_api::inbox::{Inbox as _, Post};
use wordperch_library_api::members::Members as _;
use wordperch_plugins_api::host::Host as _;
use wordperch_store::now;

use super::account::{Call, Private, Stop, finish, ok, sent_from_here};
use super::support::error;
use super::{Api, ApiConfig};
use crate::Services;
pub use checkup::checkup;
use watch::{Facts, Reached, Reaches};
use wordperch_address_api::Addresses as _;

const FIRST: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_mins(5);
const PROBE_REST: Duration = Duration::from_mins(4);
const FRESH: Duration = Duration::from_secs(20);
const PROBE_CONNECT: Duration = Duration::from_secs(5);
const PROBE_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Snooze(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "admin/alerts" {
        return (*method == Method::GET).then_some(Route::List);
    }
    let id = local.strip_prefix("admin/alerts/")?.strip_suffix("/snooze")?;
    (*method == Method::POST).then(|| super::segment(id).map(Route::Snooze))?
}

#[derive(Debug, Default)]
pub(super) struct State {
    asked: tokio::sync::Notify,
    looked: Mutex<Option<Instant>>,
    reaches: Mutex<Reaches>,
}

impl State {
    pub(super) fn look(&self) {
        self.asked.notify_one();
    }

    fn look_if_stale(&self) {
        let looked = *self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        if looked.is_none_or(|at| at.elapsed() > FRESH) {
            self.look();
        }
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::List => list(api).await,
        Route::Snooze(id) => snooze(api, &call.parts, &id).await,
    };
    Ok(finish(Private::After, result))
}

async fn list<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    Ok(ok(&fresh(api).await?))
}

pub(super) async fn fresh<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<t::ServerAlerts> {
    api.alerts.look_if_stale();
    listed(api).await
}

async fn listed<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<t::ServerAlerts> {
    let (standing, set_aside) = api
        .db(|store| {
            let now = now();
            store.read(|db| Ok((S::Jobs::standing(db, now)?, S::Jobs::set_aside(db, now)?)))
        })
        .await?;
    Ok(t::ServerAlerts {
        alerts: standing.into_iter().map(shown).collect(),
        set_aside: set_aside.into_iter().map(shown).collect(),
    })
}

fn shown(found: Finding) -> t::ServerAlert {
    t::ServerAlert {
        id: if found.subject.is_empty() {
            found.kind.name().to_owned()
        } else {
            format!("{}:{}", found.kind.name(), found.subject)
        },
        kind: found.kind.name().to_owned(),
        since: found.since,
        name: Some(found.name).filter(|name| !name.is_empty()),
        action: found.kind.action().map(str::to_owned),
    }
}

async fn snooze<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: &str) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let missing = || Stop::Reply(error(StatusCode::NOT_FOUND, "alert_not_found"));
    let (kind, subject) = id.split_once(':').unwrap_or((id, ""));
    let kind = AlertKind::parse(kind).ok_or_else(missing)?;
    let subject = subject.to_owned();
    let put_off = api
        .db(move |store| store.write(|tx| Ok(S::Jobs::snooze(tx, kind, &subject, now() + SNOOZE)?)))
        .await?;
    if !put_off {
        return Err(missing());
    }
    Ok(ok(&listed(api).await?))
}

pub(super) fn age<S: Services>(api: &Api<S>, now: i64) -> i64 {
    watch::age(&api.config.state, api.started, now)
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let mut wait = FIRST;
        loop {
            drop(tokio::time::timeout(wait, api.alerts.asked.notified()).await);
            wait = EVERY;
            api.queue.started().await;
            if let Err(error) = round(&api).await {
                tracing::warn!(%error, "The server's own checks could not finish");
            }
            *api.alerts.looked.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        }
    });
}

fn stored<S: Services>(config: &ApiConfig, db: &rusqlite::Connection, now: i64) -> wordperch_store::Result<Facts> {
    use wordperch_updates_api::Updates as _;
    let updates = S::Updates::open(config.updates.clone()).view();
    Ok(Facts {
        now,
        nightly: config.upkeep.nightly_backups,
        failed: S::Jobs::failed_backup(db)?,
        newest: super::backups::newest(&S::Jobs::list_saved(&config.backups)),
        copies: S::BackupStorage::status(db)?,
        full: [&config.state, &config.assets, &config.backups]
            .into_iter()
            .filter_map(|folder| super::readers::disk(folder))
            .filter(|(_, total)| *total > 0)
            .map(|(used, total)| used.saturating_mul(100) / total)
            .max(),
        newer: super::updates::worth_telling(&config.upkeep, S::Jobs::release(db)?.as_ref(), &updates),
        went_wrong: updates
            .failed_by_itself()
            .map(|change| (change.version.clone(), change.at)),
        ..Facts::default()
    })
}

struct Shelf {
    id: String,
    name: String,
    kind: String,
    location: String,
    ready: bool,
}

async fn round<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let owned = api
        .db(|store| store.read(|db| Ok(S::AccountsOwner::name(db)?.is_some())))
        .await?;
    if !owned {
        return Ok(());
    }
    let shelves = shelves(api).await?;
    probe(api, &shelves).await;
    let plugins = match api.plugin_host().await {
        Some(host) => host.list().unwrap_or_default(),
        None => Vec::new(),
    };
    let named = |statuses: &[t::PluginStatus]| -> Vec<(String, String)> {
        plugins
            .iter()
            .filter(|plugin| statuses.contains(&plugin.status))
            .map(|plugin| (plugin.id.clone(), plugin.name.clone()))
            .collect()
    };
    let approvals = named(&[t::PluginStatus::AwaitingApproval]);
    let broken = named(&[t::PluginStatus::Failed, t::PluginStatus::Invalid]);
    let worker = Arc::clone(api);
    api.db(move |store| {
        let now = now();
        let config = &worker.config;
        let facts = store.read(|db| {
            Ok::<_, wordperch_store::Error>(Facts {
                running_for: watch::age(&config.state, worker.started, now),
                shelves: shelves.into_iter().map(|shelf| (shelf.id, shelf.name)).collect(),
                approvals,
                broken,
                address: worker.address.status(),
                ..stored::<S>(config, db, now)?
            })
        })?;
        let round = {
            let reaches = worker.alerts.reaches.lock().unwrap_or_else(PoisonError::into_inner);
            facts.round(&reaches)
        };
        store.write(|tx| {
            let started = S::Jobs::settle(tx, &round)?;
            tell::<S>(tx, &started, now)
        })
    })
    .await
}

fn tell<S: Services>(tx: &rusqlite::Transaction<'_>, started: &[Finding], now: i64) -> wordperch_store::Result<()> {
    if started.is_empty() {
        return Ok(());
    }
    let readers = S::AccountsAdminTrust::linked_accounts(tx)?;
    for found in started.iter().filter(|found| found.kind != AlertKind::PluginFailed) {
        let problem = watch::problem(found);
        let source = format!("server-alert:{}:{}:{}", found.kind.name(), found.subject, found.since);
        let told = Told::ServerAlert {
            kind: found.kind.name().to_owned(),
            name: found.name.clone(),
            title: problem.message.clone(),
            cause: problem.cause.clone(),
        };
        for principal in &readers {
            let post = Post {
                principal,
                kind: "admin",
                title: &problem.message,
                body: &problem.cause,
                told: Some(&told),
                source: &source,
                book: None,
                spoiler_chapter: None,
            };
            S::LibraryInbox::post(tx, &post, now)?;
        }
    }
    Ok(())
}

async fn shelves<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<Vec<Shelf>> {
    let served = api.serves_library().await;
    let listed = api
        .db(move |store| store.read(|db| Ok(listed_shelves::<S>(db, served)?)))
        .await?;
    let mut running = Vec::new();
    for shelf in listed {
        let off = match super::catalog::plugin_of(&shelf.kind) {
            Some(plugin) => super::marketplace::need(api, plugin, Language::English).await.is_some(),
            None => false,
        };
        if !off {
            running.push(shelf);
        }
    }
    Ok(running)
}

fn listed_shelves<S: Services>(db: &rusqlite::Connection, served: bool) -> rusqlite::Result<Vec<Shelf>> {
    Ok(S::LibraryMembers::libraries(db, served)?
        .libraries
        .into_iter()
        .filter(|library| library.state != "disabled")
        .map(|library| Shelf {
            ready: library.state == "connected",
            id: library.id,
            name: library.name,
            kind: library.kind,
            location: library.location,
        })
        .collect())
}

async fn probe<S: Services>(api: &Arc<Api<S>>, shelves: &[Shelf]) {
    let rested = api
        .alerts
        .reaches
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .begin(PROBE_REST);
    if !rested {
        return;
    }
    for shelf in shelves {
        let answer = reach::<S>(api.config.kavita_ca.as_deref(), shelf).await;
        let mut reaches = api.alerts.reaches.lock().unwrap_or_else(PoisonError::into_inner);
        reaches.heard(&shelf.id, answer, now());
    }
}

async fn reach<S: Services>(ca: Option<&Path>, shelf: &Shelf) -> Reached {
    let remote = shelf.location.starts_with("http://") || shelf.location.starts_with("https://");
    if !remote {
        return Reached::when(shelf.ready);
    }
    if shelf.kind.eq_ignore_ascii_case("kavita") {
        let Ok(client) = S::KavitaClient::new(shelf.location.trim_end_matches('/'), ca) else {
            return Reached::Unknown;
        };
        let answer = client.account("").await;
        return Reached::when(!answer.is_err_and(|failure| {
            matches!(
                failure.0,
                "upstream_unavailable" | "upstream_dns_error" | "upstream_tls_error"
            )
        }));
    }
    let Some(client) = wordperch_net::client(PROBE_CONNECT, PROBE_WAIT) else {
        return Reached::Unknown;
    };
    let answer = client.get(&shelf.location).send().await;
    Reached::when(answer.is_ok_and(|answer| !answer.status().is_server_error()))
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests {
    use super::*;
    use wordperch_store::migrations;

    #[test]
    fn an_alert_is_told_once_to_each_linked_owner_and_to_nobody_else() {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        for migration in migrations() {
            db.execute_batch(migration.sql).unwrap();
        }
        db.execute_batch(
            "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'https://fixture.example');
             INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
               VALUES('ann','c1','1','Ann',x'01',1),('bea','c1','2','Bea',x'01',1);",
        )
        .unwrap();
        let found = Finding {
            kind: AlertKind::DiskFull,
            subject: String::new(),
            name: "93%".to_owned(),
            since: 100,
        };
        let tx = db.transaction().unwrap();
        let started = std::slice::from_ref(&found);
        let told = |tx: &rusqlite::Transaction<'_>| {
            tx.prepare("SELECT principal_id||' '||kind FROM reader_inbox_item")
                .unwrap()
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        tell::<crate::Tested>(&tx, started, 100).unwrap();
        assert!(told(&tx).is_empty(), "nobody is linked yet");
        tx.execute_batch("INSERT INTO admin_account(principal_id,linked_at) VALUES('ann',1)")
            .unwrap();
        tell::<crate::Tested>(&tx, started, 100).unwrap();
        tell::<crate::Tested>(&tx, started, 200).unwrap();
        assert_eq!(told(&tx), ["ann admin"]);
    }

    #[test]
    fn an_alerts_id_leads_back_to_it() {
        let found = |subject: &str| {
            shown(Finding {
                kind: AlertKind::ApprovalWaiting,
                subject: subject.to_owned(),
                name: String::new(),
                since: 1,
            })
        };
        assert_eq!(found("").id, "approval_waiting");
        assert_eq!(found("org.example:x").id, "approval_waiting:org.example:x");
        assert_eq!(
            "approval_waiting:org.example:x".split_once(':'),
            Some(("approval_waiting", "org.example:x"))
        );
    }
}
