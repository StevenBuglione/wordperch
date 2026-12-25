use std::io::ErrorKind;
use std::path::Path;

use rusqlite::Connection;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_crypto::tink::{self, Aead};
use wordperch_jobs_api::alerts::{AlertKind, Alerts as _, Finding as Alert};
use wordperch_manager_api::{Check, Code, Finding, Problem};
use wordperch_store::{Look, look, now};

use super::watch::{Reached, Reaches, problem};
use super::{Shelf, listed_shelves, reach, stored};
use crate::Services;
use crate::api::ApiConfig;

pub async fn checkup<S: Services>(config: &ApiConfig, reader: &str) -> Vec<Finding> {
    let (mut found, shelves) = at_rest::<S>(config, reader);
    if let Some(shelves) = shelves {
        found.push(library::<S>(config, reader, &shelves).await);
    }
    found
}

fn at_rest<S: Services>(config: &ApiConfig, reader: &str) -> (Vec<Finding>, Option<Vec<Shelf>>) {
    let broken = |code, said: &str| (vec![Finding::broken(Check::Database, Problem::new(code, said))], None);
    let db = match look(&config.state) {
        Look::Whole(db) => db,
        Look::Nothing => {
            let new = "There is no database yet. The server makes one when it starts.";
            return (vec![Finding::good(Check::Database, new)], None);
        }
        Look::Damaged => return broken(Code::DatabaseDamaged, "The database is damaged."),
        Look::Newer => {
            return broken(
                Code::DatabaseNewer,
                "The database was made by a newer WordPerch than the one installed.",
            );
        }
        Look::Closed => return broken(Code::DatabaseUnreadable, "The database can't be opened."),
    };
    let mut found = vec![Finding::good(Check::Database, "The database is whole.")];
    let shelves = kept::<S>(config, reader, &db, &mut found).ok();
    if shelves.is_none() {
        let older = "The database isn't at this version's schema yet. The server upgrades it when it starts.";
        found.push(Finding::unknown(Check::Backups, older));
    }
    (found, shelves)
}

fn kept<S: Services>(
    config: &ApiConfig,
    reader: &str,
    db: &Connection,
    found: &mut Vec<Finding>,
) -> wordperch_store::Result<Vec<Shelf>> {
    found.push(key(config.key_file.as_deref(), db)?);
    found.push(if S::AccountsOwner::name(db)?.is_some() {
        Finding::good(Check::Owner, "The server has an owner.")
    } else {
        Finding::notice(
            Check::Owner,
            Problem::new(Code::OwnerMissing, "The server has no owner yet."),
        )
    });
    let now = now();
    let alerts = stored::<S>(config, db, now)?.round(&Reaches::default()).found;
    let plugins = S::Jobs::standing(db, now)?
        .into_iter()
        .chain(S::Jobs::set_aside(db, now)?)
        .filter(|alert| matches!(alert.kind, AlertKind::ApprovalWaiting | AlertKind::PluginFailed));
    let alerts: Vec<Finding> = alerts
        .into_iter()
        .chain(plugins)
        .map(|alert| told(&alert, reader))
        .collect();
    for (check, fine) in [
        (Check::Disk, "The disk has room."),
        (Check::Plugins, "No plugin needs attention."),
        (Check::Backups, "Backups are up to date."),
        (Check::Updates, "No newer version is known."),
    ] {
        if !alerts.iter().any(|alert| alert.check == check) {
            found.push(Finding::good(check, fine));
        }
    }
    found.extend(alerts);
    Ok(listed_shelves::<S>(db, true)?)
}

fn told(alert: &Alert, reader: &str) -> Finding {
    let mut problem = problem(alert);
    problem.message.push('.');
    let page = |name: &str| format!("{reader}#/admin/{name}");
    match alert.kind {
        AlertKind::BackupFailed | AlertKind::BackupMissing | AlertKind::CopyFailed => {
            Finding::broken(Check::Backups, problem).at(page("backups"))
        }
        AlertKind::CopyGone => Finding::notice(Check::Backups, problem).at(page("backups")),
        AlertKind::DiskFull => Finding::broken(Check::Disk, problem).at(page("backups")),
        AlertKind::LibrarySilent => Finding::broken(Check::Library, problem).at(page("libraries")),
        AlertKind::ApprovalWaiting => Finding::notice(Check::Plugins, problem).at(page("plugins")),
        AlertKind::PluginFailed => Finding::broken(Check::Plugins, problem).at(page("plugins")),
        AlertKind::ServerUpdate => Finding::notice(Check::Updates, problem),
        AlertKind::UpdateFailed => Finding::broken(Check::Updates, problem),
        AlertKind::AddressTrouble => Finding::broken(Check::Address, problem),
        AlertKind::SignInEnds => Finding::notice(Check::Address, problem),
    }
}

fn key(file: Option<&Path>, db: &Connection) -> wordperch_store::Result<Finding> {
    let broken = |code, said: String| Ok(Finding::broken(Check::Key, Problem::new(code, said)));
    let Some(path) = file else {
        return broken(Code::KeyRefused, "The server has no key file.".to_owned());
    };
    let shown = path.display();
    let missing = std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound);
    if missing {
        return if wordperch_store::holds_sealed_data(db)? {
            broken(Code::KeyLost, format!("The server's key, {shown}, is missing."))
        } else {
            Ok(Finding::good(Check::Key, "The server makes its key when it starts."))
        };
    }
    let Ok(aead) = tink::read_key(path) else {
        return broken(Code::KeyRefused, format!("The server can't use its key, {shown}."));
    };
    if opens_everything(&aead, db)? {
        Ok(Finding::good(Check::Key, "The key fits the database."))
    } else {
        broken(Code::KeyWrong, format!("The key in {shown} doesn't fit the database."))
    }
}

fn opens_everything(aead: &Aead, db: &Connection) -> wordperch_store::Result<bool> {
    Ok(wordperch_store::locks_used(db)?.iter().all(|lock| aead.may_open(lock)))
}

async fn library<S: Services>(config: &ApiConfig, reader: &str, shelves: &[Shelf]) -> Finding {
    if shelves.is_empty() {
        let none = Problem::new(Code::LibraryMissing, "No library is connected.");
        return Finding::notice(Check::Library, none).at(format!("{reader}#/admin/libraries"));
    }
    let mut silent = Vec::new();
    for shelf in shelves {
        if reach::<S>(config.kavita_ca.as_deref(), shelf).await == Reached::Silent {
            silent.push(shelf.name.as_str());
        }
    }
    if silent.is_empty() {
        return Finding::good(Check::Library, "Every library answers.");
    }
    let alert = Alert {
        kind: AlertKind::LibrarySilent,
        subject: String::new(),
        name: silent.join(", "),
        since: now(),
    };
    told(&alert, reader)
}
