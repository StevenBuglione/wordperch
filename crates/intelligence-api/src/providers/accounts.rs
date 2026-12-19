use crate::Hosts;
use std::sync::Arc;
use wordperch_core::db::Db;

pub trait Accounts<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn voice(&self) -> Option<&I::CodexProvider>;
    fn entries(&self) -> Result<Vec<Entry<D, I>>, D::Failure>;
    fn routes(&self) -> Result<Vec<Arc<I::AccountRoute>>, D::Failure>;
    fn get(&self, id: &str) -> Result<Entry<D, I>, D::Failure>;
}

pub type NotForFn = std::sync::Arc<dyn Fn(&str) -> Option<&'static str> + Send + Sync>;

pub struct Entry<D: Db, I: Hosts<D>> {
    pub id: &'static str,
    pub label: &'static str,
    pub domain: &'static str,
    pub connections: std::sync::Arc<I::ReaderProviders>,
    pub method: &'static str,
    pub slot: Option<wordperch_accounts_api::vault::Slot>,
    pub not_for: NotForFn,
    pub harness: Option<&'static str>,
    pub cost: Option<&'static str>,
    pub data_handling: Option<&'static str>,
}

impl<D: Db, I: Hosts<D>> Clone for Entry<D, I> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            label: self.label,
            domain: self.domain,
            connections: std::sync::Arc::clone(&self.connections),
            method: self.method,
            slot: self.slot,
            not_for: std::sync::Arc::clone(&self.not_for),
            harness: self.harness,
            cost: self.cost,
            data_handling: self.data_handling,
        }
    }
}

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Entry<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({})", self.id)
    }
}
