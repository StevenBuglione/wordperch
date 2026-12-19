use crate::catalog::OpenRouterList;
use wordperch_intelligence_api::catalog::Model;

impl wordperch_intelligence_api::catalog::OpenRouterList<wordperch_store::Sqlite, crate::Intelligence>
    for OpenRouterList
{
    #[inline]
    fn all(&self) -> impl Future<Output = Option<Vec<Model>>> + Send {
        OpenRouterList::all(self)
    }
}
