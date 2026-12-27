use std::fs;

use serde_json::{Value, json};
use wordperch_store::now;
use wordperch_updates_api::{
    Asks, Back, Change, Fault, Kind, Offer, Phase, REQUEST_FILE, Request, STATE_FILE, STATE_FORMAT, State,
};

use super::{night, viewed};
use crate::api::signed_in::tests::{From, House};

const NEXT: &str = "1.2.0-9-aaaaaaaaaaaa";
const BEFORE: &str = "1.0.0-7-bbbbbbbbbbbb";
const HOUR: i64 = 60 * 60;
const PATHS: [(&str, &str); 3] = [
    ("POST", "admin/server-update"),
    ("POST", "admin/server-update/back"),
    ("PUT", "admin/server-update/automatic"),
];

struct Managed(House);

fn state() -> State {
    State {
        format: STATE_FORMAT,
        source: true,
        looked_at: Some(now()),
        offer: Some(Offer {
            release: NEXT.to_owned(),
            version: "1.2.0".to_owned(),
            whats_new: vec!["Words are found faster.".to_owned()],
            failed: false,
        }),
        back: Some(Back {
            release: BEFORE.to_owned(),
            version: "1.0.0".to_owned(),
            since: 1_700_000_000,
            keeps_writing: false,
        }),
        ..State::default()
    }
}

fn at_night(day: i64) -> i64 {
    let offset = i64::from(wordperch_core::java::system_offset(1_900_000_000));
    1_900_022_400 - offset + day * 24 * HOUR + 2 * HOUR
}

impl Managed {
    fn new(state: &State) -> Self {
        let managed = Self(House::beside(&["updates"]));
        managed.tells(state);
        managed
    }

    fn tells(&self, state: &State) {
        let file = self.0.state().join("updates").join(STATE_FILE);
        fs::write(file, serde_json::to_vec(state).unwrap()).unwrap();
    }

    fn left(&self) -> Option<Request> {
        let file = self.0.state().join("updates").join(REQUEST_FILE);
        fs::read(file).ok().map(|text| Request::read(&text).unwrap())
    }

    async fn asks(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let reply = self.0.call(method, path, &self.0.owner, body).await;
        (reply.status, reply.body)
    }

    async fn sleeps_through(&self, at: i64) -> bool {
        self.tells(&State {
            looked_at: Some(at),
            ..state()
        });
        night::round(&self.0.server, viewed(&self.0.server).await, at * 1000).await
    }
}

#[tokio::test]
async fn an_admin_starts_an_update_and_the_request_names_only_the_version() {
    let managed = Managed::new(&state());
    let (status, shown) = managed.asks("GET", "admin/server-update", Value::Null).await;
    assert_eq!((status, &shown["install"]), (200, &json!("managed")));
    assert_eq!((&shown["latest"], &shown["newer"]), (&json!("1.2.0"), &json!(true)));
    assert_eq!(shown["whatsNew"], json!(["Words are found faster."]));
    assert_eq!(shown["automatic"], true);
    assert_eq!(managed.left(), None);

    let (status, begun) = managed
        .asks("POST", "admin/server-update", json!({"version": "1.2.0"}))
        .await;
    assert_eq!((status, &begun["change"]["state"]), (202, &json!("asked")), "{begun}");
    let left = managed.left().unwrap();
    assert_eq!(
        (left.asks, left.release.as_deref(), left.automatic),
        (Asks::Update, Some(NEXT), false)
    );
    let (status, refused) = managed
        .asks("POST", "admin/server-update/back", json!({"version": "1.0.0"}))
        .await;
    assert_eq!((status, &refused["code"]), (409, &json!("busy")));

    managed.tells(&State {
        change: Some(Change {
            request: Some(left.id),
            kind: Kind::Update,
            version: "1.2.0".to_owned(),
            phase: Phase::WentBack,
            percent: 0,
            automatic: false,
            at: 1_700_000_100,
            problem: Some(Fault {
                code: "rehearsal_failed".to_owned(),
                cause: "It didn't start.".to_owned(),
                needs_person: false,
            }),
            returned: 0,
        }),
        ..state()
    });
    let (_, shown) = managed.asks("GET", "admin/server-update", Value::Null).await;
    assert_eq!(shown["change"]["state"], "wentBack");
    assert_eq!(shown["change"]["problem"]["code"], "rehearsal_failed");
    assert_eq!(shown["change"]["returned"], Value::Null);
}

#[tokio::test]
async fn the_page_hears_how_much_is_back_after_updating_again() {
    let done = br#"{"format":1,"change":{"request":null,"kind":"update","version":"1.2.0","phase":"done","percent":100,
        "automatic":false,"at":1700000100,"problem":null,"returned":3}}"#;
    let managed = Managed::new(&State::read(done).unwrap());
    let (_, shown) = managed.asks("GET", "admin/server-update", Value::Null).await;
    assert_eq!(shown["change"]["returned"], 3);
}

#[tokio::test]
async fn an_admin_goes_back_to_the_version_the_page_showed() {
    let managed = Managed::new(&state());
    let path = "admin/server-update/back";
    let (status, refused) = managed.asks("POST", path, json!({"version": "0.9.0"})).await;
    assert_eq!((status, &refused["code"]), (409, &json!("version_changed")));
    assert_eq!(managed.left(), None);
    let (status, _) = managed.asks("POST", path, json!({"version": "1.0.0"})).await;
    assert_eq!(status, 202);
    let left = managed.left().unwrap();
    assert_eq!((left.asks, left.release.as_deref()), (Asks::Back, Some(BEFORE)));
}

#[tokio::test]
async fn a_request_can_say_nothing_but_a_version() {
    let managed = Managed::new(&state());
    for (body, status) in [
        (json!({"version": "9.9.9"}), 409),
        (json!({"version": NEXT}), 409),
        (json!({"version": "/tmp/evil.tar"}), 409),
        (json!({"version": "1.2.0", "file": "/tmp/evil.tar"}), 400),
        (json!({"version": "1.2.0", "address": "https://evil.example"}), 400),
        (json!({"version": "1.2.0", "command": "sh"}), 400),
        (json!({}), 400),
    ] {
        let (got, answer) = managed.asks("POST", "admin/server-update", body.clone()).await;
        assert_eq!(got, status, "{body}: {answer}");
        assert_eq!(managed.left(), None, "{body}");
    }
}

#[tokio::test]
async fn a_reader_an_old_session_a_key_and_another_site_start_nothing() {
    let managed = Managed::new(&state());
    let house = &managed.0;
    let bob = house.enroll("bob", From::App("phone", "Bob")).await;
    let key = house.owner_key().await;
    for (method, path) in PATHS {
        for cookie in [bob.as_str(), ""] {
            let body = json!({"version": "1.2.0"});
            let reply = house.call(method, path, cookie, body).await;
            assert_eq!(
                (reply.status, &reply.body["code"]),
                (403, &json!("owner_required")),
                "{path}"
            );
        }
        assert_eq!(house.with_key(&key, method, path, "").await, 403, "{path}");
        assert_eq!(house.elsewhere(method, path, &house.owner).await.status, 403, "{path}");
    }
    house
        .db
        .execute("UPDATE admin_session SET expiry=?", [now() - 1])
        .unwrap();
    for (method, path) in PATHS {
        let reply = house
            .call(method, path, &house.owner, json!({"version": "1.2.0"}))
            .await;
        assert_eq!(reply.status, 403, "{path}");
    }
    assert_eq!(managed.left(), None);
    assert!(!managed.0.state().join("updates/automatic.json").exists());
}

#[tokio::test]
async fn a_server_without_a_manager_or_a_source_says_so() {
    let house = House::new();
    let version = json!({"version": "1.2.0"});
    for (method, path) in PATHS {
        let body = if method == "PUT" {
            json!({"on": false})
        } else {
            version.clone()
        };
        let reply = house.call(method, path, &house.owner, body).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (409, &json!("updates_elsewhere")),
            "{path}"
        );
    }
    let by_hand = Managed::new(&State {
        source: false,
        offer: None,
        ..state()
    });
    let (_, shown) = by_hand.asks("GET", "admin/server-update", Value::Null).await;
    assert_ne!(shown["install"], "managed");
    assert_eq!(shown["automatic"], Value::Null);
    let (status, _) = by_hand
        .asks("POST", "admin/server-update/back", json!({"version": "1.0.0"}))
        .await;
    assert_eq!(status, 202, "the version before is still kept");
}

#[tokio::test]
async fn a_quiet_night_updates_the_server_unless_someone_turned_that_off() {
    let managed = Managed::new(&state());
    assert!(!managed.sleeps_through(at_night(1) + 10 * HOUR).await, "not by day");
    assert!(managed.sleeps_through(at_night(1)).await);
    let left = managed.left().unwrap();
    assert_eq!((left.asks, left.automatic), (Asks::Update, true));

    let off = Managed::new(&state());
    let (status, shown) = off
        .asks("PUT", "admin/server-update/automatic", json!({"on": false}))
        .await;
    assert_eq!((status, &shown["automatic"]), (200, &json!(false)));
    assert!(!off.sleeps_through(at_night(1)).await);
    assert_eq!(off.left(), None);
}

#[tokio::test]
async fn an_update_at_night_waits_for_reading_calls_streams_and_work() {
    let managed = Managed::new(&state());
    let (house, at) = (&managed.0, at_night(1));
    let server = &house.server;
    house.db.pragma_update(None, "foreign_keys", false).unwrap();

    let call = server.activity.talk();
    assert!(!managed.sleeps_through(at).await, "a call, or a book being sent");
    drop(call);

    let job = "INSERT INTO server_job(id,kind,subject,title,state,position,created_at)
               VALUES('b','backup','','Back up the server','running',1,1)";
    house.db.execute(job, []).unwrap();
    assert!(!managed.sleeps_through(at).await, "a backup is running");
    house.db.execute("UPDATE server_job SET state='done'", []).unwrap();

    let restoring = Managed::new(&state());
    let backups = &restoring.0.server.backups;
    backups.begin(restoring.0.state(), "a-backup").unwrap();
    assert!(!restoring.sleeps_through(at).await, "a backup is being restored");

    let reading =
        "INSERT INTO reading_evidence_writer(principal_id,edition_id,href,epoch,server_epoch,session_verifier,
                     checkpoint_revision,next_offset,last_end,last_recorded_ms,expires_ms)
                   VALUES('ada','e','one.xhtml','epoch','server',x'00',1,0,0,?1,?1)";
    house.db.execute(reading, [(at - HOUR / 2) * 1000]).unwrap();
    assert!(!managed.sleeps_through(at).await, "somebody is reading");
    assert_eq!(managed.left(), None);
    assert!(managed.sleeps_through(at + HOUR).await);
}

#[tokio::test]
async fn a_version_that_failed_here_is_not_tried_again_at_night_and_the_admin_hears_of_it() {
    let managed = Managed::new(&state());
    let mut failed = state();
    failed.looked_at = Some(at_night(1));
    failed.offer.as_mut().unwrap().failed = true;
    failed.change = Some(Change {
        request: None,
        kind: Kind::Update,
        version: "1.2.0".to_owned(),
        phase: Phase::WentBack,
        percent: 0,
        automatic: true,
        at: 1_700_000_100,
        problem: None,
        returned: 0,
    });
    managed.tells(&failed);
    let view = viewed(&managed.0.server).await;
    assert_eq!(view.failed_by_itself().unwrap().version, "1.2.0");
    assert!(!night::round(&managed.0.server, view, at_night(1) * 1000).await);
    assert_eq!(managed.left(), None);
}
