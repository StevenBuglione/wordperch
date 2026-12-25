#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use common::{Home, build, unsigned};
use wordperch_manager::Reach;
use wordperch_manager_api::{Check, Checkup, Code, Condition, Manager as _, Outcome, Start};

fn found(home: &Home, fix: bool) -> Checkup {
    home.manager().doctor(fix).unwrap()
}

fn codes(checkup: &Checkup, condition: Condition) -> Vec<Code> {
    checkup
        .findings
        .iter()
        .filter(|found| found.condition == condition)
        .filter_map(|found| found.problem.as_ref().map(|problem| problem.code))
        .collect()
}

fn installed() -> Home {
    let home = Home::new();
    home.install(&build(1));
    home
}

fn mends(home: &Home, code: Code) {
    let before = found(home, false);
    assert_eq!(codes(&before, Condition::Broken), [code]);
    assert!(!before.healthy);
    assert_eq!(
        codes(&found(home, false), Condition::Broken),
        [code],
        "looking repairs nothing"
    );
    let after = found(home, true);
    assert!(after.healthy, "{after:#?}");
    assert_eq!(codes(&after, Condition::Fixed), [code]);
    assert!(
        codes(&found(home, true), Condition::Fixed).is_empty(),
        "it is mended once"
    );
    home.running();
}

#[test]
fn a_working_server_has_only_notes() {
    let home = installed();
    let checkup = found(&home, false);
    assert!(checkup.healthy, "{checkup:#?}");
    assert_eq!(codes(&checkup, Condition::Notice), [Code::AddressNotSecure]);
}

#[test]
fn a_stopped_server_starts_again() {
    let home = installed();
    home.manager().stop(false).unwrap();
    mends(&home, Code::ServerStopped);
}

#[test]
fn a_server_that_is_still_starting_is_waited_for() {
    let home = installed();
    let stops = home.stops();
    home.starts_slowly(5);
    let after = found(&home, true);
    assert_eq!(codes(&after, Condition::Fixed), [Code::ServerNotReady]);
    assert_eq!(home.stops(), stops, "it wasn't stopped halfway");
}

#[test]
fn a_missing_or_disabled_service_comes_back() {
    let home = installed();
    fs::remove_file(home.path("units/wordperch.service")).unwrap();
    mends(&home, Code::ServiceMissing);
    home.stops_starting_alone();
    let after = found(&home, true);
    assert_eq!(
        codes(&after, Condition::Fixed),
        [Code::ServiceMissing, Code::NotWithComputer]
    );
    assert_eq!(codes(&after, Condition::Notice), [Code::AddressNotSecure]);
    assert!(home.is_enabled());
}

#[test]
fn an_open_key_is_closed_again() {
    let home = installed();
    let key = home.root().join("data/key.tink");
    fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
    mends(&home, Code::KeyRefused);
    assert_eq!(fs::metadata(key).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_lost_key_comes_from_a_backup_only_if_it_fits() {
    let home = installed();
    home.manager().update(&unsigned(&home.bundle(&build(2))), &()).unwrap();
    let key = home.root().join("data/key.tink");
    fs::remove_file(&key).unwrap();
    mends(&home, Code::KeyLost);
    assert_eq!(fs::read(&key).unwrap(), b"key");

    fs::remove_file(&key).unwrap();
    for backup in fs::read_dir(home.root().join("backups")).unwrap() {
        fs::write(backup.unwrap().path().join("key.tink"), "another").unwrap();
    }
    let after = found(&home, true);
    assert_eq!(codes(&after, Condition::Broken), [Code::KeyLost]);
    assert!(!key.exists(), "a key that doesn't fit isn't left behind");
}

#[test]
fn a_failed_backup_is_made_again() {
    let home = installed();
    home.backups_fail();
    mends(&home, Code::BackupFailed);
}

#[test]
fn a_taken_port_names_a_free_one_and_the_server_moves_there() {
    let home = installed();
    home.manager().stop(false).unwrap();
    home.takes_port(8785);
    home.takes_port(8786);
    let checkup = found(&home, true);
    assert_eq!(codes(&checkup, Condition::Broken), [Code::PortInUse]);
    let service = checkup.findings.iter().find(|found| found.check == Check::Service);
    let fix = service.unwrap().problem.as_ref().unwrap().fix.as_deref();
    assert_eq!(fix, Some("wordperch start --port 8787"));
    let request = Start {
        port: Some(8787),
        dry_run: true,
    };
    let planned = home.manager().start(request).unwrap();
    assert_eq!(planned.outcome, Outcome::Planned);
    assert!(planned.plan.iter().any(|line| line.contains("8787")), "{planned:?}");
    let moved = home
        .manager()
        .start(Start {
            dry_run: false,
            ..request
        })
        .unwrap();
    assert_eq!(moved.outcome, Outcome::Started);
    assert_eq!(moved.address.as_deref(), Some("http://127.0.0.1:8787/reader/"));
    assert!(found(&home, false).healthy);
    let taken = Start {
        port: Some(8786),
        dry_run: false,
    };
    assert_eq!(home.manager().start(taken).unwrap_err().code, Code::PortInUse);
    home.running();
}

#[test]
fn a_wrong_setting_is_named_by_its_line_and_never_shown() {
    let home = installed();
    fs::write(
        home.root().join("settings.env"),
        "WORDPERCH_LOG=info\nMY_PASSWORD=hunter2\n",
    )
    .unwrap();
    let checkup = found(&home, true);
    assert!(codes(&checkup, Condition::Broken).contains(&Code::SettingRefused));
    let printed = serde_json::to_string(&checkup).unwrap();
    assert!(printed.contains("Line 2") && !printed.contains("hunter2") && !printed.contains("MY_PASSWORD"));
}

#[test]
fn a_changed_program_is_found_and_installing_it_again_keeps_the_data() {
    let home = installed();
    let bundle = home.bundle(&build(1));
    let page = home.root().join("current/web/index.html");
    fs::write(page, "something else").unwrap();
    let checkup = found(&home, true);
    assert_eq!(codes(&checkup, Condition::Broken), [Code::ProgramDamaged]);
    let problem = checkup.findings[0].problem.as_ref().unwrap();
    assert_eq!(problem.details.files, ["web/index.html"]);
    let place = home.place();
    home.manager()
        .uninstall(&wordperch_manager_api::Removal::default())
        .unwrap();
    let again = wordperch_manager_api::Install {
        bundle: unsigned(&bundle),
        port: None,
        key: None,
        start: true,
    };
    home.manager().install(&again, &()).unwrap();
    assert!(found(&home, false).healthy);
    assert_eq!(home.place(), place);
}

#[test]
fn a_public_address_is_followed_to_the_server() {
    let home = installed();
    fs::write(
        home.root().join("settings.env"),
        "WORDPERCH_PUBLIC_ORIGIN=https://books.example.com\n",
    )
    .unwrap();
    let checkup = found(&home, false);
    assert!(codes(&checkup, Condition::Notice).is_empty(), "{checkup:#?}");
    for (reach, code, condition) in [
        (Reach::Unknown, Code::AddressUnknown, Condition::Broken),
        (Reach::Closed, Code::AddressClosed, Condition::Broken),
        (Reach::Elsewhere, Code::AddressElsewhere, Condition::Broken),
        (
            Reach::Certificate("is old"),
            Code::CertificateRefused,
            Condition::Broken,
        ),
        (Reach::Untrusted, Code::CertificateUntrusted, Condition::Notice),
        (Reach::Silent, Code::AddressSilent, Condition::Notice),
    ] {
        home.reaches(Some(reach));
        assert_eq!(codes(&found(&home, false), condition), [code]);
    }
}

#[test]
fn a_full_disk_is_named_with_what_is_left() {
    let home = installed();
    home.has_space(5 * 1024 * 1024);
    let checkup = found(&home, false);
    assert_eq!(codes(&checkup, Condition::Broken), [Code::DiskFull]);
    assert!(checkup.findings.iter().any(|found| found.message.contains("5 MB")));
}

#[test]
fn damaged_records_are_one_clear_finding() {
    let home = installed();
    fs::write(home.root().join("installation.json"), "{").unwrap();
    let checkup = found(&home, true);
    assert_eq!(codes(&checkup, Condition::Broken), [Code::RecordUnreadable]);
}

#[test]
fn an_unknown_entry_says_so() {
    let home = installed();
    let logs = home.manager().logs(None).unwrap();
    assert_eq!(logs.entries[0].number, 7);
    let missing = home.manager().logs(Some(8)).unwrap_err();
    assert_eq!(
        (missing.code, missing.fix.as_deref()),
        (Code::EntryMissing, Some("wordperch logs"))
    );
}
