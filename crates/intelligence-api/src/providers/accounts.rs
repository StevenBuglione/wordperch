use crate::Hosts;
use std::sync::Arc;
use wordperch_core::db::Db;

pub trait Accounts<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn voice(&self) -> Option<&I::CodexProvider>;
    fn entries(&self) -> Result<Vec<I::Entry>, D::Failure>;
    fn routes(&self) -> Result<Vec<Arc<I::AccountRoute>>, D::Failure>;
    fn get(&self, id: &str) -> Result<I::Entry, D::Failure>;
}
