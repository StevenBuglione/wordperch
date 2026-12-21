use crate::reader;
use wordperch_core::db::Db;
use wordperch_crypto::tink::Aead;

#[derive(Debug, Clone)]
pub struct Account<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub created: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Admission<'a> {
    pub invitation: Option<&'a str>,
    pub owner: bool,
    pub open: bool,
}

pub struct VerifiedLink<'a> {
    pub connection: &'a str,
    pub account: Account<'a>,
    pub key: &'a str,
}

impl std::fmt::Debug for VerifiedLink<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifiedLink").finish_non_exhaustive()
    }
}

pub trait Kavita<D: Db> {
    fn attach(
        tx: &D::Tx<'_>,
        aead: &Aead,
        grant: &reader::Grant,
        link: VerifiedLink<'_>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn sign_in(
        tx: &D::Tx<'_>,
        aead: &Aead,
        key: &str,
        account: &Account<'_>,
        admission: Admission<'_>,
        now: i64,
    ) -> Result<String, D::Failure>;
    fn same_account(linked: &crate::upstream::Linked, account: &Account<'_>) -> bool;
    fn relink(
        tx: &D::Tx<'_>,
        aead: &Aead,
        grant: &reader::Grant,
        connection: &str,
        key: &str,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn unlink(tx: &D::Tx<'_>, principal: &str, handle: &str, now: i64) -> Result<(), D::Failure>;
    fn move_keys_into_vault(tx: &D::Tx<'_>, aead: &Aead, now: i64) -> Result<usize, D::Failure>;
}
