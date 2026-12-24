use serde::Serialize;
use wordperch_core::db::Db;

use crate::reader::Grant;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub code: String,
    pub username: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for Invitation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Invitation").finish_non_exhaustive()
    }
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

#[derive(Clone, Copy)]
pub enum OwnProof<'a> {
    Password(&'a str),
    TrustedDevice(&'a str),
}

#[derive(Clone, Copy)]
pub struct NewPassword<'a> {
    pub token: &'a str,
    pub proof: OwnProof<'a>,
    pub password: &'a str,
}

pub struct Renewed {
    pub principal: String,
    pub recovery_code: String,
    pub ended: Vec<[u8; 32]>,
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
    fn keep_earlier_sessions(tx: &D::Tx<'_>) -> Result<usize, D::Failure>;
    fn login(store: &D::Store, username: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn recover(store: &D::Store, username: &str, code: &str, password: &str, now: i64) -> Result<String, D::Failure>;
    fn choose_password(store: &D::Store, request: NewPassword<'_>, now: i64) -> Result<Renewed, D::Failure>;
    fn revoke(tx: &D::Tx<'_>, token: &str, now: i64) -> Result<String, D::Failure>;
    fn enrolled(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn unnamed(db: &D::Conn) -> Result<bool, D::Failure>;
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

impl std::fmt::Debug for OwnProof<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Password",
            Self::TrustedDevice(_) => "TrustedDevice",
        })
    }
}

impl std::fmt::Debug for NewPassword<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewPassword").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Renewed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renewed").finish_non_exhaustive()
    }
}
