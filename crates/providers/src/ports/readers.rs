use crate::AccountStatus;
use crate::Declaration;
use crate::Surface;
use crate::readers::ReaderProviders;
use crate::task::TaskRequest;
use crate::task::TaskResult;
use wordperch_providers_api::gate::Receipt;
use wordperch_providers_api::gate::Usage;
use wordperch_providers_api::readers::Agreement;
use wordperch_providers_api::readers::Disclosure;
use wordperch_providers_api::readers::Disconnected;
use wordperch_providers_api::readers::Pending;
use wordperch_providers_api::readers::QrReference;
use wordperch_store::Result;

impl wordperch_providers_api::readers::ReaderProviders<wordperch_store::Sqlite, crate::Providers> for ReaderProviders {
    #[inline]
    fn declaration(&self) -> &Declaration {
        ReaderProviders::declaration(self)
    }
    #[inline]
    fn disclosure(&self) -> Option<&Disclosure> {
        ReaderProviders::disclosure(self)
    }
    #[inline]
    fn agreement(&self, reader: &str) -> Result<Agreement> {
        ReaderProviders::agreement(self, reader)
    }
    #[inline]
    fn agree(&self, reader: &str, version: &str, adult: bool) -> Result<()> {
        ReaderProviders::agree(self, reader, version, adult)
    }
    #[inline]
    fn status(&self, reader: &str) -> impl Future<Output = Result<AccountStatus>> + Send {
        ReaderProviders::status(self, reader)
    }
    #[inline]
    fn handoff(&self, reader: &str, surface: Surface) -> Result<QrReference> {
        ReaderProviders::handoff(self, reader, surface)
    }
    #[inline]
    fn redeem(&self, reader: &str, surface: Surface, reference: &str) -> impl Future<Output = Result<Pending>> + Send {
        ReaderProviders::redeem(self, reader, surface, reference)
    }
    #[inline]
    fn handed(&self, reader: &str, reference: &str) -> &'static str {
        ReaderProviders::handed(self, reader, reference)
    }
    #[inline]
    fn begin(&self, reader: &str, surface: Surface) -> impl Future<Output = Result<Pending>> + Send {
        ReaderProviders::begin(self, reader, surface)
    }
    #[inline]
    fn complete(
        &self,
        reader: &str,
        surface: Surface,
        flow: &str,
        code: &str,
    ) -> impl Future<Output = Result<AccountStatus>> + Send {
        ReaderProviders::complete(self, reader, surface, flow, code)
    }
    #[inline]
    fn progress(&self, reader: &str, flow: &str) -> &'static str {
        ReaderProviders::progress(self, reader, flow)
    }
    #[inline]
    fn cancel_sign_in(&self, reader: &str, flow: &str) {
        ReaderProviders::cancel_sign_in(self, reader, flow);
    }
    #[inline]
    fn access_page(&self) -> Option<&str> {
        ReaderProviders::access_page(self)
    }
    #[inline]
    fn disconnect(&self, reader: &str) -> impl Future<Output = Result<Disconnected>> + Send {
        ReaderProviders::disconnect(self, reader)
    }
    #[inline]
    fn stand_by(&self, reader: &str) {
        ReaderProviders::stand_by(self, reader);
    }
    #[inline]
    fn cancel(&self, reader: &str) {
        ReaderProviders::cancel(self, reader);
    }
    #[inline]
    fn usage(&self, reader: &str, reference: &str) -> impl Future<Output = Option<Usage>> + Send {
        ReaderProviders::usage(self, reader, reference)
    }
    #[inline]
    fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<wordperch_store::Sqlite>,
    ) -> impl Future<Output = Result<TaskResult>> + Send {
        ReaderProviders::run(self, reader, request, receipt)
    }
}
