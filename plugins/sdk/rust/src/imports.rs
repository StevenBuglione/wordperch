#[cfg(target_arch = "wasm32")]
use crate::bindings::wordperch::plugin as host;
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::imports as host;

pub mod log {
    use super::host;

    pub fn info(message: &str) {
        host::log::info(message);
    }

    pub fn warn(message: &str) {
        host::log::warn(message);
    }
}

pub mod clock {
    use super::host;

    pub fn now_seconds() -> i64 {
        host::clock::now_seconds()
    }
}

pub mod settings {
    use super::host;

    pub fn get(key: &str) -> Option<String> {
        host::settings::get(key)
    }
}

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

    pub fn keys(prefix: &str) -> Vec<String> {
        host::storage::keys(prefix)
    }
}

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

pub mod library {
    use super::host;
    use crate::BookFacts;

    pub fn book(id: &str) -> Option<BookFacts> {
        host::library::book(id)
    }
}

#[cfg(feature = "fixture")]
pub mod testing {
    use super::host;

    pub fn sleep(millis: u32) {
        host::testing::sleep(millis);
    }
}

impl crate::HttpResult {
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, String> {
        serde_json::from_str(&self.body).map_err(|error| format!("the answer isn't the JSON expected: {error}"))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .and_then(|(_, values)| values.first().map(String::as_str))
    }
}
