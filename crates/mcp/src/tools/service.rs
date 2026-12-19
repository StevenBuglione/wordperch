use wordperch_store::Sqlite;

impl wordperch_mcp_api::tools::Tools<Sqlite> for crate::Mcp {
    #[inline]
    fn explain(reason: &str) -> String {
        super::explain(reason)
    }
}
