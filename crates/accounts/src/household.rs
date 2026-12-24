mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};
use wordperch_store::CachedReads as _;

use crate::{Error, Result};
pub use wordperch_accounts_api::household::{Change, Found, Progress, Step};

const STEPS: [&str; 5] = ["owner", "library", "preview", "invite", "read"];
const AI: &str = "ai";
const CHOICES: &str = "setup_progress";
const FOUND: &str = "setup_found";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Choices {
    #[serde(default)]
    skipped: Vec<String>,
    #[serde(default)]
    seen: Vec<String>,
    #[serde(default)]
    dismissed: bool,
}

impl Choices {
    fn read(db: &Connection) -> Result<Self> {
        let mut c: Self = setting(db, CHOICES)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        dedupe(&mut c.skipped);
        dedupe(&mut c.seen);
        Ok(c)
    }
}

fn dedupe(list: &mut Vec<String>) {
    let mut seen = Vec::<String>::with_capacity(list.len());
    list.retain(|s| {
        if seen.contains(s) {
            false
        } else {
            seen.push(s.clone());
            true
        }
    });
}

fn add(list: &mut Vec<String>, step: &str) {
    if !list.iter().any(|s| s == step) {
        list.push(step.to_owned());
    }
}

pub fn set_setting(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![name, value],
    )?;
    Ok(())
}

pub fn setting(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT value FROM server_setting WHERE name=?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

fn count(db: &Connection, sql: &str) -> Result<i64> {
    Ok(db.query_row_cached(sql, [], |row| row.get(0))?)
}

pub fn record_found(tx: &Transaction<'_>, found: &Found) -> Result<()> {
    let text = serde_json::to_string(found).map_err(|_| Error::Internal("setup found"))?;
    tx.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![FOUND, text],
    )?;
    Ok(())
}

pub fn progress(db: &Connection) -> Result<Progress> {
    let choices = Choices::read(db)?;
    let kavita = count(
        db,
        "SELECT count(*) FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id WHERE a.singleton=1",
    )? > 0;
    let library = kavita
        || count(
            db,
            "SELECT count(*) FROM library_member WHERE provider<>'added-private'",
        )? > 0;
    let connected = count(
        db,
        "SELECT count(*) FROM reader_credential WHERE kind='intelligence' AND state='linked'",
    )? > 0;
    let readers = count(db, "SELECT count(*) FROM library_reader")?;
    let invitations = count(db, "SELECT count(*) FROM account_invitation")?;
    let read = count(db, "SELECT count(*) FROM offline_access")? > 0;
    let skipped = |id: &str| choices.skipped.iter().any(|s| s == id);
    let waiting = !library && skipped("library");
    let steps: Vec<Step> = STEPS
        .iter()
        .map(|&id| {
            let done = match id {
                "owner" => true,
                "library" => library,
                "preview" => library && choices.seen.iter().any(|s| s == "preview"),
                "invite" => invitations > 0 || readers > 1,
                _ => read,
            };
            let state = if done {
                "done"
            } else if skipped(id) || (waiting && id != "owner") {
                "skipped"
            } else {
                "todo"
            };
            Step { id, state }
        })
        .collect();
    let ai = if connected {
        "done"
    } else if skipped(AI) {
        "skipped"
    } else {
        "todo"
    };
    let found = if kavita {
        setting(db, FOUND)?.and_then(|text| serde_json::from_str(&text).ok())
    } else {
        None
    };
    Ok(Progress {
        next: steps.iter().find(|s| s.state == "todo").map(|s| s.id),
        finished: steps.iter().all(|s| s.state == "done"),
        steps,
        ai,
        found,
        readers,
        invitations,
        dismissed: choices.dismissed,
    })
}

pub fn change(tx: &Transaction<'_>, change: &Change) -> Result<Progress> {
    let invalid = || Error::Failure("invalid_setup_change");
    let mut c = Choices::read(tx)?;
    match change.action.as_str() {
        "dismiss" => c.dismissed = true,
        action @ ("skip" | "done" | "resume") => {
            let step = change
                .step
                .as_deref()
                .filter(|s| *s == AI || (STEPS.contains(s) && *s != "owner"))
                .ok_or_else(invalid)?;
            match action {
                "skip" => add(&mut c.skipped, step),
                "done" if step == "preview" => {
                    add(&mut c.seen, step);
                    c.skipped.retain(|s| s != step);
                }
                "done" => return Err(invalid()),
                _ => {
                    c.skipped.retain(|s| s != step);
                    c.dismissed = false;
                }
            }
        }
        _ => return Err(invalid()),
    }
    let text = serde_json::to_string(&c).map_err(|_| Error::Internal("setup choices"))?;
    tx.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![CHOICES, text],
    )?;
    progress(tx)
}
