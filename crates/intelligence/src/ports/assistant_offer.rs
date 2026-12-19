use wordperch_intelligence_api::assistant::offer::Bound;
use wordperch_intelligence_api::assistant::offer::Offer;

impl wordperch_intelligence_api::assistant::offer::OfferCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn offer(model: &str, bound: &Bound<'_>) -> Offer {
        crate::assistant::offer::offer(model, bound)
    }
    #[inline]
    fn session(reader: &str, display: bool, verifier: &[u8]) -> String {
        crate::assistant::offer::session(reader, display, verifier)
    }
}
