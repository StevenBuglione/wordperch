use wordperch_mcp_api::tools::Offers;
use wordperch_store::Sqlite;

impl wordperch_mcp_api::tools::Tools<Sqlite> for crate::Mcp {
    #[inline]
    fn explain(reason: &str) -> String {
        super::explain(reason)
    }

    #[inline]
    fn turn_names(offers: Offers) -> Vec<&'static str> {
        super::turn_names(offers)
    }

    #[inline]
    fn turn_title(name: &str) -> &'static str {
        super::turn_title(name)
    }
}
