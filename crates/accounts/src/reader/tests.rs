use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts_api::local::Enrollment;
use wordperch_accounts_api::upstream::{Binding, Upstream as _};
use wordperch_crypto::tink::{Aead, Keyset};
use wordperch_crypto::tokens::verifier;
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::between::change_before;

use super::{Grant, admission, first_source, for_digest, require_current};
use crate::kavita::{self, Account, VerifiedLink};
use crate::owner::{self, Claim};
use crate::upstream::{self, Linked};
use crate::{Accounts, Error, Result, local};

const CODE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PHRASE: &str = "The sun sets at the airport.";
const MEMBER: &str = "member-north";
const MAIN: &str = "c1";
const THEIRS: Account<'_> = Account {
    id: "7",
    name: "ada",
    created: "2024-05-01T12:34:56Z",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meanwhile {
    Refused,
    LinkedAgain,
    TakenAway,
    SignedOut,
}

struct Home {
    file: Vec<u8>,
    aead: Aead,
    token: String,
    connection: &'static str,
    now: i64,
}

struct Admitted {
    grant: Grant,
    link: Linked,
}

fn answered<T>(answer: Result<T>) -> &'static str {
    match answer {
        Ok(_) => "ok",
        Err(Error::Failure(code)) => code,
        Err(other) => panic!("{other}"),
    }
}

fn empty(path: &Path) -> Store {
    let db = Connection::open(path).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES(1,'test-installation');
         INSERT INTO library_connection(id,base_url) VALUES('c1','http://main.test'),('member-north','http://north.test');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at,reader_accounts)
         VALUES('member-north','north','North','kavita',1,X'01',0,1);",
    )
    .unwrap();
    drop(db);
    Store::open(path).unwrap()
}

fn ada(store: &Store, now: i64) -> String {
    let claimed = store.write(|tx| {
        tx.execute(
            "INSERT INTO bootstrap_challenge VALUES(1,?,?,0,0)",
            rusqlite::params![verifier(CODE).as_slice(), now + 900],
        )?;
        owner::claim(tx, CODE, "Owner", owner::Stay::Brief, now)
    });
    let Claim::Success(admin) = claimed.unwrap() else {
        panic!("the server was not claimed");
    };
    let invitation = store
        .write(|tx| local::invite(tx, Some(&admin), Some("ada"), None, now))
        .unwrap();
    let request = Enrollment {
        username: "ada",
        password: PHRASE,
        invitation: &invitation.code,
        reader_session: None,
    };
    local::enroll(store, request, now).unwrap().token
}

impl Home {
    fn new(connection: &'static str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DATABASE_FILE);
        let store = empty(&path);
        let now = wordperch_store::now();
        let home = Self {
            file: Vec::new(),
            aead: Keyset::generate().unwrap().aead().unwrap(),
            token: ada(&store, now),
            connection,
            now,
        };
        let grant = store.read(|db| local::profile(db, Some(&home.token), now)).unwrap();
        store.write(|tx| home.link(tx, &grant, "the first key")).unwrap();
        drop(store);
        let file = std::fs::read(&path).unwrap();
        Self { file, ..home }
    }

    fn link(&self, tx: &rusqlite::Transaction<'_>, grant: &Grant, key: &str) -> Result<()> {
        if self.connection == MEMBER {
            let theirs = Binding {
                source: MEMBER,
                upstream: THEIRS.id,
                name: THEIRS.name,
                created: THEIRS.created,
                secret: key,
                label: None,
            };
            return Accounts::bind(tx, &self.aead, &grant.id, theirs, self.now);
        }
        let link = VerifiedLink {
            connection: MAIN,
            account: THEIRS,
            key,
        };
        kavita::attach(tx, &self.aead, grant, link, self.now)
    }

    fn admitted(&self, db: &Connection) -> Admitted {
        let (grant, source) = admission(db, Some(&self.token), false, self.now).unwrap();
        assert_eq!(source, self.connection);
        let link = upstream::link_for(db, &grant, self.connection, self.now).unwrap();
        Admitted { grant, link }
    }

    fn change(&self, db: &mut Connection, before: &Admitted, meanwhile: Meanwhile) {
        let tx = db.transaction().unwrap();
        match meanwhile {
            Meanwhile::Refused if self.connection == MEMBER => {
                Accounts::reject_member(&tx, MEMBER, &before.link, self.now).unwrap();
            }
            Meanwhile::Refused => upstream::key_rejected(&tx, &before.link, self.now).unwrap(),
            Meanwhile::LinkedAgain => self.link(&tx, &before.grant, "the next key").unwrap(),
            Meanwhile::TakenAway => tx
                .execute_batch(
                    "DELETE FROM library_member_account; DELETE FROM reader_credential;
                     UPDATE library_reader SET active=0;",
                )
                .unwrap(),
            Meanwhile::SignedOut => tx.execute_batch("DELETE FROM reader_session;").unwrap(),
        }
        tx.commit().unwrap();
    }
}

type Asked = fn(&Home, &Connection, &Admitted) -> &'static str;

const ASKED_BY_THE_READER: [(&str, Asked); 5] = [
    ("admission", |home, db, _| {
        answered(
            admission(db, Some(&home.token), false, home.now)
                .and_then(|(grant, source)| upstream::link_for(db, &grant, &source, home.now)),
        )
    }),
    ("first_source", |home, db, before| {
        answered(first_source(db, &before.grant, home.now))
    }),
    ("link_for", |home, db, before| {
        answered(upstream::link_for(db, &before.grant, home.connection, home.now))
    }),
    ("require_current", |home, db, before| {
        answered(require_current(db, &before.grant, home.connection, home.now))
    }),
    ("for_digest", |home, db, before| {
        answered(for_digest(db, &before.grant.digest, home.connection, home.now))
    }),
];

const ASKED_BY_THE_SERVER: [(&str, Asked); 3] = [
    ("first_source_of", |home, db, before| {
        answered(upstream::first_source_of(db, &before.grant.id, home.now))
    }),
    ("scheduled", |home, db, before| {
        answered(upstream::scheduled(db, &before.grant.id, home.connection))
    }),
    ("the link's require_current", |home, db, before| {
        answered(upstream::require_current(db, &before.link, home.connection))
    }),
];

fn landing(home: &Arc<Home>, asked: Asked, meanwhile: Meanwhile, at: usize) -> Option<&'static str> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    std::fs::write(&path, &home.file).unwrap();
    let before = Arc::new(home.admitted(&Connection::open(&path).unwrap()));
    let (other, also) = (Arc::clone(home), Arc::clone(&before));
    let change = move |db: &mut Connection| other.change(db, &also, meanwhile);
    change_before(at, &path, change, |db| asked(home, db, &before)).unwrap()
}

fn every_landing(connection: &'static str, asked: &[(&str, Asked)], allowed: &[(Meanwhile, &[&str])]) {
    let home = Arc::new(Home::new(connection));
    let mut wrong = Vec::new();
    for (name, ask) in asked {
        for (meanwhile, answers) in allowed {
            let told: Vec<_> = (0..).map_while(|at| landing(&home, *ask, *meanwhile, at)).collect();
            assert!(!told.is_empty(), "{name} asks nothing");
            if told.iter().any(|one| !answers.contains(one)) {
                wrong.push(format!("{name}, {meanwhile:?} before each statement: {told:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{connection}\n{}", wrong.join("\n"));
}

const FOR_A_READER: [(Meanwhile, &[&str]); 4] = [
    (Meanwhile::Refused, &["ok", "upstream_key_rejected"]),
    (Meanwhile::LinkedAgain, &["ok", "upstream_unavailable"]),
    (Meanwhile::TakenAway, &["ok", "no_library"]),
    (Meanwhile::SignedOut, &["ok", "sign_in_required"]),
];

const FOR_THE_SERVER: [(Meanwhile, &[&str]); 3] = [
    (Meanwhile::Refused, &["ok", "upstream_key_rejected"]),
    (Meanwhile::LinkedAgain, &["ok", "upstream_unavailable"]),
    (Meanwhile::TakenAway, &["ok", "no_library"]),
];

#[test]
fn a_change_between_any_two_statements_never_signs_a_reader_of_an_added_library_out() {
    every_landing(MEMBER, &ASKED_BY_THE_READER, &FOR_A_READER);
}

#[test]
fn a_change_between_any_two_statements_never_signs_a_reader_of_the_main_library_out() {
    every_landing(MAIN, &ASKED_BY_THE_READER, &FOR_A_READER);
}

#[test]
fn a_change_between_any_two_statements_never_calls_a_background_task_signed_out() {
    every_landing(MEMBER, &ASKED_BY_THE_SERVER, &FOR_THE_SERVER);
    every_landing(MAIN, &ASKED_BY_THE_SERVER, &FOR_THE_SERVER);
}
