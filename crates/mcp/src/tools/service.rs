use wordperch_store::Sqlite;

impl wordperch_mcp_api::tools::Tools<Sqlite> for crate::Mcp {
    #[inline]
    fn explain(reason: &str) -> String {
        super::explain(reason)
    }

    #[inline]
    fn turn_names(book: bool, acts: bool) -> Vec<&'static str> {
        super::turn_names(book, acts)
    }

    #[inline]
    fn turn_title(name: &str) -> &'static str {
        super::turn_title(name)
    }
}
