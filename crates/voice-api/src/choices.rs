use wordperch_core::db::Db;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub address: String,
    #[serde(default)]
    pub certificate: Option<String>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub voices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub service: Service,
    pub sealed_key: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyChange<'a> {
    Keep,
    Set(&'a [u8]),
    Remove,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    pub agent: String,
    pub voice: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent<'a> {
    pub principal: &'a str,
    pub agent: &'a str,
    pub destination: &'a str,
    pub saves: bool,
}

pub trait Choices<D: Db> {
    fn service(db: &D::Conn) -> Result<Option<Saved>, D::Failure>;
    fn save(db: &D::Conn, service: &Service, key: KeyChange<'_>, now: i64) -> Result<(), D::Failure>;
    fn forget(db: &D::Conn) -> Result<(), D::Failure>;
    fn allowed(db: &D::Conn, principal: &str, agent: &str, destination: &str) -> Result<bool, D::Failure>;
    fn saves(db: &D::Conn, principal: &str, agent: &str, destination: &str) -> Result<bool, D::Failure>;
    fn allow(db: &D::Conn, given: &Consent<'_>, now: i64) -> Result<(), D::Failure>;
    fn withdraw(db: &D::Conn, principal: &str, agent: &str) -> Result<(), D::Failure>;
    fn chosen(db: &D::Conn, principal: &str) -> Result<Option<Chosen>, D::Failure>;
    fn choose(db: &D::Conn, principal: &str, chosen: &Chosen, now: i64) -> Result<(), D::Failure>;
    fn first(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn set_first(db: &D::Conn, agent: Option<&str>) -> Result<(), D::Failure>;
}
