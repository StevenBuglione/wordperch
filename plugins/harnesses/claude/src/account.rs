use serde_json::{Map, Value};
use wordperch_harness::{AccountState, Output, Problem, Replies};

const LONGEST: usize = 64 << 10;

#[derive(Debug, Default)]
pub(crate) struct Account {
    printed: String,
}

fn state(status: &Map<String, Value>) -> AccountState {
    let is = |name: &str, wanted: &str| status.get(name).and_then(Value::as_str) == Some(wanted);
    if status.get("loggedIn").and_then(Value::as_bool) != Some(true) {
        AccountState::SignedOut
    } else if is("authMethod", "claude.ai") && is("apiProvider", "firstParty") {
        AccountState::Connected
    } else {
        AccountState::OtherAccount
    }
}

impl Account {
    pub(crate) fn line(&mut self, line: &str) {
        if self.printed.len() + line.len() <= LONGEST {
            self.printed.push_str(line);
            self.printed.push('\n');
        }
    }

    pub(crate) fn exited(&self, replies: &mut Replies) {
        if let Ok(Value::Object(status)) = serde_json::from_str::<Value>(&self.printed) {
            replies.push(Output::Account(state(&status)));
            replies.finish("");
        } else {
            replies.fail(Problem::Account.because("did not say which account is signed in"));
        }
    }
}
