//! The readers' key vault, in memory.

#![allow(dead_code, reason = "each test file uses part of it")]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use wordperch_intelligence::providers::router::{ReaderKeys, Secret};

/// The vault, in memory: what each reader linked, and whether OpenRouter refused it.
#[derive(Default)]
pub(crate) struct Keys {
    linked: Mutex<BTreeMap<String, (String, bool)>>,
}

impl Keys {
    pub(crate) fn with(reader: &str, key: &str) -> Arc<Self> {
        let keys = Self::default();
        keys.link(reader, key).unwrap();
        Arc::new(keys)
    }

    pub(crate) fn get(&self, reader: &str) -> Option<(String, bool)> {
        self.linked.lock().unwrap().get(reader).cloned()
    }
}

impl ReaderKeys for Keys {
    fn has(&self, reader: &str) -> Result<bool, String> {
        Ok(self.get(reader).is_some_and(|(_, refused)| !refused))
    }

    fn key(&self, reader: &str) -> Result<Option<Secret>, String> {
        Ok(self
            .get(reader)
            .filter(|(_, refused)| !refused)
            .map(|(k, _)| Secret::new(k)))
    }

    fn link(&self, reader: &str, key: &str) -> Result<(), String> {
        self.linked.lock().unwrap().insert(reader.into(), (key.into(), false));
        Ok(())
    }

    fn refused(&self, reader: &str) -> Result<(), String> {
        if let Some(entry) = self.linked.lock().unwrap().get_mut(reader) {
            entry.1 = true;
        }
        Ok(())
    }

    fn remove(&self, reader: &str) -> Result<(), String> {
        self.linked.lock().unwrap().remove(reader);
        Ok(())
    }
}
