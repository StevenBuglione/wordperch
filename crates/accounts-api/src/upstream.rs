use wordperch_core::db::Db;
use wordperch_crypto::tink::Aead;
use zeroize::Zeroizing;

#[derive(Debug, Clone)]
pub struct Linked {
    pub id: String,
    pub upstream_id: String,
    pub name: String,
    pub fence: Vec<u8>,
    pub created: Option<String>,
    pub in_vault: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFailure {
    Reader(&'static str),
    Unexpected,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub state: String,
    pub account: Option<String>,
    pub linked_at: Option<i64>,
    pub credential: &'static str,
}
pub struct Binding<'a> {
    pub source: &'a str,
    pub upstream: &'a str,
    pub name: &'a str,
    pub created: &'a str,
    pub secret: &'a str,
    pub label: Option<&'a str>,
}
impl std::fmt::Debug for Binding<'_> {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("Binding").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Library<'a> {
    pub connection: &'a str,
    pub section: &'a str,
}

pub trait Upstream<D: Db> {
    fn members(db: &D::Conn, principal: &str) -> Result<Vec<Member>, D::Failure>;
    fn bind(tx: &D::Tx<'_>, aead: &Aead, principal: &str, link: Binding<'_>, now: i64) -> Result<(), D::Failure>;
    fn reject_member(tx: &D::Tx<'_>, connection: &str, linked: &Linked, now: i64) -> Result<(), D::Failure>;
    fn scoped_sections(allowed: Option<&[String]>, connection: &str, sections: &[String]) -> Vec<String>;
    fn readers_of(db: &D::Conn, library: Library<'_>, now: i64) -> Result<Vec<String>, D::Failure>;
    fn sources_of(db: &D::Conn, reader: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn first_source_of(db: &D::Conn, reader: &str, now: i64) -> Result<String, D::Failure>;
    fn refused_links(db: &D::Conn, reader: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn scheduled(db: &D::Conn, reader: &str, connection: &str) -> Result<Linked, D::Failure>;
    fn still_current(db: &D::Conn, linked: &Linked, connection: &str) -> Result<bool, D::Failure>;
    fn require_current(db: &D::Conn, linked: &Linked, connection: &str) -> Result<(), D::Failure>;
    fn key(
        store: &D::Store,
        aead: &Aead,
        linked: &Linked,
        connection: &str,
        now: i64,
    ) -> Result<Zeroizing<String>, KeyFailure>;
    fn link_for(db: &D::Conn, grant: &crate::reader::Grant, connection: &str, now: i64) -> Result<Linked, D::Failure>;
    fn keep_created(tx: &D::Tx<'_>, linked: &Linked, connection: &str, created: &str) -> Result<(), D::Failure>;
    fn keep_created_for(
        tx: &D::Tx<'_>,
        grant: &crate::reader::Grant,
        linked: &Linked,
        connection: &str,
        created: &str,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn key_rejected(tx: &D::Tx<'_>, linked: &Linked, now: i64) -> Result<(), D::Failure>;
}
