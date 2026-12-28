use crate::permissions::ReaderPermissions;
use serde::Serialize;
use wordperch_core::db::Db;

pub const COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct Grant {
    pub id: String,
    pub name: String,
    pub digest: [u8; 32],
    pub fence: Vec<u8>,
    pub renew: bool,
    pub display: bool,
    pub key: bool,
    pub key_libraries: Option<Vec<String>>,
}

impl Grant {
    pub fn session(&self) -> Result<[u8; 32], wordperch_core::db::Internal> {
        if self.key {
            Err(wordperch_core::db::Internal("Required value was null."))
        } else {
            Ok(self.digest)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    #[serde(rename = "libraryAvailable", skip_serializing_if = "Option::is_none")]
    pub library_available: Option<bool>,
    #[serde(rename = "wordPerchAccount", skip_serializing_if = "Option::is_none")]
    pub word_perch_account: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(rename = "finishAccount", skip_serializing_if = "Option::is_none")]
    pub finish_account: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helpers: Option<bool>,
    pub permissions: ReaderPermissions,
}

pub trait Reader<D: Db> {
    fn session_principal(db: &D::Conn, verifier: &[u8], now: i64) -> Result<Option<String>, D::Failure>;
    fn active_name(db: &D::Conn, reader: &str) -> Result<Option<String>, D::Failure>;
    fn still_a_reader(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn current_readers(db: &D::Conn) -> Result<Vec<String>, D::Failure>;
    fn installed(db: &D::Conn) -> Result<bool, D::Failure>;
    fn sources(db: &D::Conn, grant: &Grant, now: i64) -> Result<Vec<String>, D::Failure>;
    fn source_for(db: &D::Conn, grant: &Grant, now: i64) -> Result<Option<String>, D::Failure>;
    fn first_source(db: &D::Conn, grant: &Grant, now: i64) -> Result<String, D::Failure>;
    fn active_connection(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn grant(db: &D::Conn, token: Option<&str>, connection: &str, now: i64) -> Result<Grant, D::Failure>;
    fn for_digest(db: &D::Conn, digest: &[u8], connection: &str, now: i64) -> Result<Grant, D::Failure>;
    fn still_current(db: &D::Conn, grant: &Grant, connection: &str, now: i64) -> Result<bool, D::Failure>;
    fn require_current(db: &D::Conn, grant: &Grant, connection: &str, now: i64) -> Result<(), D::Failure>;
    fn signed_in(store: &D::Store, token: Option<&str>, display: bool, now: i64) -> Result<Grant, D::Failure>;
    fn reading<T>(
        store: &D::Store,
        token: Option<&str>,
        display: bool,
        now: i64,
        block: impl FnOnce(&D::Conn, &Grant, String) -> Result<T, D::Failure>,
    ) -> Result<(Grant, T), D::Failure>;
    fn account<T>(
        store: &D::Store,
        grant: &Grant,
        write: bool,
        now: i64,
        block: impl FnOnce(&D::Conn) -> Result<T, D::Failure>,
    ) -> Result<T, D::Failure>;
    fn renew(db: &D::Tx<'_>, digest: &[u8; 32], now: i64) -> Result<bool, D::Failure>;
    fn sign_out(db: &D::Tx<'_>, token: &str) -> Result<Option<String>, D::Failure>;
}
