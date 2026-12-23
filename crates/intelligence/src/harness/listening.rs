use std::sync::Arc;

use wordperch_harness_api::{Loaded, OperationKind, Thinking};

use super::Listener;
use crate::providers::task::{ReasoningFn, TaskRequest, TextFn};

const NEW_BLOCK: &str = "\n\n";

pub struct Listening {
    text: Option<TextFn>,
    reasoning: Option<ReasoningFn>,
    summary: bool,
}

impl std::fmt::Debug for Listening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listening")
            .field("text", &self.text.is_some())
            .field("reasoning", &self.reasoning.is_some())
            .finish_non_exhaustive()
    }
}

impl Listening {
    pub fn to(request: &TaskRequest, loaded: &Loaded) -> Self {
        let form = loaded.thinking(OperationKind::Task);
        Self {
            text: request.prose.then(|| Arc::clone(&request.on_text)),
            ..Self::thoughts(request, form)
        }
    }

    pub fn thoughts(request: &TaskRequest, form: Thinking) -> Self {
        Self {
            text: None,
            reasoning: (request.prose && form.has_words()).then(|| Arc::clone(&request.on_reasoning)),
            summary: form.is_summary(),
        }
    }
}

impl Listener for Listening {
    fn answer(&self, text: &str) {
        if let Some(tell) = &self.text {
            tell(text);
        }
    }

    fn reasoning(&self, text: &str, last: bool) {
        let Some(tell) = &self.reasoning else { return };
        if !text.is_empty() {
            tell(text, self.summary);
        }
        if last {
            tell(NEW_BLOCK, self.summary);
        }
    }
}
