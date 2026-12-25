use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use wordperch_address_api::program::{Said, Told};
use wordperch_address_api::{KEPT_FILE, Kept, Phase, Reach, Status, Trouble, WANTED_FILE};
use wordperch_manager::{ADDRESS_SERVICE, Host as _, SERVICE};
use wordperch_manager_api::Service;

use super::{Computer, Home};

pub(crate) const ORIGIN: &str = "https://shelf-k4mq7z.tail1234.ts.net";
pub(crate) const SIGN_IN: &str = "https://login.tailscale.com/a/1b2c3d";
const APPROVE: &str = "https://login.tailscale.com/f/serve?node=n1";
const APPROVE_PUBLIC: &str = "https://login.tailscale.com/f/funnel?node=n1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    Is(Phase),
    Fails(Trouble),
}

#[derive(Debug, Default)]
pub(crate) struct Tailnet {
    pub(crate) offered: bool,
    status: Status,
    turns: Vec<Option<Reach>>,
    plans: BTreeMap<u32, Next>,
}

impl Tailnet {
    fn becomes(&mut self, next: Next) {
        let (phase, trouble) = match next {
            Next::Is(phase) => (phase, None),
            Next::Fails(trouble) => (Phase::Trouble, Some(trouble)),
        };
        self.status.phase = phase;
        self.status.trouble = trouble;
        self.status.link = match phase {
            Phase::SignIn => Some(SIGN_IN.to_owned()),
            Phase::Approve => Some(APPROVE.to_owned()),
            Phase::ApprovePublic => Some(APPROVE_PUBLIC.to_owned()),
            Phase::Off | Phase::Starting | Phase::Certificate | Phase::Checking | Phase::Ready | Phase::Trouble => None,
        };
        if phase == Phase::Ready {
            self.status.origin = Some(ORIGIN.to_owned());
        }
    }

    fn keep(&self, folder: &Path) {
        fs::create_dir_all(folder).unwrap();
        let kept = Kept {
            reach: self.status.reach,
            name: Some("shelf-k4mq7z".to_owned()),
            origin: self.status.origin.clone(),
        };
        fs::write(folder.join(KEPT_FILE), serde_json::to_vec(&kept).unwrap()).unwrap();
        if kept.reach.is_some() {
            fs::write(folder.join(WANTED_FILE), "").unwrap();
        } else {
            drop(fs::remove_file(folder.join(WANTED_FILE)));
        }
    }
}

impl Computer {
    fn address_folder(&self) -> std::path::PathBuf {
        self.home.join("wordperch/address")
    }

    pub(crate) fn tailnet_moves(&self, looks: u32) {
        let mut state = self.inner();
        let Some(next) = state.tailnet.plans.remove(&looks) else {
            return;
        };
        state.tailnet.becomes(next);
        state.tailnet.keep(&self.address_folder());
    }

    pub(crate) fn hears(&self, folder: &Path, said: &Said) -> io::Result<Told> {
        assert_eq!(folder, self.address_folder());
        if self.state(SERVICE) != Service::Running {
            return Err(io::ErrorKind::ConnectionRefused.into());
        }
        let mut state = self.inner();
        if let Said::Turn { reach } = said {
            let tailnet = &mut state.tailnet;
            tailnet.turns.push(*reach);
            if tailnet.status.reach != *reach && reach.is_none() {
                tailnet.status.origin = None;
            }
            tailnet.status.reach = *reach;
            tailnet.becomes(Next::Is(if reach.is_some() { Phase::Starting } else { Phase::Off }));
            tailnet.keep(folder);
            if reach.is_none() {
                state.units.insert(ADDRESS_SERVICE.to_owned(), Service::Stopped);
            }
        }
        Ok(Told::Status(state.tailnet.status.clone()))
    }
}

impl Home {
    pub(crate) fn with_tailscale() -> Self {
        let home = Self::new();
        home.computer.inner().tailnet.offered = true;
        home
    }

    pub(crate) fn tailscale(&self, plans: &[(u32, Next)]) {
        let mut state = self.computer.inner();
        let now = state.visit.looks();
        state.tailnet.plans = plans.iter().map(|(after, next)| (now + after, *next)).collect();
    }

    pub(crate) fn sign_in_ends(&self, at: i64) {
        self.computer.inner().tailnet.status.signed_in_until = Some(at);
    }

    pub(crate) fn turns(&self) -> Vec<Option<Reach>> {
        self.computer.inner().tailnet.turns.clone()
    }

    pub(crate) fn holds_address(&self) -> bool {
        self.computer.state(ADDRESS_SERVICE) == Service::Running
    }

    pub(crate) fn pauses(&self) {
        self.computer.time_passes();
    }

    pub(crate) fn holder_dies(&self) {
        self.computer.set(ADDRESS_SERVICE, Service::Failed);
        self.computer
            .inner()
            .tailnet
            .becomes(Next::Fails(Trouble::ProgramStopped));
    }
}
