use std::collections::BTreeMap;

use super::Images;
use crate::progress::Phase;

impl Images {
    pub fn installing(&self) -> BTreeMap<String, Phase> {
        let Self::Managed { updates, .. } = self else {
            return BTreeMap::new();
        };
        let mut phases = updates.installs().phases();
        phases.retain(|program, phase| *phase != Phase::Waiting || updates.installable(program));
        phases
    }

    pub(super) fn finished(&self) -> u64 {
        match self {
            Self::None { .. } => 0,
            Self::Managed { updates, .. } => updates.installs().finished(),
        }
    }

    pub(super) fn withdraw(&self, program: &str) {
        let Self::Managed { updates, .. } = self else {
            return;
        };
        updates.installs().cancel(program);
        if updates.installable(program) {
            self.request(program);
        }
    }
}
