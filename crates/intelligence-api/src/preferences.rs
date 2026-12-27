use crate::Hosts;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Wire;
use serde::Deserialize;
use serde_json::{Map, Value};
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
    #[serde(default)]
    pub keep_notes: Option<bool>,
    #[serde(default)]
    pub ask_about_chapters: Option<bool>,
    #[serde(default)]
    pub look_for_books: Option<bool>,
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
            keep_notes: None,
            ask_about_chapters: None,
            look_for_books: None,
        }
    }
}

impl Preferences {
    pub fn keeps_notes(&self) -> bool {
        self.keep_notes != Some(false)
    }

    pub fn asks_about_chapters(&self) -> bool {
        self.ask_about_chapters != Some(false)
    }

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
        if !self.keeps_notes() {
            out.insert("keepNotes".into(), Value::Bool(false));
        }
        if let Some(chosen) = self.ask_about_chapters {
            out.insert("askAboutChapters".into(), Value::Bool(chosen));
        }
        if let Some(agreed) = self.look_for_books {
            out.insert("lookForBooks".into(), Value::Bool(agreed));
        }
        Value::Object(out).to_string()
    }
}

pub const fn yes() -> bool {
    true
}

pub fn auto() -> String {
    "auto".into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub revision: i64,
    pub settings: Preferences,
}

pub trait PreferencesCalls<D: Db, I: Hosts<D>> {
    fn read(db: &D::Conn, reader: &str) -> Result<Stored, D::Failure>;
    fn stop_asking_about_chapters(db: &D::Conn, reader: &str) -> Result<(), D::Failure>;
}
