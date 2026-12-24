use crate::oidc::Identity;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linking {
    Linked,
    InUse,
    AccountNeeded,
}

pub enum Opening {
    Opened { principal: String, token: String },
    NotLinked,
    AccountNeeded,
}

impl std::fmt::Debug for Opening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Opened { principal, .. } => f.debug_tuple("Opened").field(principal).finish(),
            Self::NotLinked => f.write_str("NotLinked"),
            Self::AccountNeeded => f.write_str("AccountNeeded"),
        }
    }
}

pub trait OutsideIdentity<D: Db> {
    fn link(db: &D::Tx<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<Linking, D::Failure>;
    fn open(db: &D::Tx<'_>, identity: &Identity, role: &str, now: i64) -> Result<Opening, D::Failure>;
    fn link_of(db: &D::Conn, principal: &str, issuer: &str) -> Result<Option<(i64, Option<i64>)>, D::Failure>;
    fn unlink(db: &D::Tx<'_>, principal: &str) -> Result<(), D::Failure>;
}
