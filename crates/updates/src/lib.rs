use workspace_hack as _;

mod files;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wordperch_updates_api::{Asks, Change, Fault, Kind, Phase, Refusal, Request, State, View};

use crate::files::Files;

const ANSWERS_WITHIN: Duration = Duration::from_secs(60);
const UNANSWERED: &str = "manager_unavailable";
const UNANSWERED_CAUSE: &str = "The part of WordPerch that replaces the server didn't answer. Try again. If it keeps failing, run wordperch doctor on the server's computer.";

#[derive(Debug, Clone)]
pub struct Updates(Option<Arc<Inner>>);

#[derive(Debug)]
struct Inner {
    files: Files,
    asked: Mutex<Option<Asked>>,
}

#[derive(Debug, Clone)]
struct Asked {
    id: String,
    since: Instant,
    change: Change,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}

fn new_id() -> Option<String> {
    let mut random = [0; 16];
    wordperch_crypto::random(&mut random).ok()?;
    Some(wordperch_crypto::tokens::to_hex(&random))
}

fn waiting(request: &Request, version: &str) -> Option<Asked> {
    let kind = match request.asks {
        Asks::Look => return None,
        Asks::Update => Kind::Update,
        Asks::Back => Kind::Back,
    };
    Some(Asked {
        id: request.id.clone(),
        since: Instant::now(),
        change: Change {
            request: Some(request.id.clone()),
            kind,
            version: version.to_owned(),
            phase: Phase::Asked,
            percent: 0,
            automatic: request.automatic,
            at: now(),
            problem: None,
            returned: 0,
        },
    })
}

fn heard(state: &State, id: &str) -> bool {
    let change = state.change.as_ref();
    change.is_some_and(|change| change.request.as_deref() == Some(id))
}

fn version_of<'a>(state: &'a State, release: &'a str) -> &'a str {
    let offered = state.offer.as_ref().map(|offer| (&offer.release, &offer.version));
    let earlier = state.back.as_ref().map(|back| (&back.release, &back.version));
    [offered, earlier]
        .into_iter()
        .flatten()
        .find(|(name, _)| *name == release)
        .map_or(release, |(_, version)| version)
}

impl Inner {
    fn asked(&self) -> MutexGuard<'_, Option<Asked>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> State {
        let mut state = self.files.state();
        let mut asked = self.asked();
        if asked.as_ref().is_some_and(|asked| heard(&state, &asked.id)) {
            *asked = None;
        }
        if let Some(asked) = asked.as_mut() {
            if !asked.change.phase.ended() && asked.since.elapsed() >= ANSWERS_WITHIN {
                self.files.take_back();
                asked.change.phase = Phase::Refused;
                asked.change.at = now();
                asked.change.problem = Some(Fault {
                    code: UNANSWERED.to_owned(),
                    cause: UNANSWERED_CAUSE.to_owned(),
                    needs_person: false,
                });
            }
            state.change = Some(asked.change.clone());
        }
        state
    }

    fn view(&self) -> View {
        View {
            available: true,
            automatic: self.files.automatic(),
            state: self.state(),
        }
    }

    fn ask(&self, asks: Asks, release: Option<String>, automatic: bool) -> Result<Request, Refusal> {
        let id = new_id().ok_or(Refusal::NotKept)?;
        let request = Request::new(id, asks, release, automatic);
        self.files.ask(&request).map_err(|error| {
            tracing::warn!(%error, "a request to the server's manager could not be left for it");
            Refusal::NotKept
        })?;
        Ok(request)
    }

    fn change(&self, asks: Asks, release: String, version: &str, automatic: bool) -> Result<View, Refusal> {
        let mut asked = self.asked();
        if asked.as_ref().is_some_and(|asked| !asked.change.phase.ended()) {
            return Err(Refusal::Busy);
        }
        let request = self.ask(asks, Some(release), automatic)?;
        *asked = waiting(&request, version);
        drop(asked);
        Ok(self.view())
    }
}

impl wordperch_updates_api::Updates for Updates {
    fn open(folder: Option<PathBuf>) -> Self {
        Self(folder.map(|folder| {
            let files = Files::at(folder);
            let left = files.waiting().and_then(|request| {
                let state = files.state();
                let release = request.release.clone().unwrap_or_default();
                waiting(&request, version_of(&state, &release))
            });
            Arc::new(Inner {
                files,
                asked: Mutex::new(left),
            })
        }))
    }

    fn view(&self) -> View {
        self.0.as_ref().map_or_else(View::default, |inner| inner.view())
    }

    fn look(&self) -> Result<(), Refusal> {
        let inner = self.0.as_ref().ok_or(Refusal::Unavailable)?;
        if inner.view().changing() || inner.files.waiting().is_some() {
            return Ok(());
        }
        inner.ask(Asks::Look, None, false).map(drop)
    }

    fn update(&self, version: &str, automatic: bool) -> Result<View, Refusal> {
        let inner = self.0.as_ref().ok_or(Refusal::Unavailable)?;
        let view = inner.view();
        if view.changing() {
            return Err(Refusal::Busy);
        }
        let offer = view.state.offer.filter(|offer| offer.version == version);
        let offer = offer.ok_or(Refusal::VersionChanged)?;
        inner.change(Asks::Update, offer.release, version, automatic)
    }

    fn go_back(&self, version: &str) -> Result<View, Refusal> {
        let inner = self.0.as_ref().ok_or(Refusal::Unavailable)?;
        let view = inner.view();
        if view.changing() {
            return Err(Refusal::Busy);
        }
        let back = view.state.back.filter(|back| back.version == version);
        let back = back.ok_or(Refusal::VersionChanged)?;
        inner.change(Asks::Back, back.release, version, false)
    }

    fn choose(&self, automatic: bool) -> Result<View, Refusal> {
        let inner = self.0.as_ref().ok_or(Refusal::Unavailable)?;
        inner.files.choose(automatic).map_err(|error| {
            tracing::warn!(%error, "the choice about updates at night could not be saved");
            Refusal::NotKept
        })?;
        Ok(inner.view())
    }
}

#[cfg(test)]
mod tests {
    use wordperch_updates_api::{REQUEST_FILE, STATE_FILE, Updates as _};

    use super::*;

    const STATE: &str = r#"{"format":1,"source":true,
        "offer":{"release":"0.2.0-5-aaaaaaaaaaaa","version":"0.2.0","whatsNew":[],"failed":false},
        "back":{"release":"0.1.0-3-bbbbbbbbbbbb","version":"0.1.0","since":5,"keepsWriting":true}}"#;

    fn server() -> (tempfile::TempDir, Updates) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(STATE_FILE), STATE).unwrap();
        let updates = Updates::open(Some(folder.path().to_owned()));
        (folder, updates)
    }

    #[test]
    fn a_request_waits_until_the_manager_says_something_about_it() {
        let (folder, updates) = server();
        let asked = updates.go_back("0.1.0").unwrap().state.change.unwrap();
        assert_eq!((asked.kind, asked.phase), (Kind::Back, Phase::Asked));
        let id = asked.request.unwrap();
        std::fs::remove_file(folder.path().join(REQUEST_FILE)).unwrap();
        assert!(updates.view().changing(), "taken, and nothing is said yet");
        let said = format!(
            r#"{{"format":1,"source":true,"change":{{"request":"{id}","kind":"back","version":"0.1.0","phase":"restarting","percent":75,"automatic":false,"at":9,"problem":null}}}}"#
        );
        std::fs::write(folder.path().join(STATE_FILE), said).unwrap();
        assert_eq!(updates.view().state.change.unwrap().phase, Phase::Restarting);
    }

    #[test]
    fn a_request_left_before_a_restart_is_still_shown() {
        let (folder, updates) = server();
        updates.update("0.2.0", true).unwrap();
        let again = Updates::open(Some(folder.path().to_owned()))
            .view()
            .state
            .change
            .unwrap();
        assert_eq!(
            (again.version.as_str(), again.automatic, again.phase),
            ("0.2.0", true, Phase::Asked)
        );
    }

    #[test]
    fn a_request_nobody_answers_is_taken_back_and_can_be_made_again() {
        let (folder, updates) = server();
        updates.update("0.2.0", false).unwrap();
        let inner = updates.0.as_ref().unwrap();
        inner.asked().as_mut().unwrap().since = Instant::now().checked_sub(ANSWERS_WITHIN).unwrap();
        let change = updates.view().state.change.unwrap();
        assert_eq!(change.phase, Phase::Refused);
        assert_eq!(change.problem.unwrap().code, UNANSWERED);
        assert!(!folder.path().join(REQUEST_FILE).exists());
        assert!(updates.update("0.2.0", false).is_ok());
    }

    #[test]
    fn a_look_never_takes_the_place_of_a_change() {
        let (folder, updates) = server();
        updates.update("0.2.0", false).unwrap();
        updates.look().unwrap();
        let text = std::fs::read(folder.path().join(REQUEST_FILE)).unwrap();
        assert_eq!(Request::read(&text).unwrap().asks, Asks::Update);
    }

    #[test]
    fn a_damaged_choice_keeps_updates_at_night_off() {
        let (folder, updates) = server();
        std::fs::write(folder.path().join(wordperch_updates_api::AUTOMATIC_FILE), "{").unwrap();
        assert!(!updates.view().automatic);
    }
}
