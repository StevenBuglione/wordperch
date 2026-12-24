use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_crypto::copies::{RecoveryKey, SetKey};
use wordperch_crypto::tink::Aead;

use crate::{Place, Problem, Sent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Last {
    pub number: i64,
    pub copy: String,
    pub name: String,
    pub made_at: i64,
    pub sent_at: i64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trouble {
    pub problem: Problem,
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub address: String,
    pub bucket: String,
    pub region: String,
    pub key_id: String,
    pub on: bool,
    pub unconfirmed: bool,
    pub last: Option<Last>,
    pub gone_at: Option<i64>,
    pub trouble: Option<Trouble>,
    pub tried_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Set {
    pub id: String,
    pub key: SetKey,
}

#[derive(Debug, Clone)]
pub struct Opened {
    pub place: Place,
    pub set: Set,
    pub former: Vec<Set>,
}

#[derive(Debug, Clone)]
pub enum Ready {
    Off,
    Locked,
    On(Box<Opened>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmed {
    Done,
    Mistyped,
    NothingToConfirm,
}

pub struct Shown(pub RecoveryKey);

impl Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shown(redacted)")
    }
}

pub trait Choices<D: Db> {
    fn status(db: &D::Conn) -> Result<Option<Status>, D::Failure>;
    fn place(db: &D::Conn, keys: &Aead) -> Result<Option<Place>, D::Failure>;
    fn open(db: &D::Conn, keys: &Aead) -> Result<Ready, D::Failure>;
    fn enter(db: &D::Conn, keys: &Aead, place: &Place) -> Result<Option<Shown>, D::Failure>;
    fn renew(db: &D::Conn, keys: &Aead) -> Result<Option<Shown>, D::Failure>;
    fn confirm(db: &D::Conn, keys: &Aead, end: &str, now: i64) -> Result<Confirmed, D::Failure>;
    fn forget(db: &D::Conn) -> Result<(), D::Failure>;
    fn begin(db: &D::Conn, set: &str, now: i64) -> Result<Option<i64>, D::Failure>;
    fn sent(db: &D::Conn, set: &str, copy: &Sent) -> Result<bool, D::Failure>;
    fn failed(db: &D::Conn, problem: Problem, now: i64) -> Result<(), D::Failure>;
    fn emptied(db: &D::Conn, former: &str) -> Result<(), D::Failure>;
    fn restored(db: &D::Conn) -> Result<bool, D::Failure>;
    fn lost(db: &D::Conn) -> Result<bool, D::Failure>;
}
