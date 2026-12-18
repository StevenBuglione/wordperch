//! The smallest plugin the `wordperch-plugin` SDK makes (#269): it writes only `start`, which contributes nothing and
//! logs one line. Every other export is the SDK's empty one, so the host's tests can call each export and see the
//! SDK's default answers.

use wordperch_plugin::{Contributions, Plugin, log};

#[derive(Default)]
struct Minimal;

impl Plugin for Minimal {
    fn start(&self) -> Result<Contributions, String> {
        log::info("minimal started");
        Ok(Contributions::default())
    }
}

wordperch_plugin::export!(Minimal);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{Logged, TestHost};
    use wordperch_plugin::{Caller, Contributions, Method, Request};

    use super::Minimal;

    #[test]
    fn it_starts_with_nothing_and_answers_every_call_emptily() {
        let host = TestHost::<Minimal>::new(include_str!("../plugin.json"));
        assert_eq!(host.start(), Ok(Contributions::default()));
        assert_eq!(host.logs(), [Logged::Info("minimal started".into())]);
        assert_eq!(
            host.handle(Request::new(Method::Get, "x", Caller::owner())),
            Err("no handler for GET x".into())
        );
    }
}
