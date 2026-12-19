pub mod json;
pub mod rpc;
pub mod tokens;
pub mod turn;

use std::fmt::Debug;

use serde_json::Value;

const READER: &str = "reader";
const OTHER: &str = "other";
const CONNECTION: &str = "source";
const ELSEWHERE: &str = "elsewhere";
const READER_KEY: &str = "key-reader";
const OTHER_KEY: &str = "key-other";
const UNUSED_KEY: &str = "key-unused";
const LANTERN: &str = "book-lantern";
const HARBOUR: &str = "book-harbour";
const READER_TOKEN: &str = "wpa_ContractReaderAgentToken0000000000000000000";
const OTHER_TOKEN: &str = "wpa_ContractOtherAgentToken00000000000000000000";
const REVOKED_TOKEN: &str = "wpa_ContractRevokedAgentToken000000000000000000";
const INACTIVE_TOKEN: &str = "wpa_ContractInactiveAgentToken00000000000000000";
const SCRIPT_TOKEN: &str = "wpa_ContractScriptKeyToken000000000000000000000";
const UNUSED_TOKEN: &str = "wpa_ContractUnusedAgentToken0000000000000000000";
const UNKNOWN_TOKEN: &str = "wpa_ContractUnknownAgentToken000000000000000000";
const NOW: i64 = 1_772_366_400;
const STALE: i64 = NOW - 600;
const RECENT: i64 = NOW - 10;

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{step}: {error:?}"),
    }
}

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn some<T>(step: &str, value: Option<T>) -> T {
    match value {
        Some(value) => value,
        None => panic!("{step}: nothing came back"),
    }
}

fn parsed(step: &str, text: &str) -> Value {
    held(step, serde_json::from_str(text))
}

fn field(value: &Value, pointer: &str) -> Value {
    value.pointer(pointer).cloned().unwrap_or(Value::Null)
}

fn names(list: &Value) -> Vec<String> {
    list.pointer("/tools")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |tools| {
            tools
                .iter()
                .filter_map(|tool| tool.get("name").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
}

#[macro_export]
macro_rules! mcp_contract {
    (@check $db:ty, $mcp:ty, $fresh:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let db = $fresh;
            $crate::contract::$module::$name::<$db, $mcp>(&db);
        }
    };
    (@probe $db:ty, $mcp:ty, $fresh:expr, $used:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let db = $fresh;
            $crate::contract::$module::$name::<$db, $mcp>(&db, $used);
        }
    };
    ($db:ty, $mcp:ty, $fresh:expr, $used:expr) => {
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            json::literals_are_written_in_their_canonical_form);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            json::bodies_that_are_not_json_or_too_deep_are_not_values);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::malformed_requests_get_json_rpc_errors);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::unknown_methods_tools_and_ids_get_json_rpc_errors);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::initialize_and_ping_answer_for_their_caller);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::a_tool_call_carries_its_id_and_arguments);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::cross_site_and_unauthorized_calls_are_refused);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::callers_reach_only_the_tools_they_are_offered);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::tool_results_and_refusals_are_wrapped);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            rpc::tool_arguments_are_checked_against_their_schema);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            tokens::bearers_are_read_only_in_their_shape);
        $crate::mcp_contract!(@probe $db, $mcp, $fresh, $used,
            tokens::an_agent_token_authenticates_its_active_reader);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            tokens::activity_is_logged_and_counted_per_book);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            turn::a_turn_token_opens_its_grant_until_revoked_or_expired);
        $crate::mcp_contract!(@check $db, $mcp, $fresh,
            turn::a_turn_spends_its_budget_and_reports_its_events);
    };
}
