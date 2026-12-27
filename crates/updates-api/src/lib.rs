use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
mod request;
mod state;

use std::fmt::Debug;
use std::path::PathBuf;

pub use request::{Asks, Automatic, LARGEST_REQUEST, Request, is_release};
pub use state::{Back, Change, Fault, Kind, Offer, Phase, STATE_FORMAT, State};

pub const REQUEST_FILE: &str = "request.json";
pub const STATE_FILE: &str = "state.json";
pub const AUTOMATIC_FILE: &str = "automatic.json";

const ONE_NIGHT: i64 = 12 * 60 * 60;
const PASSING: [&str; 2] = ["version_changed", "busy"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    pub available: bool,
    pub automatic: bool,
    pub state: State,
}

impl View {
    pub fn by_itself(&self) -> bool {
        self.available && self.state.source
    }

    pub fn changing(&self) -> bool {
        self.state.change.as_ref().is_some_and(|change| !change.phase.ended())
    }

    pub fn tonight(&self, now: i64) -> Option<&Offer> {
        let tried = self
            .failed_by_itself()
            .is_some_and(|change| now.saturating_sub(change.at) < ONE_NIGHT);
        self.state
            .offer
            .as_ref()
            .filter(|offer| self.by_itself() && self.automatic && !offer.failed && !self.changing() && !tried)
    }

    pub fn failed_by_itself(&self) -> Option<&Change> {
        self.state
            .change
            .as_ref()
            .filter(|change| change.automatic && change.phase.ended() && change.phase != Phase::Done)
            .filter(|change| {
                let fault = change.problem.as_ref().map(|fault| fault.code.as_str());
                !fault.is_some_and(|code| PASSING.contains(&code))
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Unavailable,
    VersionChanged,
    Busy,
    NotKept,
}

pub trait Updates: Debug + Clone + Send + Sync + 'static {
    fn open(folder: Option<PathBuf>) -> Self;
    fn view(&self) -> View;
    fn look(&self) -> Result<(), Refusal>;
    fn update(&self, version: &str, automatic: bool) -> Result<View, Refusal>;
    fn go_back(&self, version: &str) -> Result<View, Refusal>;
    fn choose(&self, automatic: bool) -> Result<View, Refusal>;
}

#[cfg(test)]
mod tests {
    use super::*;

    const NIGHT: i64 = 1_700_000_000;

    fn offered(change: Option<Change>) -> View {
        View {
            available: true,
            automatic: true,
            state: State {
                source: true,
                offer: Some(Offer {
                    release: "0.2.0-5-aaaaaaaaaaaa".to_owned(),
                    version: "0.2.0".to_owned(),
                    whats_new: Vec::new(),
                    failed: false,
                }),
                change,
                ..State::default()
            },
        }
    }

    fn change(phase: Phase, automatic: bool) -> Change {
        Change {
            request: None,
            kind: Kind::Update,
            version: "0.2.0".to_owned(),
            phase,
            percent: 0,
            automatic,
            at: 1,
            problem: None,
            returned: 0,
        }
    }

    #[test]
    fn a_new_version_goes_on_at_night_unless_it_failed_or_the_switch_is_off() {
        assert!(offered(None).tonight(NIGHT).is_some());
        assert!(offered(Some(change(Phase::Done, true))).tonight(NIGHT).is_some());
        let mut failed = offered(None);
        failed.state.offer.as_mut().unwrap().failed = true;
        let mut off = offered(None);
        off.automatic = false;
        let mut by_hand = offered(None);
        by_hand.state.source = false;
        let running = offered(Some(change(Phase::Trying, false)));
        for never in [failed, off, by_hand, running, View::default()] {
            assert_eq!(never.tonight(NIGHT), None, "{never:?}");
        }
    }

    #[test]
    fn a_night_that_went_wrong_is_tried_again_the_next_one() {
        let mut full = change(Phase::Refused, true);
        full.at = NIGHT;
        let fault = |code: &str| {
            Some(Fault {
                code: code.to_owned(),
                cause: String::new(),
                needs_person: true,
            })
        };
        full.problem = fault("disk_space");
        let view = offered(Some(full.clone()));
        assert!(view.failed_by_itself().is_some());
        assert_eq!(view.tonight(NIGHT + 600), None);
        assert!(view.tonight(NIGHT + 23 * 60 * 60).is_some());
        full.problem = fault("version_changed");
        let view = offered(Some(full));
        assert_eq!(view.failed_by_itself(), None, "a newer one is there");
        assert!(view.tonight(NIGHT + 600).is_some());
    }

    #[test]
    fn only_a_change_nobody_asked_for_is_told_when_it_fails() {
        for phase in [Phase::WentBack, Phase::Refused] {
            assert!(offered(Some(change(phase, true))).failed_by_itself().is_some());
            assert!(offered(Some(change(phase, false))).failed_by_itself().is_none());
        }
        assert!(offered(Some(change(Phase::Done, true))).failed_by_itself().is_none());
        assert!(offered(Some(change(Phase::Trying, true))).failed_by_itself().is_none());
    }
}
