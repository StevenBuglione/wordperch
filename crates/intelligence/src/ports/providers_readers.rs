use crate::gate::Receipt;
use crate::gate::Usage;
use crate::providers::AccountStatus;
use crate::providers::Declaration;
use crate::providers::Surface;
use crate::providers::readers::ReaderProviders;
use crate::providers::task::TaskRequest;
use crate::providers::task::TaskResult;
use wordperch_intelligence_api::providers::readers::Agreement;
use wordperch_intelligence_api::providers::readers::Disclosure;
use wordperch_intelligence_api::providers::readers::Pending;
use wordperch_intelligence_api::providers::readers::QrReference;
use wordperch_store::Result;

impl wordperch_intelligence_api::providers::readers::ReaderProviders<wordperch_store::Sqlite, crate::Intelligence>
    for ReaderProviders
{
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
    fn disconnect(&self, reader: &str) -> impl Future<Output = Result<bool>> + Send {
        ReaderProviders::disconnect(self, reader)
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
        receipt: &dyn Receipt<wordperch_store::Sqlite, crate::Intelligence>,
    ) -> impl Future<Output = Result<TaskResult>> + Send {
        ReaderProviders::run(self, reader, request, receipt)
    }
}
