//! What the server offers a plugin. In a component these call the host; in a native build (a plugin's own tests) they
//! call the [`TestHost`](crate::test_host::TestHost) running the test, which applies the server's rules.

#[cfg(target_arch = "wasm32")]
use crate::bindings::wordperch::plugin as host;
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::imports as host;

/// The plugin's log, shown to the owner. Messages are cut to 2000 characters. Always available.
pub mod log {
    use super::host;

    pub fn info(message: &str) {
        host::log::info(message);
    }

    pub fn warn(message: &str) {
        host::log::warn(message);
    }
}

/// The server's clock. Always available.
pub mod clock {
    use super::host;

    /// Seconds since 1970 UTC.
    pub fn now_seconds() -> i64 {
        host::clock::now_seconds()
    }
}

/// The values the owner entered for the settings `plugin.json` declares. Always available.
pub mod settings {
    use super::host;

    pub fn get(key: &str) -> Option<String> {
        host::settings::get(key)
    }
}

/// A store kept across restarts and upgrades, shared by every caller of the plugin. Needs `storage`. Keys are 1 to
/// 200 characters and values at most 1,000,000; `put` refuses others with a reason.
pub mod storage {
    use super::host;

    pub fn get(key: &str) -> Option<String> {
        host::storage::get(key)
    }

    pub fn put(key: &str, value: &str) -> Result<(), String> {
        host::storage::put(key, value)
    }

    pub fn delete(key: &str) {
        host::storage::delete(key);
    }

    /// The keys that start with `prefix`, in order.
    pub fn keys(prefix: &str) -> Vec<String> {
        host::storage::keys(prefix)
    }
}

/// The calling reader's own part of [`storage`](super::storage): the same rows under `reader/<reader id or owner>/`.
/// Needs `storage`. Refused with a reason in calls with no caller (schedules, metadata lookups, hooks).
pub mod reader_storage {
    use super::host;

    pub fn get(key: &str) -> Result<Option<String>, String> {
        host::reader_storage::get(key)
    }

    pub fn put(key: &str, value: &str) -> Result<(), String> {
        host::reader_storage::put(key, value)
    }

    pub fn delete(key: &str) -> Result<(), String> {
        host::reader_storage::delete(key)
    }

    pub fn keys(prefix: &str) -> Result<Vec<String>, String> {
        host::reader_storage::keys(prefix)
    }
}

/// Outbound HTTPS to the hosts the plugin's `network:<host>` permissions name, and only those: no userinfo, no
/// redirects, a 10 s connect and 30 s request limit, at most 1 MiB sent and 4 MiB received. The server sends
/// `User-Agent: WordPerch-plugin/<id>`.
pub mod http {
    use super::host;
    use crate::{HttpError, HttpResult};

    fn pairs(headers: &[(&str, &str)]) -> Vec<(String, String)> {
        headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<HttpResult, HttpError> {
        host::http::get(url, &pairs(headers))
    }

    pub fn post(url: &str, body: &str, content_type: &str, headers: &[(&str, &str)]) -> Result<HttpResult, HttpError> {
        host::http::post(url, body, content_type, &pairs(headers))
    }
}

/// Books in the server's library. Needs `library:read`.
pub mod library {
    use super::host;
    use crate::BookFacts;

    /// The book with this id, or none when there is no such book.
    pub fn book(id: &str) -> Option<BookFacts> {
        host::library::book(id)
    }
}

/// Only for the server's own test fixtures: the server links it in its tests and refuses any other component that
/// imports it.
#[cfg(feature = "fixture")]
pub mod testing {
    use super::host;

    /// Blocks the calling instance for `millis` milliseconds, as a plugin waiting on something slow would.
    pub fn sleep(millis: u32) {
        host::testing::sleep(millis);
    }
}

impl crate::HttpResult {
    /// The body read as JSON.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, String> {
        serde_json::from_str(&self.body).map_err(|error| format!("the answer isn't the JSON expected: {error}"))
    }

    /// The first value of a response header, matched without regard to case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .and_then(|(_, values)| values.first().map(String::as_str))
    }
}
