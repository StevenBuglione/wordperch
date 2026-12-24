use workspace_hack as _;

mod files;
mod link;
pub mod visitors;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::{Notify, watch};
use wordperch_address_api::program::Report;
use wordperch_address_api::{Addresses, Kept, Phase, Place, Reach, Refusal, Status, Trouble};

use crate::files::Files;

pub(crate) type State = BTreeMap<String, String>;

const COMES_BACK_WITHIN: Duration = Duration::from_secs(45);
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
const NAME_LETTERS: usize = 6;

#[derive(Debug, Clone)]
pub struct Address(Option<Arc<Inner>>);

#[derive(Debug)]
struct Inner {
    files: Files,
    own: Option<String>,
    began_with: Option<String>,
    live: Mutex<Live>,
    changed: watch::Sender<u64>,
    moved: Notify,
}

#[derive(Debug)]
struct Live {
    kept: Kept,
    report: Option<Report>,
    percent: u8,
    connection: u64,
    connected: bool,
    quiet_since: Instant,
    trouble_since: Option<i64>,
}

impl Live {
    fn starts_over(&mut self) {
        self.report = None;
        self.percent = 0;
        self.quiet_since = Instant::now();
        self.trouble_since = None;
    }
}

fn seconds(span: Duration) -> i64 {
    i64::try_from(span.as_secs()).unwrap_or(i64::MAX)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, seconds)
}

fn new_name() -> Option<String> {
    let mut picked = [0; NAME_LETTERS];
    wordperch_crypto::random(&mut picked).ok()?;
    let mut name = "shelf-".to_owned();
    for byte in picked {
        let letter = LETTERS.get(usize::from(byte) % LETTERS.len())?;
        name.write_char(char::from(*letter)).ok()?;
    }
    Some(name)
}

impl Inner {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell_program(&self) {
        self.changed.send_modify(|count| *count = count.wrapping_add(1));
    }

    fn status(&self) -> Status {
        let live = self.live();
        let mut status = Status {
            available: true,
            own_address: self.own.clone(),
            reach: live.kept.reach,
            origin: live.kept.in_use().map(str::to_owned),
            percent: live.percent,
            ..Status::default()
        };
        if live.kept.reach.is_none() || self.own.is_some() {
            status.reach = None;
            status.origin = None;
            return status;
        }
        let gone = !live.connected && live.quiet_since.elapsed() > COMES_BACK_WITHIN;
        match &live.report {
            _ if gone => {
                status.phase = Phase::Trouble;
                status.trouble = Some(Trouble::ProgramStopped);
                status.trouble_since = Some(now().saturating_sub(seconds(live.quiet_since.elapsed())));
            }
            Some(report) if live.connected => {
                status.phase = report.phase;
                status.link.clone_from(&report.link);
                status.trouble = report.trouble;
                status.trouble_since = live.trouble_since;
                status.signed_in_until = report.signed_in_until;
            }
            _ => status.phase = Phase::Starting,
        }
        status.percent = status.phase.percent().unwrap_or(live.percent);
        status
    }

    fn turn(&self, reach: Option<Reach>) -> Result<(), Refusal> {
        if self.own.is_some() && reach.is_some() {
            return Err(Refusal::AddressExists);
        }
        let mut live = self.live();
        if live.kept.reach == reach {
            live.report = None;
            live.trouble_since = None;
            drop(live);
            self.tell_program();
            return Ok(());
        }
        let name = match live.kept.name.clone() {
            Some(name) => name,
            None => new_name().ok_or(Refusal::NotKept)?,
        };
        let kept = Kept {
            reach,
            name: Some(name),
            origin: live.kept.origin.clone().filter(|_| reach.is_some()),
        };
        self.files.keep(&kept).map_err(|error| {
            tracing::warn!(%error, "the choice of address could not be saved");
            Refusal::NotKept
        })?;
        if reach.is_none()
            && let Err(error) = self.files.forget_state()
        {
            tracing::warn!(%error, "the kept Tailscale sign-in could not be deleted");
        }
        let moves = kept.in_use() != self.began_with.as_deref() && reach.is_none();
        live.kept = kept;
        live.starts_over();
        drop(live);
        self.tell_program();
        if moves {
            self.moved.notify_one();
        }
        Ok(())
    }

    fn hears(&self, report: Report) {
        let mut live = self.live();
        if live.kept.reach.is_none() {
            return;
        }
        live.percent = report.phase.percent().unwrap_or(live.percent);
        let origin = report.origin.clone().filter(|_| report.phase == Phase::Ready);
        live.trouble_since = report.trouble.map(|_| live.trouble_since.unwrap_or_else(now));
        live.report = Some(report);
        let Some(origin) = origin.filter(|origin| live.kept.origin.as_ref() != Some(origin)) else {
            return;
        };
        let kept = Kept {
            origin: Some(origin),
            ..live.kept.clone()
        };
        if let Err(error) = self.files.keep(&kept) {
            tracing::warn!(%error, "the new address could not be saved");
            if let Some(report) = &mut live.report {
                report.phase = Phase::Trouble;
                report.trouble = Some(Trouble::NotKept);
                live.trouble_since = Some(now());
            }
            return;
        }
        let moves = kept.origin != self.began_with;
        live.kept = kept;
        if moves {
            self.moved.notify_one();
        }
    }
}

impl Address {
    fn whole(&self) -> Status {
        self.0.as_ref().map_or_else(Status::default, |inner| inner.status())
    }
}

impl Addresses for Address {
    fn open(place: Option<Place>) -> Self {
        Self(place.map(|place| {
            let files = Files::at(place.folder, place.key_file);
            let kept = files.kept();
            Arc::new(Inner {
                began_with: kept.in_use().filter(|_| place.own_address.is_none()).map(str::to_owned),
                own: place.own_address,
                live: Mutex::new(Live {
                    kept,
                    report: None,
                    percent: 0,
                    connection: 0,
                    connected: false,
                    quiet_since: Instant::now(),
                    trouble_since: None,
                }),
                files,
                changed: watch::Sender::new(0),
                moved: Notify::new(),
            })
        }))
    }

    fn status(&self) -> Status {
        self.whole()
    }

    fn turn(&self, reach: Option<Reach>) -> Result<Status, Refusal> {
        self.0.as_ref().ok_or(Refusal::Unavailable)?.turn(reach)?;
        Ok(self.whole())
    }

    async fn serve(&self, address_changed: impl Fn() + Send + Sync + 'static) {
        if let Some(inner) = &self.0 {
            link::serve(Arc::clone(inner), address_changed).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_nothing_about_what_runs_there() {
        let name = new_name().unwrap();
        assert!(name.starts_with("shelf-") && name.len() == 12, "{name}");
        assert!(!name.contains("wordperch"));
        assert_ne!(name, new_name().unwrap());
    }
}
