use std::sync::{Arc, Mutex, PoisonError};

use wordperch_intelligence_api::providers::turns::Used;
use wordperch_intelligence_api::rules::spaces::KeyFilter;
use wordperch_voice_api::LiveTools;

use super::Guard;
use crate::providers::TaskRequest;
use crate::tasks::model::Part;
use crate::tasks::store::Handle;
use crate::tasks::wire::{Mode, text};

pub(super) struct Streamed {
    task: Arc<Handle>,
    keys: Option<Mutex<KeyFilter>>,
    guard: Arc<Guard>,
    summary: Mutex<bool>,
    aloud: Option<Arc<dyn LiveTools>>,
}

impl Streamed {
    pub(super) fn new(task: &Arc<Handle>, guard: Arc<Guard>, request: &TaskRequest, keyed: bool) -> Self {
        Self {
            task: Arc::clone(task),
            keys: keyed.then(Mutex::default),
            guard,
            summary: Mutex::new(false),
            aloud: request.aloud.as_ref().map(|aloud| Arc::clone(&aloud.tools)),
        }
    }

    pub(super) fn listen(self: &Arc<Self>, request: &mut TaskRequest) {
        let streamed = Arc::clone(self);
        request.on_text = Arc::new(move |delta: &str| streamed.answered(delta));
        let streamed = Arc::clone(self);
        request.on_reasoning = Arc::new(move |delta: &str, summary: bool| {
            *streamed.summary.lock().unwrap_or_else(PoisonError::into_inner) = summary;
            streamed.thought(&streamed.guard.push(delta), summary);
        });
        let streamed = Arc::clone(self);
        request.on_tool = Arc::new(move |used: Used| streamed.used(used));
    }

    fn thought(&self, clean: &str, summary: bool) {
        if let Some(why) = self.guard.held_back() {
            self.task.signal.held_back(why);
        }
        if clean.is_empty() || self.task.stopped() {
            return;
        }
        self.task.reasoning(clean, summary);
        if let Some(aloud) = &self.aloud {
            aloud.thought(clean, summary);
        }
    }

    fn settled(&self) {
        let summary = *self.summary.lock().unwrap_or_else(PoisonError::into_inner);
        self.thought(&self.guard.pause(), summary);
    }

    fn answered(&self, delta: &str) {
        self.settled();
        let clean = match &self.keys {
            Some(keys) => keys.lock().unwrap_or_else(PoisonError::into_inner).push(delta),
            None => delta.to_owned(),
        };
        self.task.text(&clean);
    }

    fn used(&self, used: Used) {
        self.settled();
        if let Some(shown) = self.task.used(used)
            && let Some(aloud) = &self.aloud
        {
            aloud.used(&text(&Part::ToolCall(shown), Mode::Full));
        }
    }

    pub(super) fn finish(&self) {
        self.settled();
        if let Some(keys) = &self.keys {
            let rest = keys.lock().unwrap_or_else(PoisonError::into_inner).finish();
            self.task.text(&rest);
        }
    }
}
