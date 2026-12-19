use super::Parsed;
use wordperch_store::Sqlite;

impl wordperch_mcp_api::json::JsonCalls<Sqlite> for crate::Mcp {
    #[inline]
    fn parse(bytes: &[u8]) -> Parsed {
        super::parse(bytes)
    }
}
