use wordperch_manager_api::Code;
use wordperch_updates_api::{Offer, State};

use super::*;

fn upkeep() -> Upkeep {
    Upkeep {
        version: "1.0.0".to_owned(),
        releases: Some("http://127.0.0.1:1/".to_owned()),
        ..Upkeep::default()
    }
}

fn known() -> KnownRelease {
    KnownRelease {
        version: Some("1.1.0".to_owned()),
        notes: Some("https://example.test/notes".to_owned()),
        checked_at: 5,
    }
}

fn managed(offer: Option<Offer>, automatic: bool) -> View {
    View {
        available: true,
        automatic,
        state: State {
            source: true,
            offer,
            whats_new: vec!["This one is quiet.".to_owned()],
            ..State::default()
        },
    }
}

fn offer(failed: bool) -> Offer {
    Offer {
        release: "1.2.0-9-aaaaaaaaaaaa".to_owned(),
        version: "1.2.0".to_owned(),
        whats_new: vec!["Words are found faster.".to_owned()],
        failed,
    }
}

#[test]
fn a_server_that_cannot_replace_itself_shows_what_is_published() {
    let shown = shown(&upkeep(), Some(known()), View::default());
    assert_eq!((shown.latest.as_deref(), shown.newer), (Some("1.1.0"), true));
    assert_eq!((shown.automatic, shown.install), (None, t::ServerInstall::Other));
    let off = Upkeep {
        releases: None,
        ..upkeep()
    };
    let shown = super::shown(&off, Some(known()), View::default());
    assert_eq!((shown.latest, shown.newer, shown.checks), (None, false, false));
}

#[test]
fn a_server_that_can_shows_only_what_its_manager_offers() {
    let newer = shown(&upkeep(), Some(known()), managed(Some(offer(false)), true));
    assert_eq!((newer.latest.as_deref(), newer.newer), (Some("1.2.0"), true));
    assert_eq!(newer.whats_new, ["Words are found faster."]);
    assert_eq!(
        (newer.automatic, newer.install),
        (Some(true), t::ServerInstall::Managed)
    );
    assert_eq!(newer.set_aside, Some(false));
    let failed = shown(&upkeep(), Some(known()), managed(Some(offer(true)), true));
    assert_eq!((failed.newer, failed.set_aside), (true, Some(true)));
    let none = shown(&upkeep(), Some(known()), managed(None, false));
    assert_eq!((none.latest.as_deref(), none.newer), (Some("1.0.0"), false));
    assert_eq!(none.whats_new, ["This one is quiet."]);
    assert_eq!(none.automatic, Some(false));
}

#[test]
fn a_new_version_is_told_only_when_someone_has_to_do_something() {
    let told = |view: &View| worth_telling(&upkeep(), Some(&known()), view);
    assert_eq!(told(&View::default()).as_deref(), Some("1.1.0"));
    assert_eq!(told(&managed(Some(offer(false)), false)).as_deref(), Some("1.2.0"));
    for quiet in [
        managed(Some(offer(false)), true),
        managed(Some(offer(true)), false),
        managed(None, false),
    ] {
        assert_eq!(told(&quiet), None);
    }
}

#[test]
fn each_refusal_is_in_the_list_of_problems() {
    for (refusal, code) in [
        (Refusal::Unavailable, Code::UpdatesElsewhere),
        (Refusal::VersionChanged, Code::VersionChanged),
        (Refusal::Busy, Code::Busy),
        (Refusal::NotKept, Code::ManagerUnavailable),
    ] {
        assert_eq!(answered(refusal).1, code.name());
    }
}

#[test]
fn only_the_four_requests_are_routes() {
    let found = |method: Method, local: &str| route(&method, local).is_some();
    assert!(found(Method::POST, "admin/server-update"));
    assert!(found(Method::POST, "admin/server-update/back"));
    assert!(found(Method::PUT, "admin/server-update/automatic"));
    assert!(!found(Method::PUT, "admin/server-update"));
    assert!(!found(Method::GET, "admin/server-update/back"));
    assert!(!found(Method::POST, "admin/server-updates"));
}
