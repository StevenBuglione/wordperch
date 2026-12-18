//! A reader's model settings as Settings shows and changes them (Kotlin `Library.intelligence` and
//! `Intelligence.update`). This server runs no model of its own, so the choices are the passages (`source`), the
//! server's choice (`auto`) and the reader's own accounts, each for the tasks its household path is qualified for.

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;
use wordperch_accounts::{Error, Result};

use crate::catalog::ModelOption;
use crate::preferences::{self, Preferences};
use crate::tasks::wire::{Mode, Obj, Wire, strings};
use crate::usage;

/// The tasks a reader may give a model of their own (`readingTasks`).
const READING_TASKS: [&str; 6] = ["explain", "ask", "recap", "quiz", "xray", "word"];

/// `IntelligenceChange`: new settings for the revision the reader saw.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub revision: i64,
    pub settings: Preferences,
}

/// `IntelligencePreferences`, written with every field.
fn settings(p: &Preferences, display: bool) -> Value {
    let favorites: &[String] = if display { &[] } else { &p.favorites };
    Obj::new(Mode::Full)
        .put("defaultModel", p.default_model.as_str())
        .put("tasks", Value::Object(p.tasks.clone()))
        .put("favorites", strings(favorites))
        .put("localOnly", p.local_only)
        .put("rankFavorites", p.rank_favorites)
        .put("openRouterFreeOnly", p.open_router_free_only)
        .opt("openRouterFreeModel", p.open_router_free_model.as_deref())
        .opt("openRouterFreeAcceptedAt", p.open_router_free_accepted_at)
        .put("chatFavorites", p.chat_favorites.wire(Mode::Full))
        .done()
}

/// `ModelOption`, written with every field.
fn option(o: &ModelOption) -> Value {
    Obj::new(Mode::Full)
        .put("id", o.id.as_str())
        .put("label", o.label.as_str())
        .put("service", o.service.as_str())
        .put("destination", o.destination.as_str())
        .put("tasks", strings(&o.tasks))
        .put("status", o.status.as_str())
        .put("billing", o.billing.as_str())
        .done()
}

/// `ModelOption.supportsAccount(task)`: a reader's connected account, on a household path qualified for `task`
/// (`InferencePath.ROUTER_KEY` or `CODEX_PLAN`). The default and Automatic never run on an account.
fn supports(o: &ModelOption, task: &str) -> bool {
    let path = match (o.destination.as_str(), o.billing.as_str()) {
        ("openrouter", "personal-credits") => &READING_TASKS[..],
        ("openai", "chatgpt-plan") => &["explain"][..],
        _ => &[][..],
    };
    READING_TASKS.contains(&task)
        && o.tasks.iter().any(|t| t == task)
        && o.status == "ready"
        && o.id.starts_with("account:")
        && o.id.len() > 8
        && path.contains(&task)
}

/// `IntelligenceState`: the settings, the `models` a reader may choose, their latest requests and totals (none on a
/// paired TV), and the book's privacy when one is named.
pub fn state(
    db: &Connection,
    reader: &str,
    display: bool,
    book: Option<&str>,
    models: &[ModelOption],
    now: i64,
) -> Result<Value> {
    let stored = preferences::read(db, reader)?;
    let policy = match book {
        Some(book) => Some(usage::privacy(db, reader, book)?),
        None => None,
    };
    let recent = if display {
        Value::Array(Vec::new())
    } else {
        serde_json::to_value(usage::usage(db, reader, now)?).map_err(|_| Error::Internal("receipts"))?
    };
    let summary = if display {
        Value::Null
    } else {
        serde_json::to_value(usage::summary(db, reader, now)?).map_err(|_| Error::Internal("usage"))?
    };
    Ok(Obj::new(Mode::Full)
        .put("revision", stored.revision)
        .put("settings", settings(&stored.settings, display))
        .put("models", Value::Array(models.iter().map(option).collect()))
        .put("recent", recent)
        .put("localState", "unconfigured")
        .put("bookPrivate", policy.as_ref().is_some_and(|p| p.private))
        .put("bookRevision", policy.map_or(0, |p| p.revision))
        .opt("automaticModelId", None::<Value>)
        .put("reviews", Value::Array(Vec::new()))
        .put("usage", summary)
        .done())
}

/// `Intelligence.update`: the reader's settings for the revision they saw, with the passages, the server's choice, an
/// account of `models` for the task (never the default) or whatever a slot held before selectable, and the time they
/// accepted OpenRouter's free models' terms kept as the server first saw it.
pub fn update(db: &Connection, reader: &str, change: &Change, models: &[ModelOption], now: i64) -> Result<()> {
    let current = preferences::read(db, reader)?;
    let old = &current.settings;
    let mut settings = change.settings.clone();
    settings.open_router_free_accepted_at = settings
        .open_router_free_accepted_at
        .map(|_| old.open_router_free_accepted_at.unwrap_or(now));
    settings.chat_favorites.clone_from(&old.chat_favorites);
    if current.revision != change.revision {
        return Err(Error::Failure("intelligence_conflict"));
    }
    let selectable = |id: &str, prior: Option<&str>, task: Option<&str>| {
        id == "source"
            || id == "auto"
            || Some(id) == prior
            || task.is_some_and(|task| models.iter().any(|m| m.id == id && supports(m, task)))
    };
    let distinct = settings
        .favorites
        .iter()
        .enumerate()
        .all(|(i, f)| !settings.favorites[..i].contains(f));
    let invalid = !settings.local_only
        || settings.tasks.keys().any(|k| !READING_TASKS.contains(&k.as_str()))
        || settings.favorites.len() > 32
        || !distinct
        || settings.favorites.iter().any(|f| {
            !old.favorites.contains(f)
                && !models
                    .iter()
                    .any(|m| &m.id == f && READING_TASKS.iter().any(|t| supports(m, t)))
        })
        || !selectable(&settings.default_model, Some(&old.default_model), None)
        || settings.tasks.iter().any(|(task, id)| {
            id.as_str()
                .is_none_or(|id| !selectable(id, old.tasks.get(task).and_then(Value::as_str), Some(task)))
        });
    if invalid {
        return Err(Error::Failure("invalid_preferences"));
    }
    let changed = db.execute(
        "INSERT INTO ai_preference VALUES(?,1,?)
            ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings WHERE revision=?",
        rusqlite::params![reader, settings.encode(), change.revision],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(Error::Failure("intelligence_conflict"))
    }
}
