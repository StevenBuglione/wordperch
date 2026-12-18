//! A reader's model settings as Settings shows and changes them (Kotlin `Library.intelligence` and
//! `Intelligence.update`), where no model can answer: this server runs none and no reader can have an AI account, so
//! there is nothing to choose but the passages (`source`) or the server's choice (`auto`).

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;
use wordperch_accounts::{Error, Result};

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

/// `IntelligenceState` with no model to offer: the settings, the reader's latest requests and totals (none on a
/// paired TV), and the book's privacy when one is named.
pub fn state(db: &Connection, reader: &str, display: bool, book: Option<&str>, now: i64) -> Result<Value> {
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
        .put("models", Value::Array(Vec::new()))
        .put("recent", recent)
        .put("localState", "unconfigured")
        .put("bookPrivate", policy.as_ref().is_some_and(|p| p.private))
        .put("bookRevision", policy.map_or(0, |p| p.revision))
        .opt("automaticModelId", None::<Value>)
        .put("reviews", Value::Array(Vec::new()))
        .put("usage", summary)
        .done())
}

/// `Intelligence.update` with no model to choose: the reader's settings for the revision they saw, with only the
/// passages or the server's choice selectable (and whatever a slot held before), and the time they accepted
/// OpenRouter's free models' terms kept as the server first saw it.
pub fn update(db: &Connection, reader: &str, change: &Change, now: i64) -> Result<()> {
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
    let selectable = |id: &str, prior: Option<&str>| id == "source" || id == "auto" || Some(id) == prior;
    let distinct = settings
        .favorites
        .iter()
        .enumerate()
        .all(|(i, f)| !settings.favorites[..i].contains(f));
    let invalid = !settings.local_only
        || settings.tasks.keys().any(|k| !READING_TASKS.contains(&k.as_str()))
        || settings.favorites.len() > 32
        || !distinct
        || settings.favorites.iter().any(|f| !old.favorites.contains(f))
        || !selectable(&settings.default_model, Some(&old.default_model))
        || settings.tasks.iter().any(|(task, id)| {
            id.as_str()
                .is_none_or(|id| !selectable(id, old.tasks.get(task).and_then(Value::as_str)))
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
