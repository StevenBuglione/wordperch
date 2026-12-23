use std::fmt::Debug;

use serde_json::Value;
use wordperch_core::db::Db;

pub struct Ceremony {
    pub ticket: String,
    pub options: Value,
}

impl Debug for Ceremony {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ceremony").finish_non_exhaustive()
    }
}

pub struct Proof<'a> {
    pub ticket: &'a str,
    pub credential: Value,
}

impl Debug for Proof<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proof").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub principal: String,
    pub session: [u8; 32],
}

pub trait Passkeys<D: Db>: Debug + Send + Sync + Default + 'static {
    fn register(
        &self,
        store: &D::Store,
        origin: &str,
        token: &str,
        password: &str,
        now: i64,
    ) -> Result<Ceremony, D::Failure>;
    fn save(&self, store: &D::Store, origin: &str, token: &str, proof: Proof<'_>, now: i64) -> Result<(), D::Failure>;
    fn challenge(&self, origin: &str, now: i64) -> Result<Ceremony, D::Failure>;
    fn authenticate(&self, store: &D::Store, origin: &str, proof: Proof<'_>, now: i64) -> Result<String, D::Failure>;
    fn confirm_challenge(&self, store: &D::Store, origin: &str, token: &str, now: i64) -> Result<Ceremony, D::Failure>;
    fn confirm(
        &self,
        store: &D::Store,
        origin: &str,
        token: &str,
        proof: Proof<'_>,
        now: i64,
    ) -> Result<Confirmed, D::Failure>;
    fn clear(&self, store: &D::Store, token: &str, password: &str, now: i64) -> Result<(), D::Failure>;
}
