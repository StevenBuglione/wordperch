use rusqlite::Connection;
use serde_json::Value;
use wordperch_store::{Error, Result};

use crate::catalog::ModelOption;
use crate::preferences::{self, Preferences};
use crate::tasks::wire::{Mode, Obj, Wire, strings};
use crate::usage;
pub use wordperch_intelligence_api::study::settings::Change;
use wordperch_providers_api::{OWNER_PAYS, READER_PAYS};

const READING_TASKS: [&str; 6] = ["explain", "ask", "recap", "quiz", "xray", "word"];

fn settings(p: &Preferences, display: bool) -> Value {
    let favorites: &[String] = if display { &[] } else { &p.favorites };
    let settings = Obj::new(Mode::Full)
        .put("defaultModel", p.default_model.as_str())
        .put("tasks", Value::Object(p.tasks.clone()))
        .put("favorites", strings(favorites))
        .put("localOnly", p.local_only)
        .put("rankFavorites", p.rank_favorites)
        .put("openRouterFreeOnly", p.open_router_free_only)
        .opt("openRouterFreeModel", p.open_router_free_model.as_deref())
        .opt("openRouterFreeAcceptedAt", p.open_router_free_accepted_at)
        .put("chatFavorites", p.chat_favorites.wire(Mode::Full))
        .put("keepNotes", p.keeps_notes());
    let settings = match p.ask_about_chapters {
        Some(chosen) => settings.put("askAboutChapters", chosen),
        None => settings,
    };
    match p.look_for_books {
        Some(agreed) => settings.put("lookForBooks", agreed),
        None => settings,
    }
    .done()
}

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

fn supports(o: &ModelOption, task: &str) -> bool {
    let reachable = matches!(
        (o.destination.as_str(), o.billing.as_str()),
        ("openrouter", "personal-credits")
            | ("openai", "chatgpt-plan")
            | ("anthropic", "claude-plan")
            | (_, READER_PAYS | OWNER_PAYS)
    );
    READING_TASKS.contains(&task)
        && o.tasks.iter().any(|t| t == task)
        && o.status == "ready"
        && o.id.starts_with("account:")
        && o.id.len() > 8
        && reachable
}

pub fn state<C: crate::Config>(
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
        serde_json::to_value(usage::summary::<C>(db, reader, now)?).map_err(|_| Error::Internal("usage"))?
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

pub fn update(db: &Connection, reader: &str, change: &Change, models: &[ModelOption], now: i64) -> Result<()> {
    let current = preferences::read(db, reader)?;
    let old = &current.settings;
    let mut settings = change.settings.clone();
    settings.open_router_free_accepted_at = settings
        .open_router_free_accepted_at
        .map(|_| old.open_router_free_accepted_at.unwrap_or(now));
    settings.chat_favorites.clone_from(&old.chat_favorites);
    settings.keep_notes = settings.keep_notes.or(old.keep_notes);
    settings.ask_about_chapters = settings.ask_about_chapters.or(old.ask_about_chapters);
    settings.look_for_books = settings.look_for_books.or(old.look_for_books);
    if current.revision != change.revision {
        return Err(Error::Failure("intelligence_conflict"));
    }
    let selectable = |id: &str, prior: Option<&str>, task: Option<&str>| {
        id == "source"
            || id == "auto"
            || Some(id) == prior
            || models.iter().any(|m| {
                m.id == id
                    && task.map_or_else(
                        || READING_TASKS.iter().all(|every| supports(m, every)),
                        |task| supports(m, task),
                    )
            })
    };
    let distinct = settings
        .favorites
        .iter()
        .enumerate()
        .all(|(i, f)| !settings.favorites.iter().take(i).any(|g| g == f));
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
