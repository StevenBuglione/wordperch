use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde_json::Value;
use wordperch_testkit::book;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::OWNER;

use crate::api::browse::tests::linked::{bind, connect};
use crate::api::catalog::tests::Shelves;

pub(super) const NONE: &[String] = &[];

impl Shelves {
    pub(super) fn pictured(&self, name: &str, title: &str, owner: Option<&str>) -> String {
        let about = format!("<dc:title>{title}</dc:title><dc:creator>Mara Ellison</dc:creator>");
        self.shelved(name, &book::illustrated(&about, "The lamp is lit at dusk."), owner)
    }

    pub(super) fn turns_the_wall(&self, on: bool) {
        self.change(
            "INSERT OR REPLACE INTO server_setting(name,value) VALUES('sign_in_covers',?)",
            [on.to_string()],
        );
    }

    pub(super) async fn looks_at_every_cover(&self, cookie: &str) {
        for (title, id) in self.books(cookie).await {
            let path = format!("books/{id}/cover");
            let seen = self.house.call("GET", &path, cookie, Value::Null).await.status;
            assert!(matches!(seen, 200 | 404), "{title}: {seen}");
        }
    }

    pub(super) async fn stranger_gets(&self, path: &str) -> (u16, Vec<u8>) {
        let sent = Request::get(format!("/api/v2/{path}")).body(Body::empty()).unwrap();
        let reply = Box::pin(self.house.server.serve(sent)).await.unwrap();
        let status = reply.status().as_u16();
        (status, to_bytes(reply.into_body(), usize::MAX).await.unwrap().to_vec())
    }

    pub(super) async fn stranger_sees(&self) -> Vec<String> {
        let (status, body) = self.stranger_gets("showcase").await;
        assert_eq!(status, 200);
        let told: Value = serde_json::from_slice(&body).unwrap();
        let covers = told["covers"].as_array().unwrap();
        covers.iter().map(|path| path.as_str().unwrap().to_owned()).collect()
    }
}

#[tokio::test]
async fn without_a_kavita_the_shared_folders_are_on_the_sign_in_page_when_the_owner_wants_it() {
    let home = Shelves::new();
    let attic = home.pictured("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.looks_at_every_cover(&ada).await;
    assert_eq!(home.stranger_sees().await, NONE, "the owner didn't ask for it");
    home.turns_the_wall(true);
    home.looks_at_every_cover(&ada).await;
    let covers = home.stranger_sees().await;
    assert_eq!(covers, ["showcase/0"]);
    let (status, picture) = home.stranger_gets(&covers[0]).await;
    assert_eq!((status, picture), (200, b"GIF89a a lantern".to_vec()));
    let overview = home
        .house
        .call("GET", "admin/overview", &home.house.owner, Value::Null)
        .await;
    assert_eq!(overview.body["signInCovers"], 1, "{}", overview.body);

    home.change("UPDATE library_member SET enabled=0 WHERE connection_id=?", [&attic]);
    assert_eq!(home.stranger_sees().await, NONE, "the library is turned off");
    assert_eq!(home.stranger_gets("showcase/0").await.0, 404);
    home.change("UPDATE library_member SET enabled=1 WHERE connection_id=?", [&attic]);
    home.turns_the_wall(false);
    assert_eq!(home.stranger_sees().await, NONE);
    assert_eq!(home.stranger_gets("showcase/0").await.0, 404);
}

#[tokio::test]
async fn beside_a_kavita_the_folders_stay_off_the_sign_in_page() {
    let kavita = FakeKavita::start().unwrap();
    let (home, ()) = Shelves::reaching(|house| {
        std::sync::Arc::get_mut(&mut house.server)
            .unwrap()
            .config
            .identity
            .allow_http = true;
    });
    home.pictured("Attic", "The Lantern Road", None);
    home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.turns_the_wall(true);
    home.looks_at_every_cover(&bea).await;
    assert_eq!(home.stranger_sees().await.len(), 1);
    home.main_library("ada", &kavita, &OWNER);
    assert_eq!(home.stranger_sees().await, NONE);
    assert_eq!(home.stranger_gets("showcase/0").await.0, 404);
    home.looks_at_every_cover(&bea).await;
    assert_eq!(home.stranger_sees().await, NONE);
}

#[tokio::test]
async fn ones_own_books_are_never_on_the_sign_in_page() {
    let home = Shelves::new();
    let ada = home.enroll("ada").await;
    let mine = home.pictured("Mine", "The Paper Boat", Some(&home.id("ada")));
    home.keeps_the_file_of("Mine", &mine);
    home.turns_the_wall(true);
    home.looks_at_every_cover(&ada).await;
    assert_eq!(home.stranger_sees().await, NONE);

    home.change(
        "UPDATE added_library SET shared=1,owner_id=NULL WHERE connection_id=?",
        [&mine],
    );
    home.looks_at_every_cover(&ada).await;
    assert_eq!(home.stranger_sees().await.len(), 1);
    home.change(
        "UPDATE added_library SET shared=0,owner_id=? WHERE connection_id=?",
        [&home.id("ada"), &mine],
    );
    assert_eq!(home.stranger_sees().await, NONE, "it is private again");
    assert_eq!(home.stranger_gets("showcase/0").await.0, 404);
}

#[tokio::test]
async fn a_readers_linked_library_is_never_on_the_sign_in_page() {
    let (home, _north) = Shelves::reaching(connect);
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &OWNER);
    home.turns_the_wall(true);
    home.looks_at_every_cover(&ada).await;
    assert_eq!(home.stranger_sees().await, NONE);
}
