use rusqlite::params;
use wordperch_accounts::admin_trust::{
    self, APPROVAL_SECONDS, ApprovalState, Decision, Ended, LOCKED_SECONDS, MAX_FAILURES, OPEN_SECONDS, Proof,
    REFUSED_SECONDS,
};
use wordperch_accounts::devices::{self, Session};
use wordperch_accounts::{Error, local, owner, reader};
use wordperch_accounts_api::passkeys::Confirmed;
use wordperch_crypto::tokens::verifier;
use wordperch_store::Store;

use super::{NOW, PASSWORD, arrived, count, enrolled, store};

const CODE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEW_PASSWORD: &str = "A different color of paper.";

pub(super) fn owner_signs_in(store: &Store, recovery: bool) -> String {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO bootstrap_challenge VALUES(1,?,?,0,?) ON CONFLICT(singleton) DO UPDATE SET
                 verifier=excluded.verifier,expiry=excluded.expiry,recovery=excluded.recovery,attempts=0",
                params![verifier(CODE).as_slice(), NOW + 900, recovery],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    match store
        .write(|tx| owner::claim(tx, CODE, "Owner", owner::Stay::Remembered, NOW))
        .unwrap()
    {
        owner::Claim::Success(session) => session,
        other @ (owner::Claim::Invalid | owner::Claim::Unavailable | owner::Claim::RateLimited) => {
            unreachable!("claim failed: {other:?}")
        }
    }
}

fn nobody_administers(store: &Store) {
    store
        .write(|tx| {
            tx.execute("DELETE FROM admin_account", [])?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

struct Home {
    _dir: tempfile::TempDir,
    store: Store,
    owner: String,
    phone: String,
    secret: String,
    recovery: String,
    principal: String,
}

pub(super) fn confirmed(principal: &str, token: &str) -> Confirmed {
    Confirmed {
        principal: principal.to_owned(),
        session: verifier(token),
    }
}

fn home() -> Home {
    let (dir, store) = store();
    let owner = owner_signs_in(&store, false);
    let (phone, recovery) = enrolled(&store, "ada");
    let principal = arrived(&store, &phone, "phone", "Ada\u{2019}s iPhone").principal;
    let secret = store
        .write(|tx| {
            let here = confirmed(&principal, &phone);
            admin_trust::link(tx, Some(&owner), Some(&phone), &here, true, NOW)
        })
        .unwrap()
        .unwrap();
    Home {
        _dir: dir,
        store,
        owner,
        phone,
        secret,
        recovery,
        principal,
    }
}

impl Home {
    fn open(&self, token: &str, proof: Proof<'_>, at: i64) -> Result<String, Error> {
        admin_trust::open(&self.store, Some(token), proof, false, at).map(|opened| opened.session)
    }

    fn is_owner(&self, session: &str, at: i64) -> bool {
        self.store
            .read(|db| owner::for_session(db, Some(session), at))
            .unwrap()
            .is_some()
    }

    fn second_phone(&self) -> String {
        let token = local::login(&self.store, "ada", PASSWORD, NOW).unwrap();
        arrived(&self.store, &token, "phone", "New phone");
        token
    }

    fn ask(&self, token: &str, at: i64) -> Result<admin_trust::Approval, Error> {
        self.store.write(|tx| admin_trust::ask(tx, Some(token), at))
    }

    fn finish(&self, token: &str, id: &str, at: i64) -> Result<Option<String>, Error> {
        self.store
            .write(|tx| admin_trust::finish(tx, Some(token), id, true, at))
    }

    fn decide(&self, token: &str, id: &str, decision: Decision<'_>, at: i64) -> Result<Option<Ended>, Error> {
        admin_trust::decide(&self.store, Some(token), id, decision, at)
    }

    fn secret(&self) -> Proof<'_> {
        Proof::DeviceSecret(&self.secret)
    }
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result {
        Err(Error::Failure(code)) => code,
        other => unreachable!("expected a refusal: {other:?}"),
    }
}

#[test]
fn a_linked_phone_opens_administration_with_its_secret_or_the_password_for_an_hour() {
    let home = home();
    assert_eq!(
        home.store.read(admin_trust::linked_accounts).unwrap(),
        std::slice::from_ref(&home.principal)
    );
    assert_eq!(home.store.read(admin_trust::account).unwrap().as_deref(), Some("ada"));
    let first = home.open(&home.phone, home.secret(), NOW).unwrap();
    assert!(home.is_owner(&first, NOW + OPEN_SECONDS - 1));
    assert!(!home.is_owner(&first, NOW + OPEN_SECONDS));
    let second = home.open(&home.phone, Proof::Password(PASSWORD), NOW).unwrap();
    assert!(home.is_owner(&second, NOW));
    assert!(!home.is_owner(&first, NOW), "a device holds one owner session");
    let renewed = admin_trust::open(&home.store, Some(&home.phone), Proof::Password(PASSWORD), true, NOW).unwrap();
    let fresh = renewed.device_secret.unwrap();
    assert_eq!(code(home.open(&home.phone, home.secret(), NOW)), "admin_proof_rejected");
    home.open(&home.phone, Proof::DeviceSecret(&fresh), NOW).unwrap();
}

#[test]
fn only_the_owner_can_link_and_only_one_account() {
    let home = home();
    let (bob, _) = enrolled(&home.store, "bob");
    let bobs = home.store.read(|db| local::profile(db, Some(&bob), NOW)).unwrap().id;
    let here = confirmed(&bobs, &bob);
    let link = |owner: Option<&str>, token: Option<&str>| {
        home.store
            .write(|tx| admin_trust::link(tx, owner, token, &here, true, NOW))
    };
    assert_eq!(code(link(None, Some(&bob))), "owner_required");
    assert_eq!(code(link(Some(&bob), Some(&bob))), "owner_required");
    assert_eq!(code(link(Some(&home.owner), None)), "sign_in_required");
    assert_eq!(code(link(Some(&home.owner), Some(&bob))), "admin_linked_elsewhere");
    assert_eq!(
        home.store.read(admin_trust::linked_accounts).unwrap(),
        std::slice::from_ref(&home.principal)
    );
}

#[test]
fn linking_needs_the_password_confirmed_in_the_same_sign_in() {
    let home = home();
    nobody_administers(&home.store);
    let second = home.second_phone();
    let confirm = |token: &str, password: &str| admin_trust::confirm_password(&home.store, Some(token), password, NOW);
    assert_eq!(code(confirm(&home.phone, "not the password")), "admin_proof_rejected");
    let elsewhere = confirm(&second, PASSWORD).unwrap();
    let link = |confirmed: &Confirmed| {
        home.store
            .write(|tx| admin_trust::link(tx, Some(&home.owner), Some(&home.phone), confirmed, true, NOW))
    };
    assert_eq!(code(link(&elsewhere)), "admin_proof_rejected");
    assert_eq!(count(&home.store, "SELECT count(*) FROM admin_account"), 0);
    link(&confirm(&home.phone, PASSWORD).unwrap()).unwrap();
}

#[test]
fn a_reader_who_is_not_linked_never_gets_administration() {
    let home = home();
    let (bob, _) = enrolled(&home.store, "bob");
    arrived(&home.store, &bob, "phone", "Bob\u{2019}s phone");
    for proof in [Proof::Password(PASSWORD), home.secret()] {
        assert_eq!(code(home.open(&bob, proof, NOW)), "permission_denied");
    }
    let confirmed = Confirmed {
        principal: home.principal.clone(),
        session: verifier(&home.phone),
    };
    assert_eq!(
        code(home.open(&bob, Proof::Passkey(&confirmed), NOW)),
        "permission_denied"
    );
    assert_eq!(code(home.ask(&bob, NOW)), "permission_denied");
    let access = home.store.read(|db| admin_trust::access(db, Some(&bob), NOW)).unwrap();
    assert!(!access.linked && !access.trusted && !access.can_ask);
    let waiting = home.store.read(|db| admin_trust::waiting(db, Some(&bob), NOW));
    assert_eq!(code(waiting), "permission_denied");
    let request = home.ask(&home.second_phone(), NOW).unwrap();
    for decision in [Decision::Approve(home.secret()), Decision::Refuse, Decision::SignOut] {
        assert_eq!(code(home.decide(&bob, &request.id, decision, NOW)), "permission_denied");
    }
    assert_eq!(code(home.finish(&bob, &request.id, NOW)), "permission_denied");
}

#[test]
fn another_sign_in_of_the_admin_is_not_trusted_even_with_the_password_or_a_copied_secret() {
    let home = home();
    let second = home.second_phone();
    for proof in [Proof::Password(PASSWORD), home.secret()] {
        assert_eq!(code(home.open(&second, proof, NOW)), "admin_device_not_trusted");
    }
    let elsewhere = Confirmed {
        principal: home.principal.clone(),
        session: verifier(&second),
    };
    assert_eq!(
        code(home.open(&home.phone, Proof::Passkey(&elsewhere), NOW)),
        "admin_proof_rejected"
    );
    let here = Confirmed {
        principal: home.principal.clone(),
        session: verifier(&home.phone),
    };
    home.open(&home.phone, Proof::Passkey(&here), NOW).unwrap();
}

#[test]
fn a_tv_or_an_api_key_can_never_link_step_up_or_ask() {
    let home = home();
    let second = home.second_phone();
    arrived(&home.store, &second, "tv", "Living room");
    let key = format!("wpk_{}", "k".repeat(43));
    for token in [second.as_str(), key.as_str()] {
        let link = home.store.write(|tx| {
            let here = confirmed(&home.principal, token);
            admin_trust::link(tx, Some(&home.owner), Some(token), &here, true, NOW)
        });
        assert!(["permission_denied", "sign_in_required"].contains(&code(link)));
        assert!(["permission_denied", "sign_in_required"].contains(&code(home.ask(token, NOW))));
        assert!(["permission_denied", "sign_in_required"].contains(&code(home.open(token, home.secret(), NOW))));
    }
}

#[test]
fn five_wrong_attempts_lock_the_device_and_a_right_one_clears_the_count() {
    let home = home();
    let wrong = |at| home.open(&home.phone, Proof::Password("not the password"), at);
    for _ in 1..MAX_FAILURES {
        assert_eq!(code(wrong(NOW)), "admin_proof_rejected");
    }
    home.open(&home.phone, home.secret(), NOW).unwrap();
    for _ in 0..MAX_FAILURES {
        assert_eq!(code(wrong(NOW)), "admin_proof_rejected");
    }
    assert_eq!(code(home.open(&home.phone, home.secret(), NOW)), "admin_locked");
    let later = NOW + LOCKED_SECONDS;
    assert_eq!(code(home.open(&home.phone, home.secret(), later - 1)), "admin_locked");
    assert_eq!(code(wrong(later)), "admin_proof_rejected");
    home.open(&home.phone, home.secret(), later).unwrap();
}

#[test]
fn a_new_phone_is_approved_once_from_a_trusted_one() {
    let home = home();
    let second = home.second_phone();
    let request = home.ask(&second, NOW).unwrap();
    assert_eq!(home.ask(&second, NOW + 1).unwrap(), request);
    let waiting = home
        .store
        .read(|db| admin_trust::waiting(db, Some(&home.phone), NOW))
        .unwrap();
    let shown = waiting.first().unwrap();
    assert_eq!(
        (shown.device.as_deref(), shown.account.as_str(), shown.requested_at),
        (Some("New phone"), "ada", NOW)
    );
    assert_eq!(code(home.finish(&second, &request.id, NOW)), "admin_approval_waiting");
    let approve_own = home.decide(&second, &request.id, Decision::Approve(Proof::Password(PASSWORD)), NOW);
    assert_eq!(code(approve_own), "admin_device_not_trusted");
    let unproven = home.decide(
        &home.phone,
        &request.id,
        Decision::Approve(Proof::Password("wrong")),
        NOW,
    );
    assert_eq!(code(unproven), "admin_proof_rejected");
    home.decide(&home.phone, &request.id, Decision::Approve(home.secret()), NOW)
        .unwrap();
    let third = home.second_phone();
    assert_eq!(code(home.finish(&third, &request.id, NOW)), "admin_approval_expired");
    let secret = home.finish(&second, &request.id, NOW).unwrap().unwrap();
    assert_eq!(code(home.finish(&second, &request.id, NOW)), "admin_approval_expired");
    home.open(&second, Proof::DeviceSecret(&secret), NOW).unwrap();
    assert_eq!(
        code(home.open(&third, Proof::DeviceSecret(&secret), NOW)),
        "admin_device_not_trusted"
    );
}

#[test]
fn an_approval_expires_and_a_refusal_has_to_wait() {
    let home = home();
    let second = home.second_phone();
    let request = home.ask(&second, NOW).unwrap();
    let late = NOW + APPROVAL_SECONDS;
    let approve = |id: &str, at| home.decide(&home.phone, id, Decision::Approve(home.secret()), at);
    assert_eq!(code(approve(&request.id, late)), "admin_approval_expired");
    let again = home.ask(&second, late).unwrap();
    assert_ne!(again.id, request.id);
    approve(&again.id, late).unwrap();
    assert_eq!(
        code(home.finish(&second, &again.id, late + APPROVAL_SECONDS)),
        "admin_approval_expired"
    );
    let refused_at = late + APPROVAL_SECONDS;
    let refused = home.ask(&second, refused_at).unwrap();
    home.decide(&home.phone, &refused.id, Decision::Refuse, refused_at)
        .unwrap();
    assert_eq!(code(approve(&refused.id, refused_at)), "admin_approval_expired");
    assert_eq!(
        code(home.finish(&second, &refused.id, refused_at)),
        "admin_approval_refused"
    );
    assert_eq!(code(home.ask(&second, refused_at + 1)), "admin_approval_refused");
    let access = home
        .store
        .read(|db| admin_trust::access(db, Some(&second), refused_at))
        .unwrap();
    assert_eq!(access.approval.unwrap().state, ApprovalState::Refused);
    home.ask(&second, refused_at + REFUSED_SECONDS).unwrap();
}

#[test]
fn it_is_not_me_signs_the_asking_phone_out() {
    let home = home();
    let second = home.second_phone();
    let request = home.ask(&second, NOW).unwrap();
    let ended = home.decide(&home.phone, &request.id, Decision::SignOut, NOW).unwrap();
    assert_eq!(
        ended,
        Some(Ended {
            principal: home.principal.clone(),
            session: verifier(&second)
        })
    );
    assert_eq!(
        home.store.read(|db| devices::session(db, &second, NOW)).unwrap(),
        Session::SignedOutRemotely
    );
    assert_eq!(count(&home.store, "SELECT count(*) FROM admin_approval"), 0);
}

#[test]
fn trust_and_open_administration_end_with_the_sign_in() {
    type End = fn(&Home);
    let ends: [End; 6] = [
        |home| {
            home.store.write(|tx| reader::sign_out(tx, &home.phone)).unwrap();
        },
        |home| {
            home.store.write(|tx| local::revoke(tx, &home.phone, NOW)).unwrap();
        },
        |home| {
            local::recover(&home.store, "ada", &home.recovery, NEW_PASSWORD, NOW).unwrap();
        },
        |home| {
            nobody_administers(&home.store);
        },
        |home| {
            let devices = home
                .store
                .read(|db| admin_trust::trusted(db, Some(&home.phone), NOW))
                .unwrap();
            let phone = devices.first().unwrap();
            assert!(phone.current);
            home.store
                .write(|tx| admin_trust::distrust(tx, Some(&home.phone), &phone.id, NOW))
                .unwrap();
        },
        |home| {
            owner_signs_in(&home.store, true);
        },
    ];
    for end in ends {
        let home = home();
        let opened = home.open(&home.phone, home.secret(), NOW).unwrap();
        home.ask(&home.second_phone(), NOW).unwrap();
        assert!(home.is_owner(&opened, NOW));
        end(&home);
        assert!(!home.is_owner(&opened, NOW));
        assert!(home.open(&home.phone, home.secret(), NOW).is_err());
        for table in ["admin_trusted_device", "admin_session_device", "admin_approval"] {
            assert_eq!(
                count(&home.store, &format!("SELECT count(*) FROM {table}")),
                0,
                "{table}"
            );
        }
    }
}

#[test]
fn an_expired_sign_in_closes_administration_before_it_is_removed() {
    let home = home();
    let opened = home.open(&home.phone, home.secret(), NOW).unwrap();
    home.store
        .write(|tx| {
            tx.execute(
                "UPDATE reader_session SET expiry=? WHERE verifier=?",
                params![NOW + 10, verifier(&home.phone).as_slice()],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    assert!(home.is_owner(&opened, NOW + 9));
    assert!(!home.is_owner(&opened, NOW + 10));
}

#[test]
fn a_device_without_a_secret_needs_an_account_password() {
    let (_dir, store) = store();
    let owner = owner_signs_in(&store, false);
    let token = "t".repeat(43);
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://kavita.test');
                 INSERT INTO library_active_source VALUES(1,'c1');
                 INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                 VALUES('r1','c1','7','Reader',x'01',1);",
            )?;
            tx.execute(
                "INSERT INTO reader_session VALUES(?,'r1',?)",
                params![verifier(&token).as_slice(), NOW + 1000],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    assert_eq!(
        code(admin_trust::confirm_password(&store, Some(&token), "", NOW)),
        "admin_needs_password"
    );
    let here = confirmed("r1", &token);
    let link = |secret| store.write(|tx| admin_trust::link(tx, Some(&owner), Some(&token), &here, secret, NOW));
    assert_eq!(code(link(false)), "admin_needs_password");
    assert_eq!(count(&store, "SELECT count(*) FROM admin_account"), 0);
    let secret = link(true).unwrap().unwrap();
    let guess = admin_trust::open(&store, Some(&token), Proof::Password(""), false, NOW);
    assert_eq!(code(guess), "admin_proof_rejected");
    admin_trust::open(&store, Some(&token), Proof::DeviceSecret(&secret), false, NOW).unwrap();
}

#[test]
fn a_code_counts_for_the_reader_who_entered_it_unless_someone_else_is_the_admin() {
    let home = home();
    let (bob, _) = enrolled(&home.store, "bob");
    arrived(&home.store, &bob, "phone", "Bob\u{2019}s phone");
    let redeemer = |token: Option<&str>, at| {
        home.store
            .read(|db| admin_trust::redeemer(db, token, at))
            .unwrap()
            .map(|who| (who.principal, who.session))
    };
    let ada = Some((home.principal.clone(), verifier(&home.phone)));
    assert_eq!(redeemer(Some(&home.phone), NOW), ada);
    assert_eq!(redeemer(Some(&bob), NOW), None, "another account is the admin");
    nobody_administers(&home.store);
    assert_eq!(redeemer(Some(&bob), NOW).unwrap().1, verifier(&bob));
    let tv = home.second_phone();
    arrived(&home.store, &tv, "tv", "Living room");
    for nobody in [None, Some(tv.as_str()), Some(home.owner.as_str()), Some("short")] {
        assert_eq!(redeemer(nobody, NOW), None);
    }
    home.store.write(|tx| reader::sign_out(tx, &bob)).unwrap();
    assert_eq!(redeemer(Some(&bob), NOW), None);
}
