use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    pub label: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub libraries: Option<Vec<String>>,
    #[serde(default)]
    pub expires_in_days: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct Use {
    pub method: String,
    pub path: String,
    pub status: i64,
    pub at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub scopes: Vec<String>,
    pub libraries: Option<Vec<String>>,
    pub created_at: i64,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub expired: bool,
    pub uses: i64,
    pub recent: Vec<Use>,
}

#[derive(Debug, Serialize)]
pub struct Library {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct List {
    pub keys: Vec<Key>,
    pub libraries: Vec<Library>,
}

#[derive(Debug, Serialize)]
pub struct Created {
    pub key: Key,
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub id: String,
    pub principal: Option<String>,
    pub scopes: Vec<String>,
    pub libraries: Option<Vec<String>>,
}

impl Access {
    pub fn may(&self, scope: Option<&str>) -> bool {
        scope.is_some_and(|scope| self.scopes.iter().any(|s| s == scope))
    }

    pub fn owner(&self) -> bool {
        self.principal.is_none() && self.scopes.iter().any(|s| s == "admin")
    }
}

pub trait Keys<D: Db> {
    fn create(db: &D::Tx<'_>, principal: Option<&str>, input: &Input, now: i64) -> Result<Created, D::Failure>;
    fn list(db: &D::Conn, principal: Option<&str>, now: i64) -> Result<List, D::Failure>;
    fn revoke(db: &D::Tx<'_>, principal: Option<&str>, id: &str, now: i64) -> Result<(), D::Failure>;
    fn token_shaped(token: &str) -> bool;
    fn bearer(header: &str) -> Option<&str>;
    fn scope_for(method: &str, path: &str) -> Option<&'static str>;
    fn authenticate(
        db: &D::Conn,
        token: &str,
        connection: Option<&str>,
        now: i64,
        touch: bool,
    ) -> Result<Option<Access>, D::Failure>;
    fn log_use(
        db: &D::Conn,
        access: &Access,
        method: &str,
        path: &str,
        status: u16,
        now: i64,
    ) -> Result<(), D::Failure>;
}
