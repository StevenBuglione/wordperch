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
            display::approve(tx, "r1", &code.id, &code.code, NOW)?;
            display::redeem(tx, &code.id, &code.proof, NOW)
        })
        .unwrap()
        .1;
    assert_eq!(who(&store, TABLET).as_deref(), Some("r1"));
    finish(&store, PHONE).unwrap();
    assert_eq!(who(&store, PHONE).as_deref(), Some("r1"), "the same sign-in goes on");
    assert_eq!(who(&store, TABLET), None, "an earlier sign-in elsewhere ends");
    assert!(reader::signed_in(&store, Some(TABLET), false, NOW).is_err());
    assert_eq!(
        reader::signed_in(&store, Some(PHONE), false, NOW).unwrap().id,
        "r1",
        "the library stays connected"
    );
    store.read(|db| display::current(db, &tv, NOW)).unwrap();
    assert!(matches!(finish(&store, PHONE), Err(Error::Failure("account_exists"))));
    assert!(matches!(
        finish(&store, TABLET),
        Err(Error::Failure("sign_in_required"))
    ));
    let again = local::login(&store, "ada", PHRASE, NOW + 1).unwrap();
    assert_eq!(who(&store, &again).as_deref(), Some("r1"));
}

#[test]
fn an_earlier_session_that_outlived_its_account_opens_nothing_and_is_swept() {
    let (_dir, store) = store();
    reader_with_session(&store, PHONE, NOW + 900);
    finish(&store, PHONE).unwrap();
    older_session(&store, TABLET);
    assert_eq!(who(&store, TABLET), None);
    assert!(reader::signed_in(&store, Some(TABLET), false, NOW).is_err());
    assert_eq!(store.write(local::end_replaced_sessions).unwrap(), 1);
    assert_eq!(store.write(local::end_replaced_sessions).unwrap(), 0);
    assert_eq!(who(&store, PHONE).as_deref(), Some("r1"));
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
                "INSERT INTO admin_account(singleton,principal_id,linked_at) VALUES(1,'r1',?)",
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
    finish(&store, PHONE).unwrap();
    assert_eq!(who(&store, PHONE).as_deref(), Some("r1"));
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
