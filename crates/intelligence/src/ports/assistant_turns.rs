use rusqlite::Connection;
use wordperch_intelligence_api::assistant::turns::TurnRequest;
use wordperch_intelligence_api::assistant::turns::TurnResponse;
use wordperch_store::Result;

impl wordperch_intelligence_api::assistant::turns::TurnsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn run_turn<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        principal: &str,
        request: &TurnRequest,
        now: i64,
    ) -> Result<TurnResponse> {
        crate::assistant::run_turn::<C>(db, principal, request, now)
    }
}
