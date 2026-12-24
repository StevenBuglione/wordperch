#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use common::{Home, build, unsigned};
use wordperch_manager_api::{Code, Install, Manager as _, Outcome, Removal, Service, Start};

fn request(home: &Home, number: u32) -> Install {
    Install {
        bundle: unsigned(&home.bundle(&build(number))),
        port: None,
        key: None,
        start: true,
    }
}

fn delete(confirmed: Option<&str>) -> Removal {
    Removal {
        delete_data: true,
        confirmed: confirmed.map(str::to_owned),
        dry_run: false,
    }
}

#[test]
fn an_install_runs_starts_with_the_computer_and_is_private() {
    let home = Home::new();
    home.install(&build(1));
    assert_eq!(home.running(), 1);
    assert!(home.is_enabled());
    let status = home.manager().status().unwrap();
    assert!(status.starts_with_computer);
    assert_eq!(status.address.as_deref(), Some("http://127.0.0.1:8785/reader/"));
    let mode = fs::metadata(home.root()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    let command = fs::read_link(home.path("bin/wordperch")).unwrap();
    assert_eq!(command, home.root().join("manager/current/wordperch-manager"));
    assert!(command.is_file());
    let unit = fs::read_to_string(home.path("units/wordperch.service")).unwrap();
    assert!(unit.contains("serve"));
}

#[test]
fn installing_twice_changes_nothing_and_never_replaces_another_version() {
    let home = Home::new();
    home.install(&build(1));
    let again = home.manager().install(&request(&home, 1), &()).unwrap();
    assert_eq!(again.outcome, Outcome::AlreadyInstalled);
    let other = home.manager().install(&request(&home, 2), &()).unwrap_err();
    assert_eq!(other.code, Code::OtherVersionInstalled);
    let moved = Install {
        port: Some(8800),
        ..request(&home, 1)
    };
    assert_eq!(
        home.manager().install(&moved, &()).unwrap_err().code,
        Code::OtherVersionInstalled
    );
    assert_eq!(home.running(), 1);
}

#[test]
fn an_install_refuses_what_it_may_not_use() {
    let home = Home::new();
    let taken = Install {
        port: Some(9999),
        ..request(&home, 1)
    };
    assert_eq!(home.manager().install(&taken, &()).unwrap_err().code, Code::PortInUse);
    assert!(!home.root().exists());

    fs::create_dir(home.root()).unwrap();
    fs::write(home.root().join("photo.jpg"), "photo").unwrap();
    assert_eq!(
        home.manager().install(&request(&home, 1), &()).unwrap_err().code,
        Code::FolderRefused
    );
    fs::remove_dir_all(home.root()).unwrap();

    fs::create_dir(home.path("elsewhere")).unwrap();
    symlink(home.path("elsewhere"), home.root()).unwrap();
    assert_eq!(
        home.manager().install(&request(&home, 1), &()).unwrap_err().code,
        Code::FolderRefused
    );
    fs::remove_file(home.root()).unwrap();

    fs::create_dir(home.path("units")).unwrap();
    fs::write(home.path("units/wordperch.service"), "[Unit]\n").unwrap();
    assert_eq!(
        home.manager().install(&request(&home, 1), &()).unwrap_err().code,
        Code::FolderRefused
    );
    fs::remove_dir_all(home.path("units")).unwrap();

    home.as_root();
    assert_eq!(
        home.manager().install(&request(&home, 1), &()).unwrap_err().code,
        Code::RunningAsRoot
    );
    assert!(!home.root().exists());
}

#[test]
fn a_dry_run_changes_nothing() {
    let home = Home::new();
    let mut planned = request(&home, 1);
    planned.bundle.dry_run = true;
    let plan = home.manager().install(&planned, &()).unwrap();
    assert_eq!(plan.outcome, Outcome::Planned);
    assert!(plan.plan.iter().any(|line| line.contains("Unpack")), "{plan:?}");
    assert!(!home.root().exists());

    home.install(&build(1));
    let mut update = unsigned(&home.bundle(&build(2)));
    update.dry_run = true;
    assert_eq!(home.manager().update(&update, &()).unwrap().outcome, Outcome::Planned);
    assert_eq!(home.manager().stop(true).unwrap().outcome, Outcome::Planned);
    let removal = Removal {
        dry_run: true,
        ..delete(None)
    };
    let plan = home.manager().uninstall(&removal).unwrap();
    assert!(plan.plan.iter().any(|line| line.contains("can't be undone")));
    assert_eq!(home.running(), 1);
}

#[test]
fn start_and_stop_are_safe_to_repeat() {
    let home = Home::new();
    home.install(&build(1));
    let manager = home.manager();
    assert_eq!(
        manager.start(Start::default()).unwrap().outcome,
        Outcome::AlreadyRunning
    );
    assert_eq!(manager.stop(false).unwrap().outcome, Outcome::Stopped);
    assert_eq!(manager.stop(false).unwrap().outcome, Outcome::AlreadyStopped);
    assert_eq!(manager.status().unwrap().service, Service::Stopped);
    assert_eq!(manager.start(Start::default()).unwrap().outcome, Outcome::Started);
    assert_eq!(home.running(), 1);
}

#[test]
fn a_command_someone_else_made_is_left_alone() {
    let home = Home::new();
    fs::create_dir(home.path("bin")).unwrap();
    fs::write(home.path("bin/wordperch"), "mine").unwrap();
    let change = home.manager().install(&request(&home, 1), &()).unwrap();
    assert!(change.notes.iter().any(|note| note.message.contains("left it alone")));
    home.manager().uninstall(&Removal::default()).unwrap();
    assert_eq!(fs::read_to_string(home.path("bin/wordperch")).unwrap(), "mine");
}

#[test]
fn uninstalling_keeps_the_data_and_installing_again_uses_it() {
    let home = Home::new();
    home.install(&build(1));
    fs::write(home.root().join("settings.env"), "WORDPERCH_LOG=debug\n").unwrap();
    let removed = home.manager().uninstall(&Removal::default()).unwrap();
    assert_eq!(removed.outcome, Outcome::Uninstalled);
    let mut left: Vec<String> = fs::read_dir(home.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["backups", "data", "kept", "settings.env", "updates"]);
    assert!(!home.path("bin/wordperch").exists());
    assert!(!home.path("units/wordperch.service").exists());
    assert_eq!(
        home.manager().uninstall(&Removal::default()).unwrap().outcome,
        Outcome::NothingInstalled
    );

    home.manager().install(&request(&home, 1), &()).unwrap();
    assert_eq!(home.running(), 1);
    assert_eq!((home.place(), home.sessions()), (40, 1));
}

#[test]
fn deleting_the_data_needs_the_folders_name() {
    let home = Home::new();
    home.install(&build(1));
    for wrong in [None, Some("yes"), Some("")] {
        let problem = home.manager().uninstall(&delete(wrong)).unwrap_err();
        assert_eq!(problem.code, Code::ConfirmationNeeded);
        assert!(problem.needs_person);
        assert_eq!(home.running(), 1);
    }
    home.manager().uninstall(&delete(Some("wordperch"))).unwrap();
    assert!(!home.root().exists());
}

#[test]
fn uninstall_stops_at_anything_it_did_not_make() {
    let home = Home::new();
    home.install(&build(1));
    let outside = home.path("photos");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("cat.jpg"), "cat").unwrap();
    let release = fs::read_dir(home.root().join("releases"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();

    fs::write(release.join("web/mine.txt"), "mine").unwrap();
    assert_eq!(
        home.manager().uninstall(&Removal::default()).unwrap_err().code,
        Code::UnexpectedFiles
    );
    fs::remove_file(release.join("web/mine.txt")).unwrap();

    fs::write(home.root().join("releases/mine.txt"), "mine").unwrap();
    assert_eq!(
        home.manager().uninstall(&Removal::default()).unwrap_err().code,
        Code::UnexpectedFiles
    );
    fs::remove_file(home.root().join("releases/mine.txt")).unwrap();

    symlink(&outside, home.root().join("data/state/photos")).unwrap();
    let problem = home.manager().uninstall(&delete(Some("wordperch"))).unwrap_err();
    assert_eq!(problem.code, Code::UnexpectedFiles);
    assert!(
        problem
            .details
            .files
            .iter()
            .any(|file| file.ends_with("photos is a link"))
    );
    assert_eq!(home.running(), 1);
    assert!(outside.join("cat.jpg").exists());
    fs::remove_file(home.root().join("data/state/photos")).unwrap();

    fs::remove_file(home.root().join("current")).unwrap();
    symlink(&outside, home.root().join("current")).unwrap();
    assert_eq!(
        home.manager().uninstall(&Removal::default()).unwrap_err().code,
        Code::UnexpectedFiles
    );
    assert!(outside.join("cat.jpg").exists());
}

#[test]
fn data_without_its_key_is_never_given_a_new_one() {
    let home = Home::new();
    home.install(&build(1));
    home.manager().uninstall(&Removal::default()).unwrap();
    fs::remove_file(home.root().join("data/key.tink")).unwrap();
    let problem = home.manager().install(&request(&home, 1), &()).unwrap_err();
    assert_eq!(problem.code, Code::RecordUnreadable);
    assert!(!home.root().join("data/key.tink").exists());
}
