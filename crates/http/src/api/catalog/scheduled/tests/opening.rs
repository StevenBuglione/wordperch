use wordperch_store::Error;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER, RESTRICTED};

use super::Shelves;
use crate::api::access::Token;
use crate::api::account::Stop;
use crate::api::browse::tests::linked::{bind, connect};
use crate::api::catalog::{combined, reader, scheduled};

type Opened = Result<(Vec<(String, String)>, Option<(i64, bool)>, bool), &'static str>;

fn said<T>(opened: Result<T, Stop>) -> Result<T, &'static str> {
    opened.map_err(|stop| match stop {
        Stop::Fail(Error::Failure(code)) | Stop::Library(code) => code,
        Stop::Fail(_) | Stop::Reply(_) => "something else",
    })
}

impl Shelves {
    async fn opened(&self, asked: Result<crate::api::catalog::Reader, &'static str>) -> Opened {
        let mut found = said(combined(&self.house.server, &asked?).await)?;
        found.libraries.sort();
        let age = found.age.map(|age| (i64::from(age.rating), age.include_unrated));
        Ok((found.libraries, age, found.can_download))
    }

    async fn in_the_app(&self, cookie: &str) -> Opened {
        let token = cookie.split_once('=').unwrap().1.to_owned();
        let asked = reader(&self.house.server, Some(Token::from(token)), false).await;
        self.opened(said(asked)).await
    }

    async fn on_schedule(&self, id: &str) -> Opened {
        self.opened(said(scheduled(&self.house.server, id).await)).await
    }

    async fn same(&self, name: &str, cookie: &str) -> Vec<String> {
        let app = self.in_the_app(cookie).await;
        assert_eq!(self.on_schedule(&self.id(name)).await, app, "{name}");
        let mut names: Vec<String> = app.unwrap().0.into_iter().map(|(_, library)| library).collect();
        names.sort();
        names
    }
}

#[tokio::test]
async fn folders_and_a_library_of_their_own_open_as_they_do_in_the_app() {
    let home = Shelves::new();
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    assert_eq!(home.on_schedule(&home.id("ada")).await, Err("sign_in_required"));
    home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
    assert_eq!(home.same("bea", &bea).await, ["Hers"]);
    let nothing = Vec::<String>::new();
    assert_eq!(home.same("ada", &ada).await, nothing, "the library is someone else's");
    let attic = home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    assert_eq!(home.same("ada", &ada).await, ["Attic", "Cellar"]);
    assert_eq!(home.same("bea", &bea).await.len(), 3);
    home.only_sees("ada", &[&attic]);
    assert_eq!(home.same("ada", &ada).await, ["Attic"]);
    home.only_sees("ada", &[]);
    assert_eq!(home.in_the_app(&ada).await, Err("sign_in_required"));
    assert_eq!(home.on_schedule(&home.id("ada")).await, Err("sign_in_required"));
    home.only_sees("bea", &[]);
    assert_eq!(
        home.same("bea", &bea).await,
        ["Hers"],
        "nobody can hide her own library"
    );
}

#[tokio::test]
async fn several_libraries_at_once_open_together_with_the_strictest_age_limit() {
    let (home, north) = Shelves::reaching(connect);
    let main = FakeKavita::start().unwrap();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    bind(&home.house, &home.id("ada"), &OWNER);
    assert_eq!(home.same("ada", &ada).await.len(), 3, "a folder and a linked library");
    home.main_library("ada", &main, &READER);
    assert_eq!(home.same("ada", &ada).await.len(), 4, "and the server's Kavita");
    bind(&home.house, &home.id("bea"), &RESTRICTED);
    home.same("bea", &bea).await;
    let limit = home.on_schedule(&home.id("bea")).await.unwrap().1;
    assert_eq!(limit.map(|(rating, _)| rating), Some(9));
    home.change(
        "INSERT OR REPLACE INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done,age_rating,include_unrated)
         VALUES(?,'member-north',1,2,1,1,9,1)",
        [home.id("bea")],
    );
    drop(north);
    let alone = home.on_schedule(&home.id("bea")).await.unwrap();
    assert_eq!(alone.0.len(), 1, "only the folder answers");
    assert_eq!(
        alone.1.map(|(rating, _)| rating),
        Some(9),
        "the limit outlives the outage"
    );
    assert_eq!(home.in_the_app(&bea).await, Ok(alone));
}

#[tokio::test]
async fn a_reader_who_is_gone_or_turned_off_opens_nothing() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let id = home.id("ada");
    home.library("Hers", "The Glass Orchard", Some(&id));
    assert_eq!(home.same("ada", &ada).await.len(), 2);
    let held = said(scheduled(&home.house.server, &id).await).unwrap();
    home.turn_off("ada");
    assert_eq!(home.on_schedule(&id).await, Err("sign_in_required"));
    assert_eq!(
        home.opened(Ok(held)).await,
        Err("sign_in_required"),
        "work that had begun stops too"
    );
    assert_eq!(home.on_schedule("nobody").await, Err("sign_in_required"));
}
