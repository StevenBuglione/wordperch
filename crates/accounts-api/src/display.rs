use crate::permissions::ReaderPermissions;
use serde::Serialize;
use wordperch_core::db::Db;

pub const SESSION_SECONDS: i64 = 30 * 24 * 3600;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Code").finish_non_exhaustive()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_by_use: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wishes {
    pub ask_first: bool,
    pub ai: Lending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lending {
    pub on: bool,
    pub by_use: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lent {
    Nothing,
    Everything,
    Plans,
}

impl Lent {
    pub const fn any(self) -> bool {
        !matches!(self, Self::Nothing)
    }

    pub const fn by_use(self) -> bool {
        matches!(self, Self::Everything)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    pub permissions: Option<ReaderPermissions>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: String,
    pub principal: String,
    pub name: String,
    pub reader: String,
    pub open: bool,
    pub ask_first: bool,
}

pub trait Display<D: Db> {
    fn device_principal(db: &D::Conn, verifier: &[u8], now: i64) -> Result<Option<String>, D::Failure>;
    fn device_for(db: &D::Conn, verifier: &[u8]) -> Result<Option<String>, D::Failure>;
    fn device_name(db: &D::Conn, id: &str) -> Result<Option<String>, D::Failure>;
    fn create(db: &D::Tx<'_>, name: &str, now: i64) -> Result<Code, D::Failure>;
    fn inspect(db: &D::Conn, code: &str, now: i64) -> Result<Candidate, D::Failure>;
    fn approve(db: &D::Tx<'_>, user: &str, id: &str, code: &str, wishes: Wishes, now: i64) -> Result<(), D::Failure>;
    fn record_provider_sign_in(db: &D::Tx<'_>, reader_token: &str, pairing: &str) -> Result<(), D::Failure>;
    fn redeem(db: &D::Tx<'_>, id: &str, proof: &str, now: i64) -> Result<(Device, String), D::Failure>;
    fn cancel(db: &D::Tx<'_>, id: &str, proof: &str) -> Result<(), D::Failure>;
    fn list(db: &D::Conn, user: &str, now: i64) -> Result<Vec<Device>, D::Failure>;
    fn revoke(db: &D::Tx<'_>, user: &str, id: &str) -> Result<(), D::Failure>;
    fn current(db: &D::Conn, token: &str, now: i64) -> Result<Device, D::Failure>;
    fn take(db: &D::Tx<'_>, token: &str, now: i64) -> Result<Turn, D::Failure>;
    fn leave(db: &D::Tx<'_>, token: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn answer(db: &D::Tx<'_>, user: &str, id: &str, now: i64) -> Result<(), D::Failure>;
    fn ask_first(db: &D::Tx<'_>, user: &str, id: &str, first: bool, showing: bool, now: i64) -> Result<(), D::Failure>;
    fn asking_first(db: &D::Conn, user: &str) -> Result<Vec<String>, D::Failure>;
    fn lend_ai(db: &D::Tx<'_>, user: &str, id: &str, wish: Lending, now: i64) -> Result<Lent, D::Failure>;
    fn lends_ai(db: &D::Conn, id: &str) -> Result<Option<Lent>, D::Failure>;
    fn lending_ai(db: &D::Conn, user: &str) -> Result<Vec<(String, Lent)>, D::Failure>;
    fn pays_by_use(db: &D::Conn, user: &str) -> Result<bool, D::Failure>;
    fn sign_out(db: &D::Tx<'_>, token: &str) -> Result<(), D::Failure>;
}
