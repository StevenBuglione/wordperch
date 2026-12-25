use wordperch_core::db::Db;

#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    pub principal: &'a str,
    pub book: &'a str,
    pub copy: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnCover {
    pub copy: String,
    pub version: Option<String>,
    pub private: bool,
    pub by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beneath {
    pub added: bool,
    pub bare: bool,
    pub library: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub copy: String,
    pub private: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Picture<'a> {
    pub version: &'a str,
    pub bytes: &'a [u8],
}

pub trait OwnCovers<D: Db> {
    fn shown(db: &D::Conn, seen: Seen<'_>) -> Result<Option<OwnCover>, D::Error>;
    fn picture(db: &D::Conn, copy: &str) -> Result<Option<Vec<u8>>, D::Error>;
    fn beneath(db: &D::Conn, copy: &str) -> Result<Option<Beneath>, D::Error>;
    fn target(db: &D::Conn, seen: Seen<'_>) -> Result<Target, D::Error>;
    fn choose(db: &D::Conn, target: &Target, picture: Option<Picture<'_>>, by: &str, now: i64) -> Result<(), D::Error>;
    fn take_back(db: &D::Conn, target: &Target) -> Result<(), D::Error>;
    fn removed(db: &D::Conn, entry: &str) -> Result<(), D::Error>;
    fn forget(db: &D::Conn, principal: &str) -> Result<(), D::Error>;
}
