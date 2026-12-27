use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;
use wordperch_library_api::inbox::told::Told;
use wordperch_reading_api::inbox::Item;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DeviceInput {
    pub name: String,
    pub transport: String,
    pub endpoint: String,
    #[serde(default)]
    pub p256dh: Option<String>,
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(default = "phone")]
    pub form: String,
    #[serde(default)]
    pub utc_offset_minutes: i32,
    #[serde(skip)]
    pub language: Option<Language>,
}

pub fn phone() -> String {
    "phone".into()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub web_push_key: String,
    pub relay: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub sent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub kind: String,
    pub told: Told,
    pub at: i64,
}

impl Notice {
    #[must_use]
    pub fn message(&self, language: Language) -> Message {
        let words = self.told.words(language);
        Message {
            id: self.id.clone(),
            kind: self.kind.clone(),
            title: words.title,
            body: words.body,
            book: None,
            at: self.at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Device {
    pub principal: String,
    pub id: String,
    pub name: String,
    pub transport: String,
    pub endpoint: String,
    pub p256dh: Option<String>,
    pub auth: Option<String>,
    pub form: String,
    pub utc_offset_minutes: i64,
    pub pushed_through: i64,
    pub failures: i64,
    pub language: Language,
}

#[derive(Debug, Clone)]
pub struct Endpoint {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

impl Endpoint {
    pub fn audience(&self) -> String {
        match self.port {
            Some(port) => format!("{}://{}:{port}", self.scheme, self.host),
            None => format!("{}://{}", self.scheme, self.host),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rules {
    pub relay_on: bool,
    pub allow_private: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Owner<'a> {
    pub principal: &'a str,
    pub session: &'a [u8],
}

pub trait Push<D: Db> {
    fn valid_device(id: &str) -> bool;
    fn endpoint_form(endpoint: &str, allow_private: bool) -> Result<Endpoint, D::Failure>;
    fn save(
        db: &D::Conn,
        owner: Owner<'_>,
        id: &str,
        input: &DeviceInput,
        rules: Rules,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn remove(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Error>;
    fn remove_all(db: &D::Conn, principal: &str) -> Result<(), D::Error>;
    fn principals(db: &D::Conn, now: i64) -> Result<Vec<String>, D::Error>;
    fn for_principal(db: &D::Conn, principal: &str) -> Result<Vec<Device>, D::Error>;
    fn elsewhere(db: &D::Conn, principal: &str, session: &[u8; 32]) -> Result<Vec<Device>, D::Error>;
    fn on_session(db: &D::Conn, session: &[u8; 32]) -> Result<Vec<Device>, D::Error>;
    fn device(db: &D::Conn, principal: &str, id: &str) -> Result<Option<Device>, D::Error>;
    fn delivered(db: &D::Conn, device: &Device, through: i64, now: i64) -> Result<(), D::Error>;
    fn failed(db: &D::Conn, device: &Device, error: &str) -> Result<(), D::Error>;
    fn last_read_at(db: &D::Conn, principal: &str) -> Result<i64, D::Error>;
    fn due(
        device: &Device,
        items: &[Item],
        prefs: &dyn Fn(&str) -> Option<String>,
        last_read_at: i64,
        now: i64,
    ) -> Option<(Vec<Message>, i64)>;
    fn test_message(device: &Device, now: i64) -> Message;
}
