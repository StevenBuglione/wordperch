use serde::{Deserialize, Serialize};
use wordperch_plugin::folders::{self, Folder, FolderFailure, Problem, Progress};
use wordperch_plugin::{clock, storage};

use crate::held::{self, Changes, FILES, GONE, Held, TOUCHED, WAITING};
use crate::{containers, reading, walking};

const LOOK_FOR_SECONDS: i64 = 15;
const WALK_AGAIN_AFTER_SECONDS: i64 = 50;
const FOLDER: &str = "folder/";
const STALE: &str = "playlists";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Status {
    walked_at: i64,
    asked_at: i64,
    pub(crate) ready: u32,
    pub(crate) unreadable: u32,
    pub(crate) waiting: u32,
}

#[derive(Debug)]
pub(crate) enum Stopped {
    Folder(Problem),
    Everything(String),
}

impl From<String> for Stopped {
    fn from(reason: String) -> Self {
        Self::Everything(reason)
    }
}

impl From<FolderFailure> for Stopped {
    fn from(failure: FolderFailure) -> Self {
        Self::Folder(match failure {
            FolderFailure::TooLarge => Problem::TooLarge,
            FolderFailure::ReaderUnavailable => Problem::ReaderUnavailable,
            FolderFailure::Unavailable
            | FolderFailure::NotFound
            | FolderFailure::Changed
            | FolderFailure::Refused(_) => Problem::Unavailable,
        })
    }
}

#[derive(Debug)]
pub(crate) struct Looking {
    pub(crate) id: String,
    pub(crate) status: Status,
    problem: Option<Problem>,
}

impl Looking {
    fn new(folder: &Folder) -> Self {
        let saved = storage::get(&format!("{FOLDER}{}", folder.id));
        let status = saved.and_then(|saved| serde_json::from_str(&saved).ok());
        Self {
            id: folder.id.clone(),
            status: status.unwrap_or_default(),
            problem: None,
        }
    }

    fn due(&self, folder: &Folder, now: i64) -> bool {
        let since = now.saturating_sub(self.status.walked_at);
        self.status.asked_at != folder.asked_at || !(0..WALK_AGAIN_AFTER_SECONDS).contains(&since)
    }

    pub(crate) fn told(&self, left: bool) {
        folders::report(
            &self.id,
            Progress {
                ready: self.status.ready,
                waiting: self.status.waiting.max(u32::from(left)),
                unreadable: self.status.unreadable,
                problem: self.problem,
            },
        );
    }

    fn keep(&self) -> Result<(), String> {
        let saved = serde_json::to_string(&self.status).map_err(|error| error.to_string())?;
        storage::put(&format!("{FOLDER}{}", self.id), &saved)
    }

    fn after<T>(&mut self, result: Result<T, Stopped>) -> Result<Option<T>, String> {
        match result {
            Ok(done) => Ok(Some(done)),
            Err(Stopped::Folder(problem)) => {
                self.problem = Some(problem);
                Ok(None)
            }
            Err(Stopped::Everything(reason)) => {
                self.problem = Some(Problem::TooLarge);
                self.told(false);
                Err(reason)
            }
        }
    }
}

fn forget(folder: &str) -> Result<(), String> {
    let mut changes = Changes::default();
    for held in held::every(FILES, &format!("{folder}/")).filter_map(Held::read) {
        changes.add(walking::without(&held))?;
    }
    let prefix = format!("{folder}/");
    changes.add([WAITING, GONE].map(|list| wordperch_plugin::records::clear(list, &prefix)))?;
    changes.write()?;
    storage::delete(&format!("{FOLDER}{folder}"));
    storage::put(STALE, "yes")
}

fn walk(folder: &Folder, now: i64) -> Result<Looking, String> {
    let mut looking = Looking::new(folder);
    if !looking.due(folder, now) {
        return Ok(looking);
    }
    let walked = walking::walk(&folder.id);
    if let Some((status, changed)) = looking.after(walked)? {
        looking.status = Status {
            walked_at: now,
            asked_at: folder.asked_at,
            ..status
        };
        if changed {
            storage::put(STALE, "yes")?;
        }
        looking.keep()?;
    }
    Ok(looking)
}

fn read(looking: &mut Looking, until: i64) -> Result<(), String> {
    let mut told_at = 0;
    while looking.problem.is_none() && clock::now_seconds() < until {
        let some = reading::some(looking, until);
        if looking.after(some)? != Some(true) {
            break;
        }
        if told_at == 0 {
            storage::put(STALE, "yes")?;
        }
        let now = clock::now_seconds();
        if now != told_at {
            told_at = now;
            looking.told(true);
        }
    }
    if held::any(WAITING, &format!("{}/", looking.id)).is_none() {
        looking.status.waiting = 0;
    }
    looking.keep()
}

pub(crate) fn look() -> Result<(), String> {
    let now = clock::now_seconds();
    let until = now.saturating_add(LOOK_FOR_SECONDS);
    let chosen = folders::chosen();
    for key in storage::keys(FOLDER) {
        let id = key.strip_prefix(FOLDER).unwrap_or(&key);
        if !chosen.iter().any(|folder| folder.id == id) {
            forget(id)?;
        }
    }
    let mut looking = Vec::new();
    for folder in &chosen {
        looking.push(walk(folder, now)?);
    }
    for one in &mut looking {
        read(one, until)?;
    }
    if looking.iter().all(|one| one.status.waiting == 0) && storage::get(STALE).is_some() {
        containers::touch_playlists()?;
        storage::delete(STALE);
    }
    containers::settle(until)?;
    let left = held::any(TOUCHED, "").is_some();
    for one in &looking {
        one.told(left);
    }
    Ok(())
}
