use crate::Hosts;
use std::future::Future;
use std::time::Duration;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub prompt: Duration,
    pub sign_in: Duration,
    pub run: Duration,
    pub disconnect: Duration,
    pub unused: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            prompt: Duration::from_secs(30),
            sign_in: Duration::from_mins(15),
            run: Duration::from_secs(240),
            disconnect: Duration::from_secs(30),
            unused: Duration::from_mins(2),
        }
    }
}

pub trait CodexProvider<D: Db, I: Hosts<D>>: Clone + Send + Sync + Sized + std::fmt::Debug + 'static {
    fn status<'a>(
        &'a self,
        reader: &'a str,
    ) -> impl Future<Output = Result<crate::providers::AccountStatus, crate::providers::Failure>> + Send + 'a;
    fn models(&self, reader: &str) -> Vec<(String, String)>;
}
