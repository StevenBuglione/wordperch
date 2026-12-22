use crate::Hosts;
use crate::catalog::Model;
use crate::catalog::ModelOption;
use crate::gate;
use crate::gate::Receipt;
use crate::providers::Declaration;
use crate::providers::task::TaskRequest;
use crate::providers::task::TaskResult;
use crate::tasks::model::TaskProvider;
use std::future::Future;
use std::sync::Arc;
use wordperch_core::db::Db;

pub trait AccountRoute<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn entry(&self) -> &crate::providers::accounts::Entry<D, I>;
    fn chooses_model(&self) -> bool;
    fn id(&self) -> &str;
    fn choice_id(&self) -> String;
    fn connections(&self) -> &Arc<I::ReaderProviders>;
    fn declaration(&self) -> &Declaration;
    fn tasks(&self) -> Vec<String>;
    fn learn_models(&self, reader: &str) -> impl Future<Output = ()> + Send;
    fn models(&self, reader: &str) -> Vec<Model>;
    fn free(&self) -> bool;
    fn option(&self, state: &str) -> ModelOption;
    fn provider(&self, reader: &str, model: &str) -> TaskProvider;
    fn gate(&self, reader: &str, model: &str) -> gate::Route;
    fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<D, I>,
    ) -> impl Future<Output = Result<TaskResult, D::Failure>> + Send;
}
