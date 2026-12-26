use super::{issue, reader_with_session, signed_in_owner, store};
use wordperch_accounts::outside::{self, Linking, Opening};
use wordperch_accounts::owner::{self, Claim};
use wordperch_accounts::{Error, admin_trust, display, local, oidc::Identity, provider_sessions, reader};
use wordperch_accounts_api::local::{Enrollment, NewAccount};
use wordperch_crypto::tokens::verifier;
use wordperch_store::Store;

const NOW: i64 = 1_800_000;
const PHRASE: &str = "The sun sets at the airport.";
const PHONE: &str = "ppppppppppppppppppppppppppppppppppppppppppp";
const TABLET: &str = "ttttttttttttttttttttttttttttttttttttttttttt";

fn older_session(store: &Store, token: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO reader_session VALUES(?,'r1',?)",
                rusqlite::params![verifier(token).as_slice(), NOW + 900],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

fn who(store: &Store, token: &str) -> Option<String> {
    store
        .read(|db| local::profile(db, Some(token), NOW + 20))
        .ok()
        .map(|grant| grant.id)
}

fn finish(store: &Store, token: &str) -> wordperch_accounts::Result<String> {
    local::finish(
        store,
        NewAccount {
            token,
            username: "ada",
            password: PHRASE,
        },
        NOW,
    )
}

fn redeem(store: &Store, username: &str, invitation: &str, reader_session: Option<&str>) -> Option<String> {
    local::enroll(
        store,
        Enrollment {
            username,
            password: PHRASE,
            invitation,
            reader_session,
        },
        NOW,
    )
    .ok()
    .map(|enrolled| enrolled.token)
}

fn provider(subject: &str) -> Identity {
    Identity {
        issuer: "https://id.example.test".into(),
        subject: subject.into(),
        role: Some("reader"),
        sid: None,
        refresh_token: None,
        groups: Vec::new(),
    }
}

#[test]
fn a_library_reader_finishes_an_account_and_keeps_this_device_and_their_tv() {
    let (_dir, store) = store();
    reader_with_session(&store, PHONE, NOW + 900);
    older_session(&store, TABLET);
    let tv = store
        .write(|tx| {
            let code = display::create(tx, "TV", NOW)?;
            display::approve(tx, "r1", &code.id, &code.code, super::NOTHING, NOW)?;
            display::redeem(tx, &code.id, &code.proof, NOW)
        })
        .unwrap()
        .1;
    assert_eq!(who(&store, TABLET).as_deref(), Some("r1"));
    finish(&store, PHONE).unwrap();
    assert_eq!(who(&store, PHONE).as_deref(), Some("r1"), "the same sign-in goes on");
    assert_eq!(
        who(&store, TABLET).as_deref(),
        Some("r1"),
        "their other device stays signed in"
    );
    assert_eq!(reader::signed_in(&store, Some(TABLET), false, NOW).unwrap().id, "r1");
    assert_eq!(
        reader::signed_in(&store, Some(PHONE), false, NOW).unwrap().id,
        "r1",
        "the library stays connected"
    );
    store.read(|db| display::current(db, &tv, NOW)).unwrap();
    assert!(matches!(finish(&store, PHONE), Err(Error::Failure("account_exists"))));
    assert!(matches!(finish(&store, TABLET), Err(Error::Failure("account_exists"))));
    let again = local::login(&store, "ada", PHRASE, NOW + 1).unwrap();
    assert_eq!(who(&store, &again).as_deref(), Some("r1"));
}

#[test]
fn an_update_keeps_the_phone_of_someone_who_already_had_an_account() {
    let (_dir, store) = store();
    reader_with_session(&store, PHONE, NOW + 900);
    finish(&store, PHONE).unwrap();
    older_session(&store, TABLET);
    assert_eq!(who(&store, TABLET), None);
    assert!(reader::signed_in(&store, Some(TABLET), false, NOW).is_err());
    assert_eq!(store.write(local::keep_earlier_sessions).unwrap(), 1);
    assert_eq!(store.write(local::keep_earlier_sessions).unwrap(), 0);
    for device in [PHONE, TABLET] {
        assert_eq!(who(&store, device).as_deref(), Some("r1"));
        assert_eq!(reader::signed_in(&store, Some(device), false, NOW).unwrap().id, "r1");
    }
}

fn trust(store: &Store, token: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT OR IGNORE INTO admin_account(principal_id,linked_at) VALUES('r1',?)",
                [NOW],
            )?;
            tx.execute(
                "INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at) VALUES(?,x'01',?)",
                rusqlite::params![verifier(token).as_slice(), NOW],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

fn trusted(store: &Store, token: &str) -> bool {
    store
        .read(|db| admin_trust::access(db, Some(token), NOW))
        .unwrap()
        .trusted
}

#[test]
fn an_update_keeps_every_sign_in_and_its_trust_as_they_were() {
    for (account_session, username) in [(true, true), (false, true), (false, false)] {
        for trust_it in [true, false] {
            let case = format!("account session {account_session}, username {username}, trusted {trust_it}");
            let (_dir, store) = store();
            reader_with_session(&store, PHONE, NOW + 900);
            if username {
                finish(&store, PHONE).unwrap();
            }
            let device = if account_session { PHONE } else { TABLET };
            if !account_session {
                older_session(&store, TABLET);
            }
            if trust_it {
                trust(&store, device);
            }
            store.write(local::keep_earlier_sessions).unwrap();
            assert_eq!(who(&store, device).as_deref(), Some("r1"), "{case}");
            assert_eq!(trusted(&store, device), trust_it, "{case}");
            if !username {
                finish(&store, PHONE).unwrap();
                assert_eq!(
                    who(&store, device).as_deref(),
                    Some("r1"),
                    "{case}, username chosen elsewhere"
                );
                assert_eq!(trusted(&store, device), trust_it, "{case}, username chosen elsewhere");
            }
        }
    }
}

#[test]
fn an_older_app_is_sent_to_the_web_page_while_someone_has_no_username() {
    let (_dir, store) = store();
    assert!(!store.read(local::unnamed).unwrap(), "nobody reads here yet");
    reader_with_session(&store, PHONE, NOW + 900);
    assert!(store.read(local::unnamed).unwrap());
    finish(&store, PHONE).unwrap();
    assert!(!store.read(local::unnamed).unwrap());
}

#[test]
fn a_signed_out_reader_gets_back_with_the_admins_code_once() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    reader_with_session(&store, PHONE, NOW + 900);
    let invite = |username: Option<&str>, existing: Option<&str>| {
        store.write(|tx| local::invite(tx, Some(&admin), username, existing, NOW))
    };
    let newcomer = invite(Some("bob"), None).unwrap().code;
    let bob = redeem(&store, "bob", &newcomer, None).unwrap();
    store.write(|tx| reader::sign_out(tx, PHONE)).unwrap();
    let code = invite(Some("ada"), Some("r1")).unwrap().code;
    assert_eq!(redeem(&store, "bob", &code, None), None, "the code names its reader");
    assert_eq!(
        redeem(&store, "ada", &code, Some(&bob)),
        None,
        "another reader is signed in"
    );
    let ada = redeem(&store, "ada", &code, None).unwrap();
    assert_eq!(who(&store, &ada).as_deref(), Some("r1"));
    assert_eq!(redeem(&store, "ada", &code, None), None, "spent");
    assert_ne!(who(&store, &bob).as_deref(), Some("r1"));
}

#[test]
fn a_code_for_a_reader_who_lost_everything_replaces_every_way_in() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    reader_with_session(&store, PHONE, NOW + 900);
    finish(&store, PHONE).unwrap();
    let invited = store
        .write(|tx| local::invite(tx, Some(&admin), None, Some("r1"), NOW))
        .unwrap();
    assert_eq!(invited.username, "ada");
    let fresh = redeem(&store, "ada", &invited.code, None).unwrap();
    assert_eq!(who(&store, &fresh).as_deref(), Some("r1"));
    assert_eq!(who(&store, PHONE), None);
}

#[test]
fn an_admin_with_only_the_server_computer_gets_back_in() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    reader_with_session(&store, PHONE, NOW + 900);
    finish(&store, PHONE).unwrap();
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',?)",
                [NOW],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let protected = store.write(|tx| local::invite(tx, Some(&admin), None, Some("r1"), NOW));
    assert!(matches!(protected, Err(Error::Failure("admin_account_protected"))));
    store
        .write(|tx| {
            tx.execute("DELETE FROM reader_session", [])?;
            tx.execute("DELETE FROM admin_session", [])?;
            Ok::<_, Error>(())
        })
        .unwrap();
    issue(&store, true, NOW);
    let claimed = store
        .write(|tx| owner::claim(tx, super::CODE, "Owner", owner::Stay::Brief, NOW))
        .unwrap();
    let Claim::Success(owner) = claimed else {
        unreachable!("the server's code opens the server")
    };
    assert_eq!(store.read(admin_trust::linked_accounts).unwrap(), Vec::<String>::new());
    let invited = store
        .write(|tx| local::invite(tx, Some(&owner), None, Some("r1"), NOW))
        .unwrap();
    let back = redeem(&store, &invited.username, &invited.code, None).unwrap();
    assert_eq!(who(&store, &back).as_deref(), Some("r1"));
}

#[test]
fn a_reader_with_only_a_provider_finishes_an_account_and_keeps_that_link() {
    let (_dir, store) = store();
    reader_with_session(&store, PHONE, NOW + 900);
    let mine = provider("mine");
    store
        .write(|tx| {
            for subject in ["mine", "matched-by-email"] {
                tx.execute(
                    "INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,'r1','reader',1)",
                    [if subject == "mine" { "https://id.example.test" } else { "https://old.example.test" }, subject],
                )?;
            }
            provider_sessions::record(
                tx,
                provider_sessions::SignIn {
                    id: "s1",
                    identity: &mine,
                    role: "reader",
                    principal: "r1",
                    token: PHONE,
                    sealed: None,
                },
                NOW,
                3600,
            )
        })
        .unwrap();
    let open = |identity: &Identity| store.write(|tx| outside::open(tx, identity, "reader", NOW)).unwrap();
    assert!(matches!(open(&mine), Opening::AccountNeeded));
    assert_eq!(
        store.write(|tx| outside::link(tx, "r1", &mine, "reader", NOW)).unwrap(),
        Linking::AccountNeeded
    );
    older_session(&store, TABLET);
    let other = "o".repeat(43);
    older_session(&store, &other);
    let elsewhere = Identity {
        issuer: "https://old.example.test".into(),
        ..provider("matched-by-email")
    };
    for (id, identity, token) in [("s2", &mine, TABLET), ("s3", &elsewhere, other.as_str())] {
        store
            .write(|tx| {
                let sign_in = provider_sessions::SignIn {
                    id,
                    identity,
                    role: "reader",
                    principal: "r1",
                    token,
                    sealed: None,
                };
                provider_sessions::record(tx, sign_in, NOW, 3600)
            })
            .unwrap();
    }
    finish(&store, PHONE).unwrap();
    assert_eq!(who(&store, PHONE).as_deref(), Some("r1"));
    assert_eq!(
        who(&store, TABLET).as_deref(),
        Some("r1"),
        "the same outside identity stays"
    );
    assert_eq!(who(&store, &other), None, "one that may have matched an email ends");
    assert!(matches!(open(&mine), Opening::Opened { principal, .. } if principal == "r1"));
    let earlier = Identity {
        issuer: "https://old.example.test".into(),
        ..provider("matched-by-email")
    };
    assert!(matches!(open(&earlier), Opening::NotLinked));
    store.write(|tx| outside::unlink(tx, "r1")).unwrap();
    assert!(matches!(open(&mine), Opening::NotLinked));
    assert!(
        local::login(&store, "ada", PHRASE, NOW + 1).is_ok(),
        "nobody is locked out"
    );
}
