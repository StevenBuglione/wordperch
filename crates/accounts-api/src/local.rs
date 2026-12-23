use serde::Serialize;
use wordperch_core::db::Db;

use crate::reader::Grant;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub code: String,
    pub username: String,
    pub expires_at: i64,
}

#[derive(Clone, Copy)]
pub struct Enrollment<'a> {
    pub username: &'a str,
    pub password: &'a str,
    pub invitation: &'a str,
    pub reader_session: Option<&'a str>,
}

pub struct Enrolled {
    pub token: String,
    pub recovery_code: String,
}

#[derive(Clone, Copy)]
pub struct NewAccount<'a> {
    pub token: &'a str,
    pub username: &'a str,
    pub password: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Passkey,
    Outside,
}

pub trait Local<D: Db> {
    fn invite(
        tx: &D::Tx<'_>,
        owner: Option<&str>,
        username: Option<&str>,
        reader: Option<&str>,
        now: i64,
    ) -> Result<Invitation, D::Failure>;
    fn enroll(store: &D::Store, request: Enrollment<'_>, now: i64) -> Result<Enrolled, D::Failure>;
    fn finish(store: &D::Store, request: NewAccount<'_>, now: i64) -> Result<String, D::Failure>;
    fn end_replaced_sessions(tx: &D::Tx<'_>) -> Result<usize, D::Failure>;
    fn login(store: &D::Store, username: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn recover(store: &D::Store, username: &str, code: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn revoke(tx: &D::Tx<'_>, token: &str, now: i64) -> Result<String, D::Failure>;
    fn enrolled(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn username(db: &D::Conn, reader: &str) -> Result<Option<String>, D::Failure>;
    fn profile(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Grant, D::Failure>;
}

impl std::fmt::Debug for Enrolled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrolled").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for NewAccount<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewAccount").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Enrollment<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrollment").finish_non_exhaustive()
    }
}
