use serde::Deserialize;
use serde::Serialize;
use serde_json::Map;
use serde_json::Value;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
pub struct Preferences {
    pub values: Map<String, Value>,
}

impl Preferences {
    pub fn value(&self, name: &str) -> &str {
        self.values.get(name).and_then(Value::as_str).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub values: Values,
}

#[derive(Debug, Clone)]
pub struct Values(pub Vec<(String, String)>);

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Map::<String, Value>::deserialize(deserializer)?
            .into_iter()
            .map(|(k, v)| match v {
                Value::String(v) => Ok((k, v)),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                    Err(serde::de::Error::custom("a setting's value is text"))
                }
            })
            .collect::<Result<_, _>>()
            .map(Values)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    pub books: i64,
    pub since: Option<i64>,
    pub notes: i64,
    pub highlights: i64,
    pub asks: i64,
    pub ask_keep_days: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRead {
    pub at: i64,
    pub feature: &'static str,
    pub book_id: Option<String>,
    pub title: String,
    pub read: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiLog {
    pub entries: Vec<AiRead>,
}

pub trait Account<D: Db> {
    fn preferences(db: &D::Conn, principal: &str) -> Result<Preferences, D::Error>;
    fn change(db: &D::Conn, principal: &str, values: &[(String, String)], now: i64) -> Result<Preferences, D::Failure>;
    fn prune(db: &D::Conn, principal: &str, now: i64) -> Result<(), D::Error>;
    fn data(db: &D::Conn, principal: &str) -> Result<Data, D::Error>;
    fn ai_log(db: &D::Conn, principal: &str, language: wordperch_core::language::Language) -> Result<AiLog, D::Error>;
}
