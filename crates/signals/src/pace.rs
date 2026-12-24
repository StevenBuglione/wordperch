use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::record::Record;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Checks,
    Container,
    Program,
    Session,
    Model,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pace {
    pub checks: Option<Duration>,
    pub container: Option<Duration>,
    pub program: Option<Duration>,
    pub session: Option<Duration>,
    pub model: Option<Duration>,
}

impl Pace {
    const fn set(&mut self, stage: Stage, took: Duration) {
        let kept = match stage {
            Stage::Checks => &mut self.checks,
            Stage::Container => &mut self.container,
            Stage::Program => &mut self.program,
            Stage::Session => &mut self.session,
            Stage::Model => &mut self.model,
        };
        *kept = Some(took);
    }

    pub(crate) fn told(self, record: Record) -> Record {
        record
            .maybe("wordperch.ai.checks.ms", self.checks)
            .maybe("wordperch.ai.container.ms", self.container)
            .maybe("wordperch.ai.program.ms", self.program)
            .maybe("wordperch.ai.session.ms", self.session)
            .maybe("wordperch.ai.model.ms", self.model)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Timed(Mutex<Pace>);

impl Timed {
    pub(crate) fn took(&self, stage: Stage, took: Duration) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).set(stage, took);
    }

    pub(crate) fn clear(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Pace::default();
    }

    pub(crate) fn get(&self) -> Pace {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
