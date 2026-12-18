//! The WebAssembly twin of `plugins/testing/greeter-v2` (#269): version 2 of `fixture.greeter`, new code under the
//! same id, loaded without a restart. It greets in Spanish and keeps counting in the same storage, so an upgrade from
//! version 1 carries on from version 1's count. It has the endpoint only: no slow endpoint, view or schedule.

use serde_json::json;
use wordperch_plugin::{Access, Contributions, Plugin, Request, Response, Router, storage};

#[derive(Default)]
struct Greeter;

impl Greeter {
    fn routes() -> Router<Self> {
        Router::new().get("hello/{name}", Access::Reader, |_, request| {
            let calls = match storage::get("calls") {
                Some(stored) => stored.parse::<i32>().map_err(|e| format!("{e}"))? + 1,
                None => 1,
            };
            storage::put("calls", &calls.to_string())?;
            Ok(Response::ok(&json!({
                "greeting": format!("Hola, {}", request.param("name").unwrap_or_default()),
                "version": 2,
                "calls": calls,
            })))
        })
    }
}

impl Plugin for Greeter {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default().routes(&Self::routes()))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }
}

wordperch_plugin::export!(Greeter);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{CallError, TestHost};
    use wordperch_plugin::{Caller, Method};

    use super::Greeter;

    #[test]
    fn it_greets_in_spanish_and_carries_on_counting() {
        let host = TestHost::<Greeter>::new(include_str!("../plugin.json")).with_storage("calls", "1");
        let answer = host.call(&Caller::reader("r1"), Method::Get, "hello/Ada").unwrap();
        assert_eq!(
            answer.body.as_deref(),
            Some(r#"{"greeting":"Hola, Ada","version":2,"calls":2}"#)
        );
        assert_eq!(
            host.call(&Caller::reader("r1"), Method::Get, "slow"),
            Err(CallError::NotFound)
        );
        let contributions = host.start().unwrap();
        assert!(contributions.views.is_empty() && contributions.schedules.is_empty());
    }
}
