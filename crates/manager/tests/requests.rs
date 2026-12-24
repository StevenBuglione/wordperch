#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::os::unix::fs::symlink;

use common::{Fault, Home, build, crashing};
use wordperch_manager_api::{Code, Manager as _, Removal, Source, Step};
use wordperch_testkit::registry::Registry;
use wordperch_updates_api::{Asks, Kind, Phase, State};

fn installed() -> Home {
    let home = Home::new();
    home.install(&build(1));
    home
}

fn ended(home: &Home) -> (Kind, Phase, bool, Option<String>) {
    let change = home.told().change.unwrap();
    let code = change.problem.map(|problem| problem.code);
    (change.kind, change.phase, change.automatic, code)
}

#[test]
fn a_server_moves_forward_and_back_by_naming_a_version() {
    let home = installed();
    let newer = home.comes_out(&build(2));
    let offer = home.told().offer.unwrap();
    assert_eq!((offer.release.as_str(), offer.failed), (newer.as_str(), false));
    assert_eq!(offer.whats_new, ["Build 2 finds words faster."]);

    home.asks(Asks::Update, Some(&newer), false).unwrap();
    assert_eq!(home.running(), 2);
    assert!(!home.request().exists());
    assert_eq!(ended(&home), (Kind::Update, Phase::Done, false, None));
    let told = home.told();
    assert_eq!(told.offer, None);
    assert_eq!(told.whats_new, ["Build 2 finds words faster."]);
    let back = told.back.unwrap();
    assert!(back.keeps_writing && back.since > 0);

    home.read_on(900);
    home.asks(Asks::Back, Some(&back.release), false).unwrap();
    assert_eq!((home.running(), home.place()), (1, 900));
    assert_eq!(ended(&home), (Kind::Back, Phase::Done, false, None));
    let again = home.told().offer.unwrap();
    assert!(again.failed, "it isn't put on again by itself");
    let problem = home.asks(Asks::Update, Some(&newer), true).unwrap_err();
    assert_eq!(problem.code, Code::VersionSetAside);
    assert_eq!(home.running(), 1);
    home.asks(Asks::Update, Some(&newer), false).unwrap();
    assert_eq!(home.running(), 2, "an admin can still choose it");
}

#[test]
fn a_request_for_anything_but_a_version_changes_nothing() {
    let home = installed();
    let newer = home.comes_out(&build(2));
    let evil = home.bundle(&build(3));
    let id = "0".repeat(32);
    let request = |rest: &str| format!(r#"{{"format":1,"id":"{id}","asks":"update","automatic":false,{rest}}}"#);
    let named = format!(r#""release":"{newer}""#);
    for forged in [
        request(&format!(r#""release":"{}""#, evil.display())),
        request(r#""release":"https://evil.example/bundle.tar""#),
        request(r#""release":"$(touch /tmp/evil)""#),
        request(&format!(r#"{named},"file":"{}""#, evil.display())),
        request(&format!(r#"{named},"address":"https://evil.example""#)),
        request(&format!(r#"{named},"command":"sh""#)),
        request(&format!(r#"{named},"unsigned":true"#)),
        format!("{}{}", request(&named), " ".repeat(2000)),
        "{".to_owned(),
        String::new(),
    ] {
        home.leaves(forged.as_bytes());
        let problem = home.manager().answer_request().unwrap_err();
        assert_eq!(problem.code, Code::RequestRefused, "{forged}");
        assert!(!home.request().exists(), "a refused request is not looked at twice");
        assert_eq!((home.running(), home.stops()), (1, 0));
    }
}

#[test]
fn a_request_that_is_a_link_or_sits_behind_one_is_refused() {
    let home = installed();
    let newer = home.comes_out(&build(2));
    let id = "0".repeat(32);
    let sound = format!(r#"{{"format":1,"id":"{id}","asks":"update","release":"{newer}","automatic":false}}"#);
    let elsewhere = home.path("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("request.json"), &sound).unwrap();

    symlink(elsewhere.join("request.json"), home.request()).unwrap();
    let problem = home.manager().answer_request().unwrap_err();
    assert_eq!(problem.code, Code::RequestRefused);
    assert!(
        fs::symlink_metadata(home.request()).is_err(),
        "only the link is removed"
    );
    assert!(elsewhere.join("request.json").exists());

    let updates = home.root().join("updates");
    fs::rename(&updates, home.path("moved")).unwrap();
    symlink(&elsewhere, &updates).unwrap();
    let problem = home.manager().answer_request().unwrap_err();
    assert_eq!(problem.code, Code::RequestRefused);
    assert!(elsewhere.join("request.json").exists());
    assert_eq!(home.running(), 1);
}

#[test]
fn only_a_newer_version_with_a_trusted_signature_is_offered() {
    let home = installed();
    let shelf = home.shelf();
    let place = |name: &str, file: &std::path::Path| fs::copy(file, shelf.join(name)).unwrap();
    place("unsigned.tar", &home.bundle(&build(5)));
    place("older.tar", &home.signed(&build(0)));
    let mut stranger = Home::new();
    stranger.keys = Registry::start(Vec::new()).unwrap();
    place("stranger.tar", &stranger.signed(&build(6)));
    fs::write(shelf.join("broken.tar"), "nothing").unwrap();
    symlink(home.signed(&build(7)), shelf.join("link.tar")).unwrap();
    let folder = Source::Folder(shelf.clone());
    assert_eq!(home.manager().updates(Some(&folder)).unwrap().newer, None);
    assert_eq!(home.told().offer, None);

    let unsigned = home.manager();
    let named = wordperch_manager::bundle::Bundle::open(
        &shelf.join("unsigned.tar"),
        &wordperch_artifacts::signing::Keys::default(),
        wordperch_manager_api::Trust::Unsigned,
    );
    let name = named.unwrap().manifest.name();
    let problem = home.asks(Asks::Update, Some(&name), false).unwrap_err();
    assert_eq!(problem.code, Code::VersionChanged);
    assert_eq!(
        ended(&home),
        (Kind::Update, Phase::Refused, false, Some("version_changed".to_owned()))
    );
    drop(unsigned);

    place("good.tar", &home.signed(&build(2)));
    place("better.tar", &home.signed(&build(3)));
    let newer = home.manager().updates(None).unwrap().newer.unwrap();
    assert_eq!(newer.build, 3);
    assert_eq!(
        home.told().offer.unwrap().release,
        newer.name,
        "the app sees what the command found"
    );
    home.asks(Asks::Look, None, false).unwrap();
    assert_eq!(home.told().offer.unwrap().release, newer.name);
}

#[test]
fn without_a_chosen_folder_nothing_can_be_asked_for() {
    let home = installed();
    let newer = home.comes_out(&build(2));
    let by_hand = home.manager().updates(Some(&Source::ByHand)).unwrap();
    assert_eq!((by_hand.folder, by_hand.newer), (None, None));
    let told = home.told();
    assert_eq!((told.source, told.offer), (false, None));
    let problem = home.asks(Asks::Update, Some(&newer), false).unwrap_err();
    assert_eq!(problem.code, Code::VersionChanged);
    for folder in [
        home.root(),
        home.root().join("data"),
        home.path(""),
        home.path("missing"),
    ] {
        let problem = home
            .manager()
            .updates(Some(&Source::Folder(folder.clone())))
            .unwrap_err();
        assert_eq!(problem.code, Code::SourceRefused, "{}", folder.display());
    }
}

#[test]
fn an_update_that_fails_at_night_leaves_the_old_version_and_is_not_tried_again() {
    for (fault, code) in [
        (Fault::NeverStarts, "rehearsal_failed"),
        (Fault::NeverReady, "update_went_back"),
    ] {
        let home = installed();
        home.read_on(700);
        let newer = home.comes_out(&build(2).with(fault));
        home.asks(Asks::Update, Some(&newer), true).unwrap_err();
        assert_eq!((home.running(), home.place()), (1, 700));
        assert_eq!(
            ended(&home),
            (Kind::Update, Phase::WentBack, true, Some(code.to_owned()))
        );
        assert!(home.told().offer.unwrap().failed);
        home.asks(Asks::Update, Some(&newer), true).unwrap_err();
        assert_eq!(home.running(), 1);
        let better = home.comes_out(&build(3));
        let offer = home.told().offer.unwrap();
        assert_eq!((offer.release.as_str(), offer.failed), (better.as_str(), false));
        home.asks(Asks::Update, Some(&better), true).unwrap();
        assert_eq!(home.running(), 3);
    }
}

#[test]
fn a_full_disk_stops_an_update_before_it_begins_and_it_can_be_tried_again() {
    let home = installed();
    let newer = home.comes_out(&build(2));
    home.has_space(1);
    home.asks(Asks::Update, Some(&newer), true).unwrap_err();
    assert_eq!(
        ended(&home),
        (Kind::Update, Phase::Refused, true, Some("disk_space".to_owned()))
    );
    assert!(!home.told().offer.unwrap().failed);
    home.has_space(u64::MAX);
    home.asks(Asks::Update, Some(&newer), true).unwrap();
    assert_eq!(home.running(), 2);
}

#[test]
fn an_admin_is_told_beforehand_whether_writing_stays() {
    let home = installed();
    let newer = home.comes_out(&build(2).upgrading());
    home.asks(Asks::Update, Some(&newer), false).unwrap();
    assert!(!home.told().back.unwrap().keeps_writing);
}

#[test]
fn a_power_cut_in_a_requested_update_ends_in_a_plain_answer() {
    let point = (Step::Start, "done".to_owned());
    let home = installed();
    let newer = home.comes_out(&build(2));
    home.crash_at(&point);
    assert!(crashing(|| home.asks(Asks::Update, Some(&newer), true)).is_none());
    assert_eq!(home.told().change.unwrap().phase, Phase::Restarting);
    home.updater_restarts();
    assert_eq!(home.running(), 2);
    assert_eq!(ended(&home), (Kind::Update, Phase::Done, true, None));
}

#[test]
fn uninstalling_takes_the_requests_folder_and_refuses_what_it_does_not_know() {
    let home = installed();
    home.comes_out(&build(2));
    let removal = Removal {
        delete_data: true,
        confirmed: Some("wordperch".to_owned()),
        dry_run: false,
    };
    let mine = home.root().join("updates/mine.txt");
    fs::write(&mine, "mine").unwrap();
    let problem = home.manager().uninstall(&removal).unwrap_err();
    assert_eq!(problem.code, Code::UnexpectedFiles);
    assert_eq!(home.running(), 1);
    fs::remove_file(&mine).unwrap();
    home.manager().uninstall(&removal).unwrap();
    assert!(!home.root().exists());
    assert!(
        home.shelf().join("signed-2.tar").exists(),
        "the folder of new versions isn't WordPerch's"
    );
}

#[test]
fn a_state_that_cannot_be_read_is_written_again() {
    let home = installed();
    home.comes_out(&build(2));
    fs::write(home.root().join("updates/state.json"), "{").unwrap();
    assert!(State::read(b"{").is_none());
    home.manager().serving().unwrap();
    assert!(home.told().offer.is_some());
}
