use wordperch_core::db::Db;

use crate::devices::Kind;
use crate::passkeys::Confirmed;
use wordperch_permissions_api::Role;

pub const OPEN_SECONDS: i64 = 60 * 60;
pub const APPOINTMENT_SECONDS: i64 = 60 * 60;
pub const APPROVAL_SECONDS: i64 = 5 * 60;
pub const REFUSED_SECONDS: i64 = 15 * 60;
pub const LOCKED_SECONDS: i64 = 15 * 60;
pub const MAX_FAILURES: i64 = 5;

#[derive(Clone, Copy)]
pub enum Proof<'a> {
    Password(&'a str),
    DeviceSecret(&'a str),
    Passkey(&'a Confirmed),
}

impl std::fmt::Debug for Proof<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Password",
            Self::DeviceSecret(_) => "DeviceSecret",
            Self::Passkey(_) => "Passkey",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalState {
    Waiting,
    Approved,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub id: String,
    pub state: ApprovalState,
    pub requested_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is an independent fact the app shows")]
pub struct Access {
    pub linked: bool,
    pub trusted: bool,
    pub password: bool,
    pub passkey: bool,
    pub device_secret: bool,
    pub can_ask: bool,
    pub approval: Option<Approval>,
    pub appointed_until: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: String,
    pub device: Option<String>,
    pub kind: Kind,
    pub account: String,
    pub requested_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trusted {
    pub id: String,
    pub name: Option<String>,
    pub kind: Kind,
    pub trusted_at: i64,
    pub last_active_at: Option<i64>,
    pub current: bool,
}

#[derive(Clone, Copy)]
pub enum NewAdminGrounds<'a> {
    Appointed,
    Code {
        owner: Option<&'a str>,
        confirmed: &'a Confirmed,
    },
}

#[derive(Clone, Copy)]
pub struct NewAdminRequest<'a> {
    pub token: &'a str,
    pub grounds: NewAdminGrounds<'a>,
    pub username: &'a str,
    pub password: &'a str,
    pub with_secret: bool,
}

impl std::fmt::Debug for NewAdminRequest<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewAdminRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for NewAdminGrounds<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Appointed => "Appointed",
            Self::Code { .. } => "Code",
        })
    }
}

pub struct NewAdmin {
    pub recovery_code: String,
    pub device_secret: Option<String>,
}

impl std::fmt::Debug for NewAdmin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewAdmin").finish_non_exhaustive()
    }
}

pub struct Opened {
    pub session: String,
    pub device_secret: Option<String>,
}

impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opened").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Decision<'a> {
    Approve(Proof<'a>),
    Refuse,
    SignOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub principal: String,
    pub session: [u8; 32],
}

pub trait AdminTrust<D: Db> {
    fn access(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Access, D::Failure>;
    fn account(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn linked_accounts(db: &D::Conn) -> Result<Vec<String>, D::Failure>;
    fn link(
        tx: &D::Tx<'_>,
        owner: Option<&str>,
        token: Option<&str>,
        confirmed: &Confirmed,
        with_secret: bool,
        now: i64,
    ) -> Result<Option<String>, D::Failure>;
    fn confirm_password(
        store: &D::Store,
        token: Option<&str>,
        password: &str,
        now: i64,
    ) -> Result<Confirmed, D::Failure>;
    fn redeemer(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Option<Confirmed>, D::Failure>;
    fn begin(store: &D::Store, request: NewAdminRequest<'_>, now: i64) -> Result<NewAdmin, D::Failure>;
    fn change_role(tx: &D::Tx<'_>, principal: &str, role: Role, now: i64) -> Result<(), D::Failure>;
    fn may_leave(db: &D::Conn, principal: &str) -> Result<(), D::Failure>;
    fn step_down(tx: &D::Tx<'_>, token: Option<&str>, by_code: bool, now: i64) -> Result<(), D::Failure>;
    fn open(
        store: &D::Store,
        token: Option<&str>,
        proof: Proof<'_>,
        new_secret: bool,
        now: i64,
    ) -> Result<Opened, D::Failure>;
    fn ask(tx: &D::Tx<'_>, token: Option<&str>, now: i64) -> Result<Approval, D::Failure>;
    fn waiting(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Vec<Waiting>, D::Failure>;
    fn approvers(db: &D::Conn, now: i64) -> Result<Vec<(String, [u8; 32])>, D::Failure>;
    fn decide(
        store: &D::Store,
        token: Option<&str>,
        id: &str,
        decision: Decision<'_>,
        now: i64,
    ) -> Result<Option<Ended>, D::Failure>;
    fn finish(
        tx: &D::Tx<'_>,
        token: Option<&str>,
        id: &str,
        with_secret: bool,
        now: i64,
    ) -> Result<Option<String>, D::Failure>;
    fn trusted(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Vec<Trusted>, D::Failure>;
    fn distrust(tx: &D::Tx<'_>, token: Option<&str>, id: &str, now: i64) -> Result<(), D::Failure>;
}
