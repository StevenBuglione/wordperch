//! The imports, answered by the running [`TestHost`](super::TestHost) with the server's rules. The functions have the
//! signatures of the generated bindings, so `crate::imports` calls either one.

use super::{Logged, State, current};
use crate::manifest;
use crate::text::{length, take};

/// The server traps when a plugin calls an import the owner didn't grant, which stops the plugin's call; the test
/// host panics with the server's text.
fn granted(state: &State, permission: &str, import: &str) {
    if !state.manifest().asks(permission) {
        panic!("{import}: The owner has not granted '{permission}'. The server traps here, which stops the call.");
    }
}

pub(crate) mod log {
    use super::*;

    pub(crate) fn info(message: &str) {
        current(|state| state.logs.push(Logged::Info(take(message, 2000).to_owned())));
    }

    pub(crate) fn warn(message: &str) {
        current(|state| state.logs.push(Logged::Warn(take(message, 2000).to_owned())));
    }
}

pub(crate) mod clock {
    use super::*;

    pub(crate) fn now_seconds() -> i64 {
        current(|state| state.clock)
    }
}

pub(crate) mod settings {
    use super::*;

    pub(crate) fn get(key: &str) -> Option<String> {
        current(|state| state.settings.get(key).cloned())
    }
}

pub(crate) mod storage {
    use super::*;

    pub(super) fn valid_key(key: &str) -> bool {
        (1..=200).contains(&length(key))
    }

    /// A key the server could never store finds nothing.
    pub(crate) fn get_in(state: &mut State, key: &str) -> Option<String> {
        granted(state, manifest::STORAGE, "storage");
        valid_key(key).then(|| state.storage.get(key).cloned()).flatten()
    }

    pub(crate) fn put_in(state: &mut State, key: &str, value: &str) -> Result<(), String> {
        granted(state, manifest::STORAGE, "storage");
        if !valid_key(key) {
            return Err("Keys are 1 to 200 characters.".into());
        }
        if length(value) > 1_000_000 {
            return Err("Values are limited to one million characters.".into());
        }
        state.storage.insert(key.into(), value.into());
        Ok(())
    }

    pub(crate) fn delete_in(state: &mut State, key: &str) {
        granted(state, manifest::STORAGE, "storage");
        state.storage.remove(key);
    }

    pub(crate) fn keys_in(state: &mut State, prefix: &str) -> Vec<String> {
        granted(state, manifest::STORAGE, "storage");
        state
            .storage
            .keys()
            .filter(|key| key.starts_with(prefix))
            .cloned()
            .collect()
    }

    pub(crate) fn get(key: &str) -> Option<String> {
        current(|state| get_in(state, key))
    }

    pub(crate) fn put(key: &str, value: &str) -> Result<(), String> {
        current(|state| put_in(state, key, value))
    }

    pub(crate) fn delete(key: &str) {
        current(|state| delete_in(state, key));
    }

    pub(crate) fn keys(prefix: &str) -> Vec<String> {
        current(|state| keys_in(state, prefix))
    }
}

/// The caller's rows: `reader/<reader id or owner>/<key>`, the whole key within storage's limits. Keys come back
/// without that prefix. The plugin's own calls (schedules, lookups) have no reader.
pub(crate) mod reader_storage {
    use super::storage::{delete_in, get_in, keys_in, put_in, valid_key};
    use super::*;

    fn prefix(state: &mut State) -> Result<String, String> {
        granted(state, manifest::STORAGE, "reader-storage");
        match &state.caller {
            Some(caller) if caller.is_owner() => Ok("reader/owner/".into()),
            Some(caller) => Ok(format!("reader/{}/", caller.reader_id.as_deref().unwrap_or_default())),
            None => Err("This call has no reader, so it has no reader storage.".into()),
        }
    }

    pub(crate) fn get(key: &str) -> Result<Option<String>, String> {
        current(|state| {
            let full = prefix(state)? + key;
            Ok(if key.is_empty() || !valid_key(&full) {
                None
            } else {
                get_in(state, &full)
            })
        })
    }

    pub(crate) fn put(key: &str, value: &str) -> Result<(), String> {
        current(|state| {
            let full = prefix(state)? + key;
            if key.is_empty() {
                return Err("Keys are 1 to 200 characters.".into());
            }
            put_in(state, &full, value)
        })
    }

    pub(crate) fn delete(key: &str) -> Result<(), String> {
        current(|state| prefix(state).map(|p| delete_in(state, &format!("{p}{key}"))))
    }

    pub(crate) fn keys(key_prefix: &str) -> Result<Vec<String>, String> {
        current(|state| {
            let p = prefix(state)?;
            let keys = keys_in(state, &format!("{p}{key_prefix}"));
            Ok(keys.into_iter().map(|key| key[p.len()..].to_owned()).collect())
        })
    }
}

pub(crate) mod http {
    use crate::{HttpError, HttpResult};

    pub(crate) fn get(url: &str, headers: &[(String, String)]) -> Result<HttpResult, HttpError> {
        super::current(|state| super::super::http::send(state, "GET", url, None, headers))
    }

    pub(crate) fn post(
        url: &str,
        body: &str,
        content_type: &str,
        headers: &[(String, String)],
    ) -> Result<HttpResult, HttpError> {
        super::current(|state| super::super::http::send(state, "POST", url, Some((body, content_type)), headers))
    }
}

pub(crate) mod library {
    use super::*;
    use crate::BookFacts;

    pub(crate) fn book(id: &str) -> Option<BookFacts> {
        current(|state| {
            granted(state, manifest::LIBRARY_READ, "library");
            state.books.get(id).cloned()
        })
    }
}

#[cfg(feature = "fixture")]
pub(crate) mod testing {
    use super::*;

    pub(crate) fn sleep(millis: u32) {
        current(|state| state.sleeps.push(millis));
    }
}
