use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_permissions_api::Role;

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes the field by reference")]
fn named<S: serde::Serializer>(role: &Role, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(match role {
        Role::Admin => "admin",
        Role::Reader => "reader",
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub origin: Option<String>,
    pub readers: i64,
    pub devices: i64,
    pub invited: i64,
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
    #[serde(serialize_with = "named")]
    pub role: Role,
}

#[derive(Debug, Clone, Serialize)]
pub struct Readers {
    pub readers: Vec<Reader>,
    pub invited: Vec<String>,
}

pub trait OwnerReaders<D: Db> {
    fn active_source(db: &D::Conn) -> Result<Option<(String, String)>, D::Failure>;
    fn counts(db: &D::Conn, now: i64) -> Result<Counts, D::Failure>;
    fn list(db: &D::Conn, now: i64) -> Result<Readers, D::Failure>;
    fn name(db: &D::Conn, id: &str) -> Result<Option<String>, D::Failure>;
    fn oidc_linked(db: &D::Conn, id: &str) -> Result<bool, D::Failure>;
    fn last_groups(db: &D::Conn, id: &str) -> Result<Vec<String>, D::Failure>;
}
