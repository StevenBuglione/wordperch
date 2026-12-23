use super::{Call, Caller, Outcome, Parsed, Reply};
use wordperch_store::Sqlite;

impl wordperch_mcp_api::rpc::Rpc<Sqlite> for crate::Mcp {
    #[inline]
    fn same_site(origin: &str, host: Option<&str>) -> bool {
        super::same_site(origin, host)
    }

    #[inline]
    fn answered(call: &Call, result: &str) -> Reply {
        super::answered(call, result)
    }

    #[inline]
    fn result(structured: &str) -> String {
        super::result(structured)
    }

    #[inline]
    fn tool_error(text: &str, reason: Option<&str>) -> String {
        super::tool_error(text, reason)
    }

    #[inline]
    fn refused(reason: &str) -> String {
        super::refused(reason)
    }

    #[inline]
    fn library_unavailable() -> String {
        super::library_unavailable()
    }

    #[inline]
    fn handle(version: Option<&str>, too_large: bool, body: &Parsed, caller: Caller<'_>) -> Outcome {
        super::handle(version, too_large, body, caller)
    }
}
