use std::collections::BTreeSet;

use wordperch_core::language::Language;
use wordperch_jobs_api::Action;
use wordperch_jobs_api::alerts::AlertKind;
use wordperch_jobs_api::backup::{
    NIGHTLY_SUBJECT, Origin, RESTORE_BACKUP_FAILED, RESTORE_NO_SPACE, SUBJECT, restore_advice,
};

#[test]
fn only_the_nightly_job_makes_nightly_backups() {
    assert_eq!(Origin::of_subject(NIGHTLY_SUBJECT), Origin::Nightly);
    for subject in [SUBJECT, "", "Nightly", "before-restore"] {
        assert_eq!(Origin::of_subject(subject), Origin::Manual, "{subject}");
    }
    let names = [Origin::Manual, Origin::Nightly, Origin::BeforeRestore].map(Origin::name);
    assert_eq!(names, ["manual", "nightly", "before-restore"]);
}

#[test]
fn each_reason_a_restore_stopped_has_its_own_advice() {
    let general = restore_advice("anything else", Language::English);
    assert_eq!(
        general,
        "Something went wrong. Try again, and check the server's log if it happens again."
    );
    let expected = [
        ("backup_newer", "Update the server"),
        ("backup_damaged", "is damaged"),
        ("backup_not_upgraded", "couldn't be brought up to date"),
        (RESTORE_NO_SPACE, "enough free space"),
        (RESTORE_BACKUP_FAILED, "couldn't back up what you have now"),
        ("restore_write_failed", "couldn't write to its data folder"),
        ("restore_not_started", "went back to what you had. Try again"),
        ("restore_interrupted", "stopped while it was getting the backup ready"),
    ];
    let mut seen = BTreeSet::from([general]);
    for (reason, words) in expected {
        let advice = restore_advice(reason, Language::English);
        assert!(advice.contains(words), "{reason}: {advice}");
        assert!(seen.insert(advice), "{reason} repeats another reason's advice");
    }
}

#[test]
fn every_alert_leads_to_the_page_that_fixes_it() {
    let actions = AlertKind::ALL.map(|kind| (kind.name(), kind.action().unwrap_or_default()));
    assert_eq!(
        actions,
        [
            ("backup_failed", "back_up"),
            ("backup_missing", "back_up"),
            ("copy_failed", "open_backups"),
            ("copy_gone", "open_backups"),
            ("disk_full", "open_backups"),
            ("library_silent", "open_libraries"),
            ("approval_waiting", "open_plugins"),
            ("plugin_failed", "open_plugins"),
            ("server_update", "open_update"),
            ("update_failed", "open_update"),
            ("address_trouble", "open_address"),
            ("sign_in_ends", "open_address"),
        ]
    );
    for kind in AlertKind::ALL {
        assert_eq!(AlertKind::parse(kind.name()), Some(kind));
    }
    assert_eq!(AlertKind::parse("something_else"), None);
}

#[test]
fn a_job_takes_only_the_five_actions() {
    let known = ["pause", "resume", "cancel", "up", "down"].map(Action::parse);
    let actions = [Action::Pause, Action::Resume, Action::Cancel, Action::Up, Action::Down];
    assert_eq!(known, actions.map(Some));
    for name in ["", "Pause", "delete"] {
        assert_eq!(Action::parse(name), None, "{name}");
    }
}
