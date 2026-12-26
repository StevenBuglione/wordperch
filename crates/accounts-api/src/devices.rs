use wordperch_core::db::Db;

pub const ACTIVE_SECONDS: i64 = 300;
pub const NAME_UNITS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Unknown,
    Phone,
    Tablet,
    Browser,
    Tv,
}

impl Kind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Phone => "phone",
            Self::Tablet => "tablet",
            Self::Browser => "browser",
            Self::Tv => "tv",
        }
    }

    #[must_use]
    pub fn of(text: &str) -> Self {
        match text {
            "phone" => Self::Phone,
            "tablet" => Self::Tablet,
            "browser" => Self::Browser,
            "tv" => Self::Tv,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Described {
    pub kind: Kind,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Agent<'a> {
    pub kind: Option<&'a str>,
    pub name: Option<&'a str>,
    pub user_agent: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub id: String,
    pub name: Option<String>,
    pub kind: Kind,
    pub signed_in_at: Option<i64>,
    pub last_active_at: Option<i64>,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub principal: String,
    pub device: String,
    pub described: Described,
    pub others: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    SignedIn,
    SignedOut,
    SignedOutRemotely,
}

pub trait Devices<D: Db> {
    fn describe(agent: Agent<'_>) -> Described;
    fn arrived(
        tx: &D::Tx<'_>,
        token: &str,
        replaced: Option<&str>,
        described: &Described,
        now: i64,
    ) -> Result<Option<Arrival>, D::Failure>;
    fn due(db: &D::Conn, token: &str, television: bool, now: i64) -> Result<bool, D::Failure>;
    fn active(tx: &D::Tx<'_>, token: &str, television: bool, described: &Described, now: i64)
    -> Result<(), D::Failure>;
    fn list(db: &D::Conn, principal: &str, current: Option<&[u8; 32]>, now: i64) -> Result<Vec<SignedIn>, D::Failure>;
    fn id_of(db: &D::Conn, session: &[u8; 32]) -> Result<Option<String>, D::Failure>;
    fn name_of(db: &D::Conn, session: &[u8; 32]) -> Result<Option<String>, D::Failure>;
    fn session_of(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>, D::Failure>;
    fn rename(tx: &D::Tx<'_>, principal: &str, id: &str, name: &str, now: i64) -> Result<(), D::Failure>;
    fn end(tx: &D::Tx<'_>, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>, D::Failure>;
    fn end_others(tx: &D::Tx<'_>, principal: &str, keep: &[u8; 32], now: i64) -> Result<Vec<[u8; 32]>, D::Failure>;
    fn session(db: &D::Conn, token: &str, now: i64) -> Result<Session, D::Failure>;
}
