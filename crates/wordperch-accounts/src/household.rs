//! The household's first-run setup (Kotlin `install/HouseholdSetup.kt`): where each step stands, and the owner's
//! skips, kept in `server_setting`.

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const STEPS: [&str; 5] = ["owner", "library", "preview", "invite", "read"];
const CHOICES: &str = "setup_progress";
const FOUND: &str = "setup_found";

/// What connecting the library found: names only.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub libraries: Vec<String>,
    #[serde(default)]
    pub books: i32,
    #[serde(default)]
    pub titles: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    pub state: &'static str,
}

/// `SetupProgress`, every field written.
#[derive(Debug, Serialize)]
pub struct Progress {
    pub steps: Vec<Step>,
    pub next: Option<&'static str>,
    pub found: Option<Found>,
    pub readers: i64,
    pub invitations: i64,
    pub dismissed: bool,
    pub finished: bool,
}

/// `SetupChange`, read strictly as Kotlin's default `Json` does.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub step: Option<String>,
    pub action: String,
}

/// The owner's choices, each set in insertion order as Kotlin kept them.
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

fn setting(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM server_setting WHERE name=?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

fn count(db: &Connection, sql: &str) -> Result<i64> {
    Ok(db.query_row(sql, [], |row| row.get(0))?)
}

/// Keeps what connecting the library found, for the Preview step; a reconnect replaces it (`recordFound`).
pub fn record_found(tx: &Transaction<'_>, found: &Found) -> Result<()> {
    let text = serde_json::to_string(found).map_err(|_| Error::Internal("setup found"))?;
    tx.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![FOUND, text],
    )?;
    Ok(())
}

/// Where setup stands.
pub fn progress(db: &Connection) -> Result<Progress> {
    let choices = Choices::read(db)?;
    let library = count(
        db,
        "SELECT count(*) FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id WHERE a.singleton=1",
    )? > 0;
    let readers = count(db, "SELECT count(*) FROM library_reader")?;
    let invitations = count(db, "SELECT count(*) FROM reader_invitation")?;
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
    let found = if library {
        setting(db, FOUND)?.and_then(|text| serde_json::from_str(&text).ok())
    } else {
        None
    };
    Ok(Progress {
        next: steps.iter().find(|s| s.state == "todo").map(|s| s.id),
        finished: steps.iter().all(|s| s.state == "done"),
        steps,
        found,
        readers,
        invitations,
        dismissed: choices.dismissed,
    })
}

/// Skips a step, marks Preview done, takes a skipped step back up, or dismisses setup.
pub fn change(tx: &Transaction<'_>, change: &Change) -> Result<Progress> {
    let invalid = || Error::Failure("invalid_setup_change");
    let mut c = Choices::read(tx)?;
    match change.action.as_str() {
        "dismiss" => c.dismissed = true,
        action @ ("skip" | "done" | "resume") => {
            let step = change
                .step
                .as_deref()
                .filter(|s| STEPS.contains(s) && *s != "owner")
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
