use super::{reader_with_session, signed_in_owner, store};
use wordperch_accounts::{Error, local, oidc_sign_in, owner_readers, reader, upstream};
use wordperch_accounts_api::local::Enrollment;
use wordperch_store::Store;

const NOW: i64 = 1_800_000;
const PHRASE: &str = "The sun sets at the airport.";
const NEW_PHRASE: &str = "A different color of paper.";
const TOKEN: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn invitation(store: &Store, owner: &str, username: &str, reader: Option<&str>) -> String {
    store
        .write(|tx| local::invite(tx, Some(owner), Some(username), reader, NOW))
        .unwrap()
        .code
}

fn request<'a>(username: &'a str, invitation: &'a str, reader_session: Option<&'a str>) -> Enrollment<'a> {
    Enrollment {
        username,
        password: PHRASE,
        invitation,
        reader_session,
    }
}

fn id(store: &Store, token: &str) -> Option<String> {
    match store.read(|db| local::profile(db, Some(token), NOW + 10)) {
        Ok(grant) => Some(grant.id),
        Err(e) => {
            assert!(matches!(e, Error::Failure("sign_in_required")));
            None
        }
    }
}

#[test]
fn two_readers_without_a_source_can_recover_and_revoke_independently() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    let ada = invitation(&store, &admin, "Ada", None);
    let bo = invitation(&store, &admin, "bob", None);
    let first = local::enroll(&store, request("ada", &ada, None), NOW).unwrap();
    let second = local::enroll(&store, request("bob", &bo, None), NOW).unwrap();
    let a = id(&store, &first.token).unwrap();
    let b = id(&store, &second.token).unwrap();
    assert_ne!(a, b);
    assert_eq!(store.read(reader::active_connection).unwrap(), None);
    let readers = store.read(|db| owner_readers::list(db, NOW)).unwrap();
    assert_eq!(readers.readers.len(), 2);
    let other_device = local::login(&store, "ADA", PHRASE, NOW).unwrap();
    assert_eq!(id(&store, &other_device).as_ref(), Some(&a));
    let grant = store.read(|db| local::profile(db, Some(&first.token), NOW)).unwrap();
    assert!(matches!(
        store.read(|db| upstream::of_grant(db, &grant)),
        Err(Error::Failure("sign_in_required"))
    ));
    let login_error = |username| {
        matches!(
            local::login(&store, username, "wrong", NOW),
            Err(Error::Failure("invalid_account_credentials"))
        )
    };
    assert!(login_error("ada"));
    assert!(login_error("absent"));
    assert!(local::recover(&store, "bob", &first.recovery_code, NEW_PHRASE, NOW).is_err());
    let replacement = local::recover(&store, "ada", &first.recovery_code, NEW_PHRASE, NOW + 1).unwrap();
    assert_ne!(replacement, first.recovery_code);
    assert!(local::recover(&store, "ada", &first.recovery_code, PHRASE, NOW + 2).is_err());
    assert_eq!(id(&store, &first.token), None);
    assert_eq!(id(&store, &other_device), None);
    assert!(local::login(&store, "ada", PHRASE, NOW + 2).is_err());
    let fresh = local::login(&store, "ada", NEW_PHRASE, NOW + 3).unwrap();
    assert_eq!(id(&store, &fresh).as_ref(), Some(&a));
    store.write(|tx| local::revoke(tx, &fresh, NOW + 4)).unwrap();
    assert_eq!(id(&store, &fresh), None);
    assert_eq!(id(&store, &second.token), Some(b));
    let oidc = store.write(|tx| oidc_sign_in::reader_session(tx, &a, NOW + 5)).unwrap();
    assert_eq!(id(&store, &oidc), Some(a));
}

#[test]
fn invitations_require_owner_are_named_expiring_and_cannot_be_replayed() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    assert!(matches!(
        store.write(|tx| local::invite(tx, None, Some("Ada"), None, NOW)),
        Err(Error::Failure("owner_required"))
    ));
    let code = invitation(&store, &admin, "Ada", None);
    assert!(local::enroll(&store, request("Ada", &code, None), NOW + 3600).is_err());
    assert!(local::enroll(&store, request("Ben", &code, None), NOW).is_err());
    let weak = Enrollment {
        password: "short",
        ..request("Ada", &code, None)
    };
    assert!(local::enroll(&store, weak, NOW).is_err());
    let answer = local::enroll(&store, request("Ada", &code, None), NOW).unwrap();
    assert!(local::enroll(&store, request("Ada", &code, None), NOW).is_err());
    assert!(
        store
            .write(|tx| local::invite(tx, Some(&admin), Some("ada"), None, NOW))
            .is_err()
    );
    store
        .read(|db| -> wordperch_store::Result<()> {
            let (hash, recovery): (String, Vec<u8>) =
                db.query_row("SELECT password_hash,recovery_verifier FROM reader_account", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
            assert!(hash.starts_with("$argon2id$"));
            assert!(!hash.contains(PHRASE));
            assert_eq!(recovery, wordperch_crypto::tokens::verifier(&answer.recovery_code));
            Ok(())
        })
        .unwrap();
}

#[test]
fn migration_requires_the_target_session_and_keeps_reader_id_after_provider_loss() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    reader_with_session(&store, TOKEN, NOW + 900);
    let code = invitation(&store, &admin, "alice", Some("r1"));
    let other = invitation(&store, &admin, "bob", None);
    let other = local::enroll(&store, request("bob", &other, None), NOW).unwrap();
    assert!(local::enroll(&store, request("alice", &code, None), NOW).is_err());
    assert!(local::enroll(&store, request("alice", &code, Some(&other.token)), NOW).is_err());
    let enrolled = local::enroll(&store, request("alice", &code, Some(TOKEN)), NOW).unwrap();
    assert_eq!(id(&store, &enrolled.token), id(&store, TOKEN));
    let linked = store.read(|db| upstream::scheduled(db, "r1", "c1")).unwrap();
    store.write(|tx| upstream::key_rejected(tx, &linked, NOW + 1)).unwrap();
    assert!(id(&store, TOKEN).is_none());
    assert_eq!(id(&store, &enrolled.token).as_deref(), Some("r1"));
    assert!(
        store
            .read(|db| reader::grant(db, Some(&enrolled.token), "c1", NOW + 1))
            .is_err()
    );
    let token = local::login(&store, "alice", PHRASE, NOW + 2).unwrap();
    assert_eq!(id(&store, &token).as_deref(), Some("r1"));
}

#[test]
fn passkey_ceremonies_require_the_origin_password_and_original_session() {
    use wordperch_accounts::passkeys::Authenticator;
    use wordperch_accounts_api::passkeys::Passkeys as _;
    let (_dir, store) = store();
    let owner = signed_in_owner(&store, NOW);
    let invite = invitation(&store, &owner, "Alex", None);
    let account = local::enroll(&store, request("Alex", &invite, None), NOW).unwrap();
    let keys = Authenticator::default();
    let origin = "https://reader.example.test";
    assert!(keys.challenge("http://reader.example.test", NOW).is_err());
    assert!(keys.register(&store, origin, &account.token, NEW_PHRASE, NOW).is_err());
    let challenge = keys.register(&store, origin, &account.token, PHRASE, NOW).unwrap();
    assert_eq!(challenge.options["rp"]["id"], "reader.example.test");
    assert_eq!(challenge.options["authenticatorSelection"]["residentKey"], "required");
    assert_eq!(
        challenge.options["authenticatorSelection"]["userVerification"],
        "required"
    );
    assert!(
        keys.save(
            &store,
            origin,
            TOKEN,
            wordperch_accounts_api::passkeys::Proof {
                ticket: &challenge.ticket,
                credential: serde_json::Value::Null
            },
            NOW
        )
        .is_err()
    );
    assert!(
        keys.save(
            &store,
            origin,
            &account.token,
            wordperch_accounts_api::passkeys::Proof {
                ticket: &challenge.ticket,
                credential: serde_json::Value::Null
            },
            NOW
        )
        .is_err()
    );
    let login = keys.challenge(origin, NOW).unwrap();
    assert_eq!(login.options["userVerification"], "required");
    assert!(
        keys.authenticate(
            &store,
            "https://other.example.test",
            wordperch_accounts_api::passkeys::Proof {
                ticket: &login.ticket,
                credential: serde_json::Value::Null
            },
            NOW
        )
        .is_err()
    );
    let asked = keys.confirm_challenge(&store, origin, &account.token, NOW).unwrap();
    assert_eq!(asked.options["userVerification"], "required");
    let shown = || wordperch_accounts_api::passkeys::Proof {
        ticket: &asked.ticket,
        credential: serde_json::Value::Null,
    };
    assert!(keys.authenticate(&store, origin, shown(), NOW).is_err());
    assert!(keys.confirm(&store, origin, &account.token, shown(), NOW).is_err());
    assert!(
        keys.confirm_challenge(&store, origin, &"n".repeat(43), NOW).is_err(),
        "only a signed-in reader confirms"
    );
    assert!(keys.clear(&store, &account.token, NEW_PHRASE, NOW).is_err());
    keys.clear(&store, &account.token, PHRASE, NOW).unwrap();
    drop(store.write(|tx| local::revoke(tx, &account.token, NOW + 1)).unwrap());
    assert!(keys.register(&store, origin, &account.token, PHRASE, NOW + 2).is_err());
}

#[test]
fn connecting_a_library_grants_only_books_and_cannot_be_used_to_take_over_a_reader() {
    use wordperch_accounts::{kavita, vault};
    let (_dir, store) = store();
    let (aead, _) = super::recorded_kavita_key();
    let admin = signed_in_owner(&store, NOW);
    reader_with_session(&store, TOKEN, NOW + 900);
    let invite = invitation(&store, &admin, "Alex", None);
    let account = local::enroll(&store, request("Alex", &invite, None), NOW).unwrap();
    let current = || {
        store
            .read(|db| local::profile(db, Some(&account.token), NOW + 10))
            .unwrap()
    };
    let local_id = current().id;
    let connect = |account_id: &str, created: &str, now: i64| {
        let grant = current();
        store.write(|tx| {
            kavita::attach(
                tx,
                &aead,
                &grant,
                kavita::VerifiedLink {
                    connection: "c1",
                    account: kavita::Account {
                        id: account_id,
                        name: "Library alias",
                        created,
                    },
                    key: "synthetic-reader",
                },
                now,
            )
        })
    };
    assert!(connect("7", "original", NOW).is_err());
    connect("8", "original", NOW).unwrap();
    let access = || reader::signed_in(&store, Some(&account.token), false, NOW + 10);
    assert_eq!(access().unwrap().id, local_id);
    let identity = kavita::Account {
        id: "8",
        name: "Library alias",
        created: "original",
    };
    let admission = kavita::Admission {
        invitation: None,
        owner: false,
        open: true,
    };
    assert!(matches!(
        store.write(|tx| kavita::sign_in(tx, &aead, "synthetic-reader", &identity, admission, NOW + 1)),
        Err(Error::Failure("reader_admission_closed"))
    ));
    let handle = store
        .read(|db| vault::statuses(db, &local_id, NOW + 1))
        .unwrap()
        .pop()
        .unwrap()
        .handle;
    store
        .write(|tx| kavita::unlink(tx, &local_id, &handle, NOW + 2))
        .unwrap();
    assert!(access().is_err());
    assert_eq!(current().id, local_id);
    assert!(connect("8", "replacement", NOW + 3).is_err());
    assert!(connect("9", "original", NOW + 3).is_err());
    connect("8", "original", NOW + 4).unwrap();
    assert_eq!(access().unwrap().id, local_id);
    assert_eq!(id(&store, TOKEN).as_deref(), Some("r1"));
}

#[test]
fn local_oidc_requires_an_explicit_link_even_with_a_known_email() {
    let (_dir, store) = store();
    let admin = signed_in_owner(&store, NOW);
    let invite = invitation(&store, &admin, "Rin", None);
    let account = local::enroll(&store, request("Rin", &invite, None), NOW).unwrap();
    let principal = id(&store, &account.token).unwrap();
    let mut identity = wordperch_accounts_api::oidc::Identity {
        issuer: "https://identity.example.test".into(),
        subject: "reader-one".into(),
        email: Some("rin@example.test".into()),
        role: Some("reader"),
        sid: None,
        refresh_token: None,
        groups: Vec::new(),
    };
    store
        .write(|tx| -> wordperch_store::Result<()> {
            assert!(owner_readers::set_sign_in_email(
                tx,
                &principal,
                identity.email.as_deref(),
                NOW
            )?);
            assert!(oidc_sign_in::reader_for(tx, &identity, "reader", NOW)?.is_none());
            assert!(oidc_sign_in::link(tx, &principal, &identity, "reader", NOW)?);
            assert_eq!(oidc_sign_in::reader_for(tx, &identity, "reader", NOW)?, Some(principal));
            identity.subject = "reader-two".into();
            assert!(oidc_sign_in::reader_for(tx, &identity, "reader", NOW)?.is_none());
            identity.subject = "reader-one".into();
            identity.issuer = "https://another.example.test".into();
            assert!(oidc_sign_in::reader_for(tx, &identity, "reader", NOW)?.is_none());
            Ok(())
        })
        .unwrap();
}

#[test]
fn every_removed_passkey_leaves_its_id_behind() {
    use wordperch_accounts::passkeys::Authenticator;
    use wordperch_accounts_api::passkeys::Passkeys as _;
    let (_dir, store) = store();
    let owner = signed_in_owner(&store, NOW);
    let joined = |name: &str| {
        let invite = invitation(&store, &owner, name, None);
        local::enroll(&store, request(name, &invite, None), NOW).unwrap()
    };
    let (ada, bob, cal) = (joined("ada"), joined("bob"), joined("cal"));
    let add = |token: &str, credential: u8| {
        let reader = id(&store, token).unwrap();
        store
            .write(|tx| {
                tx.execute(
                    "INSERT INTO reader_passkey(credential_id,principal_id,origin,record,added_at) VALUES(?,?,'','{}',1)",
                    rusqlite::params![[0xAB, credential].as_slice(), reader],
                )?;
                Ok::<_, Error>(())
            })
            .unwrap();
    };
    add(&ada.token, 1);
    add(&ada.token, 2);
    add(&bob.token, 3);
    add(&cal.token, 4);
    let listed = |sql: &str| -> Vec<String> {
        store
            .read(|db| {
                Ok::<_, Error>(
                    db.prepare(sql)?
                        .query_map([], |row| row.get(0))?
                        .collect::<rusqlite::Result<_>>()?,
                )
            })
            .unwrap()
    };
    let removed = "SELECT action FROM installation_audit WHERE action LIKE 'passkey-removed:%' ORDER BY action";
    Authenticator::default().clear(&store, &ada.token, PHRASE, NOW).unwrap();
    assert_eq!(listed(removed), ["passkey-removed:ab01", "passkey-removed:ab02"]);
    local::recover(&store, "bob", &bob.recovery_code, NEW_PHRASE, NOW).unwrap();
    assert_eq!(listed(removed).last().unwrap(), "passkey-removed:ab03");
    assert_eq!(listed("SELECT lower(hex(credential_id)) FROM reader_passkey"), ["ab04"]);
}
