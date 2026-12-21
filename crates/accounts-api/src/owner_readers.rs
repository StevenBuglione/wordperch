use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub origin: Option<String>,
    pub books: Option<i32>,
    pub readers: i64,
    pub devices: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credential {
    pub kind: String,
    pub provider: String,
    pub state: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the admin wire format reports independent account, session, source and OIDC states"
)]
pub struct Reader {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub signed_in: bool,
    pub devices: Vec<Device>,
    pub oidc_linked: bool,
    pub word_perch_account: bool,
    pub credentials: Vec<Credential>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Readers {
    pub readers: Vec<Reader>,
}

pub trait OwnerReaders<D: Db> {
    fn active_source(db: &D::Conn) -> Result<Option<(String, String)>, D::Failure>;
    fn counts(db: &D::Conn, now: i64) -> Result<Counts, D::Failure>;
    fn list(db: &D::Conn, now: i64) -> Result<Readers, D::Failure>;
    fn name(db: &D::Conn, id: &str) -> Result<Option<String>, D::Failure>;
    fn oidc_linked(db: &D::Conn, id: &str) -> Result<bool, D::Failure>;
    fn last_groups(db: &D::Conn, id: &str) -> Result<Vec<String>, D::Failure>;
    fn sign_in_email(db: &D::Conn, id: &str) -> Result<Option<String>, D::Failure>;
    fn set_sign_in_email(tx: &D::Tx<'_>, id: &str, email: Option<&str>, now: i64) -> Result<bool, D::Failure>;
}
