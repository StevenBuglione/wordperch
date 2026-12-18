//! A reader's model settings (`IntelligencePreferences` in `ai_preference`), read and written as Kotlin's
//! `Intelligence.preferences` and `favorChatModels` do: read strictly (`Json.decodeFromString`), an acceptance of
//! OpenRouter's free-model terms older than their wording dropped, written with defaults left out.

use rusqlite::{Connection, OptionalExtension as _};
use serde::Deserialize;
use serde_json::{Map, Value};
use wordperch_accounts::{Error, Result};

use crate::assistant::KOTLIN_ANSWERS;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::{Mode, Wire};

/// When the wording of OpenRouter's free-model disclosure last changed (`Intelligence.FREE_TERMS_SINCE`).
pub const FREE_TERMS_SINCE: i64 = 1_797_268_027;

fn auto() -> String {
    "auto".into()
}

const fn yes() -> bool {
    true
}

/// `IntelligencePreferences`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the reader's switches, as Kotlin keeps them"
)]
pub struct Preferences {
    #[serde(default = "auto")]
    pub default_model: String,
    #[serde(default)]
    pub tasks: Map<String, Value>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default = "yes")]
    pub local_only: bool,
    #[serde(default)]
    pub rank_favorites: bool,
    #[serde(default = "yes")]
    pub open_router_free_only: bool,
    #[serde(default)]
    pub open_router_free_model: Option<String>,
    #[serde(default)]
    pub open_router_free_accepted_at: Option<i64>,
    #[serde(default)]
    pub chat_favorites: Vec<ModelChoice>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            default_model: auto(),
            tasks: Map::new(),
            favorites: Vec::new(),
            local_only: true,
            rank_favorites: false,
            open_router_free_only: true,
            open_router_free_model: None,
            open_router_free_accepted_at: None,
            chat_favorites: Vec::new(),
        }
    }
}

impl Preferences {
    /// `Json.encodeToString(settings)`: defaults left out.
    pub fn encode(&self) -> String {
        let mut out = Map::new();
        if self.default_model != "auto" {
            out.insert("defaultModel".into(), Value::String(self.default_model.clone()));
        }
        if !self.tasks.is_empty() {
            out.insert("tasks".into(), Value::Object(self.tasks.clone()));
        }
        if !self.favorites.is_empty() {
            out.insert("favorites".into(), self.favorites.clone().into());
        }
        for (key, value, default) in [
            ("localOnly", self.local_only, true),
            ("rankFavorites", self.rank_favorites, false),
            ("openRouterFreeOnly", self.open_router_free_only, true),
        ] {
            if value != default {
                out.insert(key.into(), Value::Bool(value));
            }
        }
        if let Some(model) = &self.open_router_free_model {
            out.insert("openRouterFreeModel".into(), Value::String(model.clone()));
        }
        if let Some(at) = self.open_router_free_accepted_at {
            out.insert("openRouterFreeAcceptedAt".into(), at.into());
        }
        if !self.chat_favorites.is_empty() {
            out.insert("chatFavorites".into(), self.chat_favorites.wire(Mode::Lean));
        }
        Value::Object(out).to_string()
    }
}

/// `IntelligenceChange`: the settings and their revision (0 before the reader changed any).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub revision: i64,
    pub settings: Preferences,
}

/// `Intelligence.preferences`. Settings Kotlin can't read are left to Kotlin, which fails the request.
pub fn read(db: &Connection, reader: &str) -> Result<Stored> {
    let row: Option<(i64, String)> = db
        .query_row(
            "SELECT revision,settings FROM ai_preference WHERE principal_id=?",
            [reader],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((revision, settings)) = row else {
        return Ok(Stored {
            revision: 0,
            settings: Preferences::default(),
        });
    };
    let mut settings: Preferences = serde_json::from_str(&settings).map_err(|_| Error::Failure(KOTLIN_ANSWERS))?;
    if !settings.tasks.values().all(Value::is_string) {
        return Err(Error::Failure(KOTLIN_ANSWERS));
    }
    settings.open_router_free_accepted_at = settings
        .open_router_free_accepted_at
        .filter(|at| *at >= FREE_TERMS_SINCE);
    Ok(Stored { revision, settings })
}

/// `favorChatModels`: keeps the models the reader starred in the chat (#241), whatever else their settings hold.
pub fn favor_chat_models(db: &Connection, reader: &str, favorites: &[ModelChoice]) -> Result<()> {
    let current = read(db, reader)?;
    let settings = Preferences {
        chat_favorites: favorites.to_vec(),
        ..current.settings
    };
    let changed = db.execute(
        "INSERT INTO ai_preference VALUES(?,1,?)
            ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings WHERE revision=?",
        rusqlite::params![reader, settings.encode(), current.revision],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(Error::Failure("intelligence_conflict"))
    }
}
