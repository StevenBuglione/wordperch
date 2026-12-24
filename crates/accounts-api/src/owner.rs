use wordperch_core::db::Db;

pub const SESSION_SECONDS: i64 = 8 * 60 * 60;
pub const REMEMBERED_SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stay {
    #[default]
    Brief,
    Remembered,
}

impl Stay {
    #[must_use]
    pub const fn seconds(self) -> i64 {
        match self {
            Self::Brief => SESSION_SECONDS,
            Self::Remembered => REMEMBERED_SESSION_SECONDS,
        }
    }
}

#[derive(PartialEq, Eq)]
pub enum Claim {
    Success(String),
    Invalid,
    Unavailable,
    RateLimited,
}

impl std::fmt::Debug for Claim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Success(_) => "Success",
            Self::Invalid => "Invalid",
            Self::Unavailable => "Unavailable",
            Self::RateLimited => "RateLimited",
        })
    }
}

pub trait Owner<D: Db> {
    fn name(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn claim(db: &D::Tx<'_>, token: &str, name: &str, stay: Stay, now: i64) -> Result<Claim, D::Failure>;
}
