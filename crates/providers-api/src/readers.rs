use crate::AccountStatus;
use crate::Declaration;
use crate::Hosts;
use crate::Surface;
use crate::gate::Receipt;
use crate::gate::Usage;
use crate::task::TaskRequest;
use crate::task::TaskResult;
use std::future::Future;
use wordperch_core::db::Db;
#[derive(Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: String,
    pub authorize_url: String,
    pub domain: String,
    pub expires_at: i64,
    pub user_code: Option<String>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pending(redacted)")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct QrReference {
    pub reference: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for QrReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("QrReference(redacted)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disclosure {
    pub version: String,
    pub adults_only: bool,
    pub points: Vec<String>,
    pub manage: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agreement {
    NotGiven,
    Outdated,
    Given,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Revoked,
    Open,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disconnected {
    pub removed: bool,
    pub access: Option<Access>,
}

pub trait ReaderProviders<D: Db, P: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn declaration(&self) -> &Declaration;
    fn disclosure(&self) -> Option<&Disclosure>;
    fn agreement(&self, reader: &str) -> Result<Agreement, D::Failure>;
    fn agree(&self, reader: &str, version: &str, adult: bool) -> Result<(), D::Failure>;
    fn status(&self, reader: &str) -> impl Future<Output = Result<AccountStatus, D::Failure>> + Send;
    fn handoff(&self, reader: &str, surface: Surface) -> Result<QrReference, D::Failure>;
    fn redeem(
        &self,
        reader: &str,
        surface: Surface,
        reference: &str,
    ) -> impl Future<Output = Result<Pending, D::Failure>> + Send;
    fn handed(&self, reader: &str, reference: &str) -> &'static str;
    fn begin(&self, reader: &str, surface: Surface) -> impl Future<Output = Result<Pending, D::Failure>> + Send;
    fn complete(
        &self,
        reader: &str,
        surface: Surface,
        flow: &str,
        code: &str,
    ) -> impl Future<Output = Result<AccountStatus, D::Failure>> + Send;
    fn progress(&self, reader: &str, flow: &str) -> &'static str;
    fn cancel_sign_in(&self, reader: &str, flow: &str);
    fn access_page(&self) -> Option<&str>;
    fn disconnect(&self, reader: &str) -> impl Future<Output = Result<Disconnected, D::Failure>> + Send;
    fn stand_by(&self, reader: &str);
    fn cancel(&self, reader: &str);
    fn usage(&self, reader: &str, reference: &str) -> impl Future<Output = Option<Usage>> + Send;
    fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<D>,
    ) -> impl Future<Output = Result<TaskResult, D::Failure>> + Send;
}
