use std::path::Path;

pub const KIND: &str = "backup";
pub const SUBJECT: &str = "server";
pub const TITLE: &str = "Back up the server";
pub const NIGHTLY_SUBJECT: &str = "nightly";
pub const NIGHTLY_TITLE: &str = "Nightly backup";
pub const NIGHTLY_REST: i64 = 6 * 3_600;

const NIGHTLIES: usize = 7;
const WEEKS: usize = 4;
const BEFORE_RESTORES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Failed(&'static str),
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Manual,
    Nightly,
    BeforeRestore,
}

impl Origin {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Nightly => "nightly",
            Self::BeforeRestore => "before-restore",
        }
    }

    pub fn of_subject(subject: &str) -> Self {
        if subject == NIGHTLY_SUBJECT {
            Self::Nightly
        } else {
            Self::Manual
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    pub directory: &'a Path,
    pub assets: &'a Path,
    pub origin: Origin,
    pub keep: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub origin: Origin,
    pub at: i64,
    pub bytes: u64,
}

pub fn surplus(saved: &[Saved]) -> Vec<String> {
    let of = |origin: Origin| saved.iter().filter(move |found| found.origin == origin);
    let mut weeks = Vec::new();
    let mut surplus = Vec::new();
    for old in of(Origin::Nightly).skip(NIGHTLIES) {
        let week = (old.at.div_euclid(86_400) + 3).div_euclid(7);
        if weeks.len() < WEEKS && !weeks.contains(&week) {
            weeks.push(week);
        } else {
            surplus.push(old.name.clone());
        }
    }
    surplus.extend(
        of(Origin::BeforeRestore)
            .skip(BEFORE_RESTORES)
            .map(|old| old.name.clone()),
    );
    surplus
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub now: i64,
    pub hour: i64,
    pub up: i64,
}

pub const RESTORE_BACKUP_FAILED: &str = "restore_backup_failed";
pub const RESTORE_NO_SPACE: &str = "restore_no_space";

pub fn restore_advice(reason: &str) -> &'static str {
    match reason {
        "backup_newer" => {
            "This backup was made by a newer WordPerch than this server runs. Update the server, then try again."
        }
        "backup_damaged" => "This backup is damaged, so it wasn't used. Choose another one.",
        "backup_not_upgraded" => {
            "This backup couldn't be brought up to date for this version of WordPerch. Choose another one."
        }
        RESTORE_NO_SPACE => {
            "There isn't enough free space on the server. Free some space, or delete a backup you no longer need, then try again."
        }
        RESTORE_BACKUP_FAILED => {
            "The server couldn't back up what you have now, so it stopped there. Check the server's disk, then try again."
        }
        "restore_write_failed" => {
            "The server couldn't write to its data folder. Check the server's disk, then try again."
        }
        "restore_not_started" => {
            "The server couldn't start with this backup, so it went back to what you had. Choose another one."
        }
        "restore_interrupted" => "The server stopped while it was getting the backup ready. Try again.",
        _ => "Something went wrong. Try again, and check the server's log if it happens again.",
    }
}
