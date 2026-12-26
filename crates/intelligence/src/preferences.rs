use rusqlite::{Connection, OptionalExtension as _};
use serde_json::Value;
use wordperch_store::{Error, Result};

use wordperch_core::thrown::Start;

use crate::assistant::unreadable;
use crate::tasks::model::ModelChoice;
pub use wordperch_intelligence_api::preferences::Preferences;
pub use wordperch_intelligence_api::preferences::Stored;

pub const FREE_TERMS_SINCE: i64 = 1_797_268_027;

pub fn read(db: &Connection, reader: &str) -> Result<Stored> {
    let row: Option<(i64, String)> = db
        .query_row(
            "SELECT revision,settings FROM ai_preference WHERE principal_id=?",
            [reader],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((revision, stored)) = row else {
        return Ok(Stored {
            revision: 0,
            settings: Preferences::default(),
        });
    };
    let mut settings = serde_json::from_str::<Preferences>(&stored)
        .ok()
        .filter(|s| s.tasks.values().all(Value::is_string))
        .ok_or_else(|| unreadable(&stored, Start::Object))?;
    settings.open_router_free_accepted_at = settings
        .open_router_free_accepted_at
        .filter(|at| *at >= FREE_TERMS_SINCE);
    Ok(Stored { revision, settings })
}

pub fn favor_chat_models(db: &Connection, reader: &str, favorites: &[ModelChoice]) -> Result<()> {
    let current = read(db, reader)?;
    let settings = Preferences {
        chat_favorites: favorites.to_vec(),
        ..current.settings
    };
    put(db, reader, &settings, current.revision)
}

pub fn stop_asking_about_chapters(db: &Connection, reader: &str) -> Result<()> {
    let current = read(db, reader)?;
    let settings = Preferences {
        ask_about_chapters: Some(false),
        ..current.settings
    };
    put(db, reader, &settings, current.revision)
}

fn put(db: &Connection, reader: &str, settings: &Preferences, revision: i64) -> Result<()> {
    let changed = db.execute(
        "INSERT INTO ai_preference VALUES(?,1,?)
            ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings WHERE revision=?",
        rusqlite::params![reader, settings.encode(), revision],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(Error::Failure("intelligence_conflict"))
    }
}
