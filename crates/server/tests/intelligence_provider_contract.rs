#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod keys;
    pub(crate) mod router;
    pub(crate) mod shelf;
}

mod contract {
    pub(crate) mod claude;
    pub(crate) mod codex;
    pub(crate) mod common;
    pub(crate) mod opencode;
    mod whole_server;
}

mod qualification {
    mod programs;
    mod run;
    mod tools;
    mod vendor;
    mod watched;
}

mod claude {
    wordperch_testkit::provider_contract!(crate::contract::claude::open);
}

mod codex {
    wordperch_testkit::provider_contract!(crate::contract::codex::open);
}

mod opencode {
    wordperch_testkit::provider_contract!(crate::contract::opencode::open);
}
