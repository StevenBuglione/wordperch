use crate::Declaration;
use crate::readers::ReaderProviders;
use crate::routes::AccountRoute;
use crate::task::TaskRequest;
use crate::task::TaskResult;
use std::sync::Arc;
use wordperch_providers_api::catalog::Model;
use wordperch_providers_api::catalog::ModelOption;
use wordperch_providers_api::gate;
use wordperch_providers_api::gate::Receipt;
use wordperch_providers_api::gate::TaskProvider;
use wordperch_store::Result;

impl wordperch_providers_api::routes::AccountRoute<wordperch_store::Sqlite, crate::Providers> for AccountRoute {
    #[inline]
    fn entry(&self) -> &crate::accounts::Entry {
        &self.entry
    }
    #[inline]
    fn chooses_model(&self) -> bool {
        self.chooses_model
    }
    #[inline]
    fn model(&self) -> &str {
        &self.model
    }
    #[inline]
    fn accepts(&self, reader: &str, model: &str) -> bool {
        AccountRoute::accepts(self, reader, model)
    }
    #[inline]
    fn id(&self) -> &str {
        AccountRoute::id(self)
    }
    #[inline]
    fn choice_id(&self) -> String {
        AccountRoute::choice_id(self)
    }
    #[inline]
    fn connections(&self) -> &Arc<ReaderProviders> {
        AccountRoute::connections(self)
    }
    #[inline]
    fn declaration(&self) -> &Declaration {
        AccountRoute::declaration(self)
    }
    #[inline]
    fn tasks(&self) -> Vec<String> {
        AccountRoute::tasks(self)
    }
    #[inline]
    fn learn_models(&self, reader: &str) -> impl Future<Output = ()> + Send {
        AccountRoute::learn_models(self, reader)
    }
    #[inline]
    fn models(&self, reader: &str) -> Vec<Model> {
        AccountRoute::models(self, reader)
    }
    #[inline]
    fn free(&self) -> bool {
        AccountRoute::free(self)
    }
    #[inline]
    fn option(&self, state: &str) -> ModelOption {
        AccountRoute::option(self, state)
    }
    #[inline]
    fn provider(&self, reader: &str, model: &str) -> TaskProvider {
        AccountRoute::provider(self, reader, model)
    }
    #[inline]
    fn gate(&self, reader: &str, model: &str) -> gate::Route {
        AccountRoute::gate(self, reader, model)
    }
    #[inline]
    fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<wordperch_store::Sqlite>,
    ) -> impl Future<Output = Result<TaskResult>> + Send {
        AccountRoute::run(self, reader, request, receipt)
    }
}
