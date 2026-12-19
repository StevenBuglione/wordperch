use wordperch_core::db::Db;
use wordperch_core::reading::reach::ConfirmedReach;

pub trait Reading<D: Db> {
    fn confirmed_reach(db: &D::Conn, principal: &str, edition: &str) -> Result<ConfirmedReach, D::Failure>;
    fn evidence_text(db: &D::Conn, edition: &str, href: &str) -> Result<String, D::Failure>;
}
