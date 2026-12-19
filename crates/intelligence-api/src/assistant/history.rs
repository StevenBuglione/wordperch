use crate::Hosts;
use wordperch_core::db::Db;

pub trait HistoryCalls<D: Db, I: Hosts<D>> {
    fn clear_history(db: &D::Conn, principal: &str) -> Result<(), D::Failure>;
    fn forget_operations(db: &D::Conn, principal: &str, operations: &[String]) -> Result<(), D::Failure>;
}
