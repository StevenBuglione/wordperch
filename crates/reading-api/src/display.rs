use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Serialize)]
pub struct Revision {
    pub epoch: String,
    pub revision: i32,
}

#[derive(Debug, Serialize)]
pub struct Reading {
    pub title: String,
    pub word: String,
    pub revision: i32,
}

#[derive(Debug)]
pub struct Share<'a> {
    pub device: &'a str,
    pub href: &'a str,
    pub offset: i32,
}

#[derive(Debug)]
pub struct Command<'a> {
    pub device: &'a str,
    pub epoch: &'a str,
    pub revision: i32,
    pub operation: &'a str,
    pub href: &'a str,
    pub offset: i32,
}

#[derive(Debug, Clone)]
pub struct Attachment {
    pub edition: String,
    pub href: String,
    pub offset: i32,
    pub title: String,
    pub reader_session: Vec<u8>,
    pub revision: i32,
}

pub trait Display<D: Db> {
    #[expect(clippy::too_many_arguments, reason = "the share's own arguments, with the new epoch")]
    fn share(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        title: &str,
        session: &[u8],
        place: &Share<'_>,
        epoch: &str,
        now: i64,
    ) -> Result<Revision, D::Failure>;
    fn command(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        session: &[u8],
        command: &Command<'_>,
        now: i64,
    ) -> Result<Revision, D::Failure>;
    fn display_self(db: &D::Conn, verifier: &[u8], now: i64) -> Result<String, D::Failure>;
    fn attachment(db: &D::Conn, device: &str, now: i64) -> Result<Option<Attachment>, D::Failure>;
    fn word(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<String, D::Failure>;
}
