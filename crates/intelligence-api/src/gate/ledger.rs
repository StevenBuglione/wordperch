use crate::Hosts;
use crate::gate::Usage;
use crate::study::operations::StudyCost;
use crate::tasks::model::TaskKind;
use wordperch_core::db::Db;

pub trait LedgerCalls<D: Db, I: Hosts<D>> {
    fn check(db: &D::Conn, reader: &str, book: Option<&str>, choice: &crate::gate::Choice) -> Result<(), D::Failure>;
    fn consent_required(provider: &str) -> bool;
    fn expire_receipts(db: &D::Conn, now: i64) -> Result<(), D::Failure>;
    fn kind(task: &str, compares: bool) -> TaskKind;
    fn privacy(db: &D::Conn, reader: &str, book: Option<&str>) -> Result<(i64, bool), D::Failure>;
    fn quote(
        db: &D::Conn,
        reader: &str,
        provider: &str,
        task: &str,
        since: i64,
        compares: &str,
    ) -> Result<StudyCost, D::Failure>;
    fn report(
        db: &D::Conn,
        reader: &str,
        id: &str,
        end: Option<(&str, i64)>,
        usage: &Usage,
    ) -> Result<bool, D::Failure>;
    fn settle(db: &D::Conn, reader: &str, id: &str, state: &str, now: i64) -> Result<bool, D::Failure>;
}
