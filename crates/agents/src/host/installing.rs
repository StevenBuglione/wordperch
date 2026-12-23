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

    pub fn installable(&self, program: &str) -> bool {
        match self {
            Self::None { .. } => false,
            Self::Managed { updates, .. } => updates.installable(program),
        }
    }

    pub fn cancel(&self, program: &str) {
        if let Self::Managed { updates, .. } = self {
            updates.installs().cancel(program);
        }
    }

    pub async fn update_idle(&self, program: &str) -> bool {
        match self {
            Self::None { .. } | Self::Managed { schedule: "manual", .. } => false,
            Self::Managed { updates, .. } => updates.update_idle(program).await,
        }
    }

    pub async fn forget(&self, program: &str) -> Result<(), crate::Error> {
        match self {
            Self::None { .. } => Ok(()),
            Self::Managed { updates, .. } => updates.forget(program).await,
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
