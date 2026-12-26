use wordperch_reading_api::forget::Forget as _;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, RESTRICTED};

use super::{EVERY_KIND, KEPT_OUT, Kind, Shelves};
use crate::api::browse::tests::linked::{bind, connect};
use crate::{Services, Tested};

const NO_KEY: Result<Vec<String>, u16> = Err(401);

fn titles(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[tokio::test]
async fn every_kind_of_key_opens_what_the_app_shows_its_reader_and_nothing_else() {
    for kind in EVERY_KIND {
        let home = Shelves::new();
        let attic = home.library("Attic", "The Lantern Road", None);
        home.library("Cellar", "The Iron Gate", None);
        let ada = home.enroll("ada").await;
        let bea = home.enroll("bea").await;
        home.library("Mine", "The Paper Boat", Some(&home.id("ada")));
        home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
        let glass = home.book(&bea, "The Glass Orchard").await;
        let iron = home.book(&ada, "The Iron Gate").await;
        let key = home.makes(&ada, kind).await;

        let everything = ["The Iron Gate", "The Lantern Road", "The Paper Boat"];
        assert_eq!(home.finds(&key).await, Ok(titles(&everything)), "{kind:?}");
        assert_eq!(home.finds(&key).await, Ok(home.shown(&ada).await), "{kind:?}");
        assert_eq!(home.opens(&key, &iron).await, 200, "{kind:?}");
        assert_eq!(home.opens(&key, &glass).await, KEPT_OUT, "{kind:?}: it is only hers");

        home.only_sees("ada", &[&attic]);
        assert_eq!(
            home.finds(&key).await,
            Ok(titles(&["The Lantern Road", "The Paper Boat"])),
            "{kind:?}"
        );
        assert_eq!(home.opens(&key, &iron).await, KEPT_OUT, "{kind:?}: the owner hid it");
    }
}

#[tokio::test]
async fn every_kind_of_key_ends_with_its_reader_or_when_it_is_revoked() {
    for kind in EVERY_KIND {
        let home = Shelves::new();
        home.library("Attic", "The Lantern Road", None);
        let ada = home.enroll("ada").await;
        let bea = home.enroll("bea").await;
        let (first, second) = (home.makes(&ada, kind).await, home.makes(&ada, kind).await);
        let theirs = home.makes(&bea, kind).await;
        let lantern = Ok(titles(&["The Lantern Road"]));
        assert_eq!(home.finds(&first).await, lantern, "{kind:?}");

        home.drops(&ada, &first).await;
        assert_eq!(home.finds(&first).await, NO_KEY, "{kind:?}: revoked");
        assert_eq!(home.finds(&second).await, lantern, "{kind:?}: the other one stays");

        home.turn_off("ada");
        assert_eq!(home.finds(&second).await, NO_KEY, "{kind:?}: the reader is turned off");
        assert_eq!(home.finds(&theirs).await, lantern, "{kind:?}: another reader's stays");
        home.house
            .server
            .store()
            .unwrap()
            .write(|tx| <Tested as Services>::ReadingForget::delete_profile(tx, &home.id("bea")))
            .unwrap();
        assert_eq!(home.finds(&theirs).await, NO_KEY, "{kind:?}: the reader is gone");
    }
}

#[tokio::test]
async fn every_kind_of_key_stops_while_its_reader_has_no_library() {
    for kind in EVERY_KIND {
        let home = Shelves::new();
        let attic = home.library("Attic", "The Lantern Road", None);
        let ada = home.enroll("ada").await;
        let key = home.makes(&ada, kind).await;
        home.only_sees("ada", &[]);
        assert_eq!(home.finds(&key).await, NO_KEY, "{kind:?}");
        home.only_sees("ada", &[&attic]);
        assert_eq!(home.finds(&key).await, Ok(titles(&["The Lantern Road"])), "{kind:?}");
    }
}

#[tokio::test]
async fn every_kind_of_key_keeps_the_readers_age_limit_in_every_library() {
    for kind in EVERY_KIND {
        let (home, _north) = Shelves::reaching(connect);
        home.library("Attic", "The Lantern Road", None);
        home.library("Cellar", "The Iron Gate", None);
        let ada = home.enroll("ada").await;
        bind(&home.house, &home.id("ada"), &RESTRICTED);
        home.books(&ada).await;
        home.rate("The Lantern Road", 16);
        let key = home.makes(&ada, kind).await;
        let found = home.finds(&key).await.unwrap();
        assert!(!found.contains(&"The Lantern Road".to_owned()), "{kind:?}: {found:?}");
        assert_eq!(found, home.shown(&ada).await, "{kind:?}");
    }
}

#[tokio::test]
async fn a_key_opens_its_readers_linked_library_and_not_another_readers() {
    for kind in EVERY_KIND {
        let (home, _north) = Shelves::reaching(connect);
        home.library("Attic", "The Lantern Road", None);
        let ada = home.enroll("ada").await;
        let bea = home.enroll("bea").await;
        bind(&home.house, &home.id("ada"), &OWNER);
        home.waits_for(&ada, "Riverside Tales").await;
        let riverside = home.book(&ada, "Riverside Tales").await;
        let (hers, theirs) = (home.makes(&bea, kind).await, home.makes(&ada, kind).await);
        assert_eq!(home.finds(&theirs).await, Ok(home.shown(&ada).await), "{kind:?}");
        assert_eq!(home.finds(&hers).await, Ok(titles(&["The Lantern Road"])), "{kind:?}");
        assert_eq!(home.opens(&hers, &riverside).await, KEPT_OUT, "{kind:?}");
    }
}

#[tokio::test]
async fn a_key_made_while_there_was_a_kavita_keeps_working() {
    for kind in EVERY_KIND {
        let kavita = FakeKavita::start().unwrap();
        let (home, ()) = Shelves::reaching(|house| {
            let server = std::sync::Arc::get_mut(&mut house.server).unwrap();
            server.config.identity.allow_http = true;
        });
        home.library("Attic", "The Lantern Road", None);
        let ada = home.enroll("ada").await;
        home.main_library("ada", &kavita, &OWNER);
        let key = home.makes(&ada, kind).await;
        home.waits_for(&ada, "Riverside Tales").await;
        let shown = home.shown(&ada).await;
        assert_eq!(home.finds(&key).await, Ok(shown), "{kind:?}");

        home.change("DELETE FROM library_active_source", []);
        assert_eq!(
            home.finds(&key).await,
            Ok(titles(&["The Lantern Road"])),
            "{kind:?}: Kavita is gone"
        );
    }
}

#[tokio::test]
async fn a_folder_reader_makes_keys_beside_a_kavita_that_is_not_theirs() {
    let kavita = FakeKavita::start().unwrap();
    let (home, ()) = Shelves::reaching(|house| {
        let server = std::sync::Arc::get_mut(&mut house.server).unwrap();
        server.config.identity.allow_http = true;
    });
    home.library("Attic", "The Lantern Road", None);
    home.enroll("ada").await;
    home.main_library("ada", &kavita, &OWNER);
    let bea = home.enroll("bea").await;
    for kind in EVERY_KIND {
        let key = home.makes(&bea, kind).await;
        assert_eq!(home.finds(&key).await, Ok(titles(&["The Lantern Road"])), "{kind:?}");
    }
}

#[tokio::test]
async fn an_agents_key_still_needs_permission_to_use_ai() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let key = home.makes(&ada, Kind::Agent).await;
    home.change(
        "INSERT INTO reader_permission(principal_id,intelligence,updated_at) VALUES(?,0,1)",
        [home.id("ada")],
    );
    assert_eq!(home.finds(&key).await, Err(403));
}

#[tokio::test]
async fn a_reading_app_downloads_only_while_its_reader_may() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let lantern = home.book(&ada, "The Lantern Road").await;
    let key = home.makes(&ada, Kind::App).await;
    assert_eq!(home.opens(&key, &lantern).await, 200);
    home.change(
        "INSERT INTO reader_permission(principal_id,download,updated_at) VALUES(?,0,1)",
        [home.id("ada")],
    );
    assert_eq!(home.opens(&key, &lantern).await, 403);
}

#[tokio::test]
async fn a_refused_key_is_not_marked_as_used() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let mut keys = Vec::new();
    for kind in EVERY_KIND {
        keys.push(home.makes(&ada, kind).await);
    }
    home.turn_off("ada");
    for key in &keys {
        assert_eq!(home.finds(key).await, NO_KEY, "{:?}", key.kind);
    }
    let used = |table: &str| {
        home.house
            .count(&format!("SELECT count(*) FROM {table} WHERE last_used_at IS NOT NULL"))
    };
    assert_eq!((used("api_key"), used("reading_app_password")), (0, 0));
}
