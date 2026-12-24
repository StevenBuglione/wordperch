use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

use wordperch_backup_storage_api::Status;
use wordperch_jobs_api::alerts::{AlertKind, Finding, Round};
use wordperch_manager_api::{Code, Problem};

const FULL: i64 = 90;
const EMPTIER: i64 = 88;
const STALE_BACKUP: i64 = 3 * 86_400;
const LATE_COPY: i64 = 86_400;
const GONE_COPY: i64 = 7 * 86_400;
const SILENT_FOR: i64 = 15 * 60;
const SILENT_TIMES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reached {
    Answers,
    Silent,
    Unknown,
}

impl Reached {
    pub(super) const fn when(answers: bool) -> Self {
        if answers { Self::Answers } else { Self::Silent }
    }
}

#[derive(Debug, Clone, Copy)]
enum Heard {
    Answers,
    Silent { first: i64, times: u32, last: i64 },
}

#[derive(Debug, Default)]
pub(super) struct Reaches {
    begun: Option<Instant>,
    heard: HashMap<String, Heard>,
}

impl Reaches {
    pub(super) fn begin(&mut self, rest: Duration) -> bool {
        let rested = self.begun.is_none_or(|at| at.elapsed() >= rest);
        if rested {
            self.begun = Some(Instant::now());
        }
        rested
    }

    pub(super) fn heard(&mut self, library: &str, reached: Reached, now: i64) {
        let heard = match (reached, self.heard.get(library)) {
            (Reached::Unknown, _) => return,
            (Reached::Answers, _) => Heard::Answers,
            (Reached::Silent, Some(Heard::Silent { first, times, .. })) => Heard::Silent {
                first: *first,
                times: times.saturating_add(1),
                last: now,
            },
            (Reached::Silent, Some(Heard::Answers) | None) => Heard::Silent {
                first: now,
                times: 1,
                last: now,
            },
        };
        self.heard.insert(library.to_owned(), heard);
    }

    fn silent_since(&self, library: &str) -> Silence {
        match self.heard.get(library) {
            Some(Heard::Answers) => Silence::No,
            Some(Heard::Silent { first, times, last }) if *times >= SILENT_TIMES && last - first >= SILENT_FOR => {
                Silence::Since(*first)
            }
            Some(Heard::Silent { .. }) | None => Silence::Perhaps,
        }
    }
}

enum Silence {
    No,
    Perhaps,
    Since(i64),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Facts {
    pub(super) now: i64,
    pub(super) nightly: bool,
    pub(super) running_for: i64,
    pub(super) failed: Option<i64>,
    pub(super) newest: Option<i64>,
    pub(super) copies: Option<Status>,
    pub(super) full: Option<i64>,
    pub(super) shelves: Vec<(String, String)>,
    pub(super) approvals: Vec<(String, String)>,
    pub(super) broken: Vec<(String, String)>,
    pub(super) newer: Option<String>,
    pub(super) went_wrong: Option<(String, i64)>,
    pub(super) address: wordperch_address_api::Status,
}

impl Facts {
    pub(super) fn round(self, reaches: &Reaches) -> Round {
        let mut round = Round::default();
        let mut find = |kind, subject: String, name: String, since| {
            round.found.push(Finding {
                kind,
                subject,
                name,
                since,
            });
        };
        if let Some((kind, since)) = self.backups() {
            find(kind, String::new(), String::new(), since);
        }
        for (kind, since) in self.copies.iter().flat_map(|status| copies(status, self.now)) {
            find(kind, String::new(), String::new(), since);
        }
        if let Some(full) = self.full.filter(|full| *full >= FULL) {
            find(AlertKind::DiskFull, String::new(), format!("{full}%"), self.now);
        }
        for (id, name) in self.approvals {
            find(AlertKind::ApprovalWaiting, id, name, self.now);
        }
        for (id, name) in self.broken {
            find(AlertKind::PluginFailed, id, name, self.now);
        }
        if let Some(version) = self.newer {
            find(AlertKind::ServerUpdate, version.clone(), version, self.now);
        }
        if let Some((version, since)) = self.went_wrong {
            find(AlertKind::UpdateFailed, version.clone(), version, since);
        }
        if let Some((trouble, since)) = self.address.lasting_trouble(self.now) {
            find(
                AlertKind::AddressTrouble,
                String::new(),
                Code::from(trouble).name(),
                since,
            );
        }
        if let Some((until, days)) = self.address.ending(self.now) {
            find(AlertKind::SignInEnds, until.to_string(), days.to_string(), self.now);
        }
        if self.full.is_none_or(|full| (EMPTIER..FULL).contains(&full)) {
            round.unsure.push((AlertKind::DiskFull, String::new()));
        }
        for (id, name) in self.shelves {
            match reaches.silent_since(&id) {
                Silence::No => {}
                Silence::Perhaps => round.unsure.push((AlertKind::LibrarySilent, id)),
                Silence::Since(since) => round.found.push(Finding {
                    kind: AlertKind::LibrarySilent,
                    subject: id,
                    name,
                    since,
                }),
            }
        }
        round
    }

    fn backups(&self) -> Option<(AlertKind, i64)> {
        let failed = self
            .failed
            .filter(|failed| self.newest.is_none_or(|newest| newest < *failed));
        if let Some(failed) = failed {
            return Some((AlertKind::BackupFailed, failed));
        }
        let last = self.newest.unwrap_or(self.now - self.running_for);
        (self.nightly && self.now - last > STALE_BACKUP).then_some((AlertKind::BackupMissing, last))
    }
}

fn copies(status: &Status, now: i64) -> impl Iterator<Item = (AlertKind, i64)> {
    let failed = status
        .trouble
        .filter(|trouble| trouble.problem.needs_the_owner() || now - trouble.since > LATE_COPY)
        .map(|trouble| (AlertKind::CopyFailed, trouble.since));
    let gone = status
        .gone_at
        .filter(|gone| now - gone < GONE_COPY)
        .map(|gone| (AlertKind::CopyGone, gone));
    failed.into_iter().chain(gone)
}

pub(super) fn age(state: &Path, started: Instant, now: i64) -> i64 {
    let up = i64::try_from(started.elapsed().as_secs()).unwrap_or(i64::MAX);
    let made = std::fs::metadata(state)
        .and_then(|folder| folder.created())
        .ok()
        .and_then(|made| made.duration_since(UNIX_EPOCH).ok())
        .and_then(|made| i64::try_from(made.as_secs()).ok());
    made.map_or(up, |made| (now - made).max(up))
}

pub(super) fn problem(found: &Finding) -> Problem {
    let name = &found.name;
    let (code, message) = match found.kind {
        AlertKind::BackupFailed => (Code::BackupFailed, "The last backup didn't finish".to_owned()),
        AlertKind::BackupMissing => (
            Code::BackupMissing,
            "The server hasn't been backed up for three days".to_owned(),
        ),
        AlertKind::CopyFailed => (Code::CopyFailed, "Backups aren't being copied".to_owned()),
        AlertKind::CopyGone => (Code::CopyGone, "A backup copy is gone from your storage".to_owned()),
        AlertKind::DiskFull => (Code::DiskFull, format!("The server's disk is {name} full")),
        AlertKind::LibrarySilent => (Code::LibrarySilent, format!("{name} isn't answering")),
        AlertKind::ApprovalWaiting => (Code::ApprovalWaiting, format!("{name} is waiting for your approval")),
        AlertKind::PluginFailed => (Code::PluginFailed, format!("{name} doesn't work")),
        AlertKind::ServerUpdate => (Code::ServerUpdate, format!("WordPerch {name} is available")),
        AlertKind::UpdateFailed => (
            Code::UpdateFailed,
            format!("The update to WordPerch {name} didn't work"),
        ),
        AlertKind::AddressTrouble => (
            Code::parse(name).unwrap_or(Code::AddressMakerStopped),
            "The server can't be reached away from home".to_owned(),
        ),
        AlertKind::SignInEnds => (
            Code::TailscaleSignInEnds,
            match name.as_str() {
                "0" => "The Tailscale sign-in ends within a day".to_owned(),
                "1" => "The Tailscale sign-in ends in a day".to_owned(),
                days => format!("The Tailscale sign-in ends in {days} days"),
            },
        ),
    };
    Problem::new(code, message)
}

#[cfg(test)]
mod tests {
    use wordperch_backup_storage_api::{Problem as Refusal, Trouble};

    use super::*;

    const NOW: i64 = 1_797_538_503;
    const DAY: i64 = 86_400;

    fn healthy() -> Facts {
        Facts {
            now: NOW,
            nightly: true,
            running_for: 30 * DAY,
            newest: Some(NOW - DAY),
            full: Some(50),
            ..Facts::default()
        }
    }

    fn kinds(facts: Facts) -> Vec<(AlertKind, i64)> {
        let round = facts.round(&Reaches::default());
        round.found.iter().map(|found| (found.kind, found.since)).collect()
    }

    #[test]
    fn a_healthy_server_needs_nothing() {
        assert_eq!(kinds(healthy()), []);
    }

    #[test]
    fn a_failed_backup_is_told_until_a_newer_one_is_there() {
        let failed = |newest| Facts {
            failed: Some(NOW - 60),
            newest,
            ..healthy()
        };
        for newest in [None, Some(NOW - 9 * DAY)] {
            assert_eq!(kinds(failed(newest)), [(AlertKind::BackupFailed, NOW - 60)]);
        }
        assert_eq!(kinds(failed(Some(NOW - 30))), []);
    }

    #[test]
    fn a_copy_that_fails_is_told_at_once_only_when_the_owner_must_act() {
        let trouble = |problem, since| Facts {
            copies: Some(Status {
                address: "https://storage.example".to_owned(),
                bucket: "bucket".to_owned(),
                region: "synthetic-1".to_owned(),
                key_id: "SYNTHETIC".to_owned(),
                on: true,
                unconfirmed: false,
                last: None,
                gone_at: Some(NOW - 6 * DAY),
                trouble: Some(Trouble { problem, since }),
                tried_at: None,
            }),
            ..healthy()
        };
        let gone = (AlertKind::CopyGone, NOW - 6 * DAY);
        for problem in [Refusal::KeyRefused, Refusal::Full, Refusal::Locked] {
            assert_eq!(
                kinds(trouble(problem, NOW - 5)),
                [(AlertKind::CopyFailed, NOW - 5), gone]
            );
        }
        assert_eq!(kinds(trouble(Refusal::Unreachable, NOW - DAY)), [gone]);
        let late = NOW - DAY - 1;
        assert_eq!(
            kinds(trouble(Refusal::Unreachable, late)),
            [(AlertKind::CopyFailed, late), gone]
        );
        let mut facts = trouble(Refusal::Busy, NOW);
        facts.now = NOW + DAY;
        facts.newest = Some(NOW);
        assert_eq!(kinds(facts), []);
    }

    #[test]
    fn three_days_without_a_backup_are_told_where_the_server_makes_them() {
        let old = NOW - 3 * DAY - 1;
        let missing = |newest, running_for, nightly| {
            kinds(Facts {
                nightly,
                running_for,
                newest,
                ..healthy()
            })
        };
        assert_eq!(missing(Some(old), DAY, true), [(AlertKind::BackupMissing, old)]);
        assert_eq!(
            missing(None, 4 * DAY, true),
            [(AlertKind::BackupMissing, NOW - 4 * DAY)]
        );
        assert_eq!(missing(None, DAY, true), []);
        assert_eq!(missing(Some(NOW - 3 * DAY), DAY, true), []);
        assert_eq!(missing(Some(old), DAY, false), []);
    }

    #[test]
    fn a_disk_is_full_from_ninety_percent_and_stays_told_until_it_is_clearly_not() {
        let at = |full| Facts { full, ..healthy() }.round(&Reaches::default());
        let full = at(Some(93));
        assert_eq!(full.found.len(), 1);
        assert_eq!(
            (full.found[0].kind, full.found[0].name.as_str()),
            (AlertKind::DiskFull, "93%")
        );
        assert_eq!(at(Some(90)).found.len(), 1);
        for unsure in [Some(89), Some(88), None] {
            assert_eq!(at(unsure).found, []);
            assert_eq!(at(unsure).unsure, [(AlertKind::DiskFull, String::new())]);
        }
        assert_eq!(at(Some(87)), Round::default());
    }

    #[test]
    fn a_library_is_silent_after_a_quarter_of_an_hour_of_failures_in_a_row() {
        let facts = || Facts {
            shelves: vec![("k".to_owned(), "Kavita".to_owned())],
            ..healthy()
        };
        let mut reaches = Reaches::default();
        let unsure = [(AlertKind::LibrarySilent, "k".to_owned())];
        assert_eq!(facts().round(&reaches).unsure, unsure, "nothing is known at the start");
        reaches.heard("k", Reached::Answers, NOW);
        assert_eq!(facts().round(&reaches), Round::default());
        for minutes in [0, 5, 10] {
            reaches.heard("k", Reached::Silent, NOW + minutes * 60);
            reaches.heard("k", Reached::Unknown, NOW + minutes * 60);
            assert_eq!(facts().round(&reaches).unsure, unsure);
        }
        reaches.heard("k", Reached::Silent, NOW + 15 * 60);
        let round = facts().round(&reaches);
        assert_eq!(
            (round.found[0].kind, round.found[0].since),
            (AlertKind::LibrarySilent, NOW)
        );
        reaches.heard("k", Reached::Answers, NOW + 16 * 60);
        assert_eq!(facts().round(&reaches), Round::default());
    }

    #[test]
    fn two_failures_far_apart_are_not_enough() {
        let mut reaches = Reaches::default();
        reaches.heard("k", Reached::Silent, NOW);
        reaches.heard("k", Reached::Silent, NOW + 3_600);
        assert!(matches!(reaches.silent_since("k"), Silence::Perhaps));
    }

    #[test]
    fn approvals_and_newer_versions_are_told_one_by_one() {
        let round = Facts {
            approvals: vec![
                ("a".to_owned(), "Maps".to_owned()),
                ("b".to_owned(), "Words".to_owned()),
            ],
            newer: Some("1.2.0".to_owned()),
            ..healthy()
        }
        .round(&Reaches::default());
        let said: Vec<String> = round.found.iter().map(|found| problem(found).message).collect();
        assert_eq!(
            said,
            [
                "Maps is waiting for your approval",
                "Words is waiting for your approval",
                "WordPerch 1.2.0 is available"
            ]
        );
    }

    #[test]
    fn an_update_that_failed_at_night_is_told_until_the_next_change() {
        let failed = Facts {
            went_wrong: Some(("1.2.0".to_owned(), NOW - 60)),
            ..healthy()
        };
        let round = failed.round(&Reaches::default());
        let found = round.found.first().unwrap();
        assert_eq!((found.kind, found.since), (AlertKind::UpdateFailed, NOW - 60));
        assert_eq!(problem(found).message, "The update to WordPerch 1.2.0 didn't work");
    }

    #[test]
    fn every_alert_is_in_the_catalogue_under_its_own_name() {
        for kind in AlertKind::ALL {
            let found = Finding {
                kind,
                subject: String::new(),
                name: "Kavita".to_owned(),
                since: NOW,
            };
            let expected = if kind == AlertKind::AddressTrouble {
                "address_maker_stopped"
            } else if kind == AlertKind::SignInEnds {
                "tailscale_sign_in_ends"
            } else {
                kind.name()
            };
            assert_eq!(problem(&found).code.name(), expected);
        }
    }

    #[test]
    fn a_secure_address_is_told_about_before_its_sign_in_ends_and_when_it_fails() {
        use wordperch_address_api::{Reach, Status, Trouble};
        let told = |until: i64, trouble: Option<(Trouble, i64)>| {
            let address = Status {
                reach: Some(Reach::Private),
                origin: Some("https://shelf-k4mq.tail1234.ts.net".to_owned()),
                signed_in_until: Some(NOW + until),
                trouble: trouble.map(|(trouble, _)| trouble),
                trouble_since: trouble.map(|(_, since)| since),
                ..Status::default()
            };
            let facts = Facts { address, ..healthy() };
            let round = facts.round(&Reaches::default());
            let told = round.found.iter().map(|found| {
                let problem = problem(found);
                (problem.code.name(), problem.message)
            });
            told.collect::<Vec<_>>()
        };
        assert_eq!(told(14 * DAY, None), []);
        let soon = told(13 * DAY + 1, None);
        assert_eq!(
            soon,
            [(
                "tailscale_sign_in_ends".to_owned(),
                "The Tailscale sign-in ends in 13 days".to_owned()
            )]
        );
        let ended = told(-1, Some((Trouble::SignInEnded, NOW)));
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].0, "tailscale_sign_in_ended");
        assert_eq!(told(90 * DAY, Some((Trouble::ServiceUnreachable, NOW - 60))), []);
        let away = told(90 * DAY, Some((Trouble::ServiceUnreachable, NOW - 3600)));
        assert_eq!(away[0].0, "tailscale_unreachable");
    }

    #[test]
    fn probes_rest_between_rounds() {
        let mut reaches = Reaches::default();
        assert!(reaches.begin(Duration::from_secs(60)));
        assert!(!reaches.begin(Duration::from_secs(60)));
        assert!(reaches.begin(Duration::ZERO));
    }
}
