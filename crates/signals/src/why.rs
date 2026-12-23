use std::sync::{Mutex, PoisonError};

use crate::record::Record;
use crate::word::{Label, Name};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Why {
    pub reason: Label,
    pub setting: Option<Label>,
    pub frame: Option<Name>,
    pub plugin: Option<(Name, Name)>,
    pub program: Option<Name>,
}

impl Why {
    pub const fn plain(reason: &'static str) -> Self {
        Self {
            reason: Label::new(reason),
            setting: None,
            frame: None,
            plugin: None,
            program: None,
        }
    }

    pub(crate) fn told(self, record: Record) -> Record {
        let (plugin, version) = self.plugin.unzip();
        record
            .with("wordperch.ai.reason", self.reason)
            .maybe("wordperch.ai.setting", self.setting)
            .maybe("wordperch.ai.frame", self.frame)
            .maybe("wordperch.ai.plugin", plugin)
            .maybe("wordperch.ai.plugin.version", version)
            .maybe("wordperch.ai.program.version", self.program)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Kept(Mutex<Option<Why>>);

impl Kept {
    pub(crate) fn set(&self, why: Option<Why>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = why;
    }

    pub(crate) fn fill(&self, why: Why) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(why);
    }

    pub(crate) fn get(&self) -> Option<Why> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}
