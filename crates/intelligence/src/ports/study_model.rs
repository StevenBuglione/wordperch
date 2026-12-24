use crate::gate::Account;
use crate::gate::Call;
use crate::gate::Gated;
use crate::rules::study::StudyDraft;
use wordperch_providers_api::task::TaskRequest;
use wordperch_store::Result;

impl wordperch_intelligence_api::study::model::ModelCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn written<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        gated: &Gated<'_>,
        account: &dyn Account<wordperch_store::Sqlite, crate::Intelligence>,
        call: Call,
        task: TaskRequest,
    ) -> impl Future<Output = Result<StudyDraft>> + Send {
        crate::study::model::written::<C>(gated, account, call, task)
    }
}
