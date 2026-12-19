use crate::Hosts;
use crate::catalog::ModelOption;
use crate::config::Config;
use crate::preferences::Preferences;
use serde::Deserialize;
use serde_json::Value;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub revision: i64,
    pub settings: Preferences,
}

pub trait SettingsCalls<D: Db, I: Hosts<D>> {
    fn state<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        display: bool,
        book: Option<&str>,
        models: &[ModelOption],
        now: i64,
    ) -> Result<Value, D::Failure>;
    fn update(db: &D::Conn, reader: &str, change: &Change, models: &[ModelOption], now: i64) -> Result<(), D::Failure>;
}
