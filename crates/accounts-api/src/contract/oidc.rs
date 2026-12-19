use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;
use wordperch_crypto::{Aead, Keyset, aad};

use super::{
    CHECK, CONFIRMED, EMAIL, INACTIVE, ISSUER, NOW, OTHER, OWNER, READER, SIGN_IN, SOURCE, SUBJECT, held, identity,
    refused, some,
};
use crate::identity::{Change, Environment, Identity, SecretChange};
use crate::oidc::Logout;
use crate::oidc_sign_in::{OidcSignIn, PENDING_SECONDS, Started};
use crate::owner::Owner;
use crate::owner_readers::OwnerReaders;
use crate::provider_sessions::{ProviderSessions, SignIn};
use crate::reader::Reader;

const SEALED: &[u8] = b"sealed-refresh";
const NOTHING_DUE: [(String, String, String, Vec<u8>); 0] = [];
const CALLBACK: &str = "https://reader.example.test";

fn logout(sid: &str, jti: &str) -> Logout {
    Logout {
        issuer: ISSUER.to_owned(),
        subject: Some(SUBJECT.to_owned()),
        sid: Some(sid.to_owned()),
        jti: jti.to_owned(),
        expires_at: NOW + 600,
    }
}

pub fn a_pending_sign_in_is_taken_once_with_its_binding<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: OidcSignIn<D>,
{
    let binding = "b".repeat(43);
    let start = |state: &str, now: i64| {
        held(
            "start",
            <A as OidcSignIn<D>>::start(
                tx,
                Started {
                    state,
                    binding: &binding,
                    code_verifier: "code-verifier",
                    nonce: "nonce",
                    principal: Some(READER),
                },
                now,
            ),
        )
    };
    let take = |state: &str, binding: Option<&str>, now: i64| {
        held("take", <A as OidcSignIn<D>>::take(tx, state, binding, now))
    };
    start("state-1", NOW)?;
    let pending = some("pending", take("state-1", Some(&binding), NOW + 1)?)?;
    assert_eq!(
        (
            pending.code_verifier.as_str(),
            pending.nonce.as_str(),
            pending.principal.as_deref()
        ),
        ("code-verifier", "nonce", Some(READER))
    );
    assert!(take("state-1", Some(&binding), NOW + 1)?.is_none());
    start("state-2", NOW)?;
    assert!(take("state-2", Some(&"c".repeat(43)), NOW + 1)?.is_none());
    assert!(take("state-2", Some(&binding), NOW + 1)?.is_none());
    start("state-3", NOW)?;
    assert!(take("state-3", None, NOW + 1)?.is_none());
    start("state-4", NOW)?;
    assert!(take("state-4", Some(&binding), NOW + PENDING_SECONDS)?.is_none());
    Ok(())
}

pub fn a_provider_identity_links_to_one_reader<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: OidcSignIn<D> + OwnerReaders<D>,
{
    let db: &D::Conn = tx;
    let ada = identity(SUBJECT, None, &["readers", "admins"]);
    assert!(held(
        "link",
        <A as OidcSignIn<D>>::link(tx, READER, &ada, "reader", NOW)
    )?);
    assert!(!held(
        "link to another reader",
        <A as OidcSignIn<D>>::link(tx, OTHER, &ada, "reader", NOW)
    )?);
    assert!(held("linked", <A as OwnerReaders<D>>::oidc_linked(db, READER))?);
    assert!(!held("other linked", <A as OwnerReaders<D>>::oidc_linked(db, OTHER))?);
    assert_eq!(
        held(
            "reader for",
            <A as OidcSignIn<D>>::reader_for(tx, &ada, "reader", NOW + 1)
        )?
        .as_deref(),
        Some(READER)
    );
    assert_eq!(
        held("link of", <A as OidcSignIn<D>>::link_of(db, READER, ISSUER))?,
        Some((NOW, Some(NOW + 1)))
    );
    assert_eq!(
        held("last groups", <A as OwnerReaders<D>>::last_groups(db, READER))?,
        ["admins", "readers"]
    );
    assert!(held(
        "set email",
        <A as OwnerReaders<D>>::set_sign_in_email(tx, OTHER, Some(EMAIL), NOW)
    )?);
    let bo = identity("subject-bo", Some(EMAIL), &[]);
    assert_eq!(
        held(
            "reader by email",
            <A as OidcSignIn<D>>::reader_for(tx, &bo, "reader", NOW)
        )?
        .as_deref(),
        Some(OTHER)
    );
    let stranger = identity("subject-stranger", None, &[]);
    assert_eq!(
        held(
            "a stranger",
            <A as OidcSignIn<D>>::reader_for(tx, &stranger, "reader", NOW)
        )?,
        None
    );
    held("unlink", <A as OidcSignIn<D>>::unlink(tx, READER))?;
    assert_eq!(
        held(
            "link of after unlink",
            <A as OidcSignIn<D>>::link_of(db, READER, ISSUER)
        )?,
        None
    );
    assert!(!held(
        "linked after unlink",
        <A as OwnerReaders<D>>::oidc_linked(db, READER)
    )?);
    refused(
        "a session for an inactive reader",
        <A as OidcSignIn<D>>::reader_session(tx, INACTIVE, NOW),
        "oidc_reader_inactive",
    )?;
    Ok(())
}

pub fn a_provider_logout_ends_its_sign_ins<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: ProviderSessions<D> + OidcSignIn<D> + Reader<D>,
{
    let db: &D::Conn = tx;
    let token = held("session", <A as OidcSignIn<D>>::reader_session(tx, READER, NOW))?;
    let ada = identity(SUBJECT, None, &[]);
    held(
        "record",
        <A as ProviderSessions<D>>::record(
            tx,
            SignIn {
                id: SIGN_IN,
                identity: &ada,
                role: "reader",
                principal: Some(READER),
                reader_token: Some(&token),
                owner_token: None,
                sealed: None,
            },
            NOW,
            CONFIRMED,
        ),
    )?;
    let grant = |now: i64| <A as Reader<D>>::grant(db, Some(&token), SOURCE, now);
    held("grant inside the window", grant(NOW + CONFIRMED - 1))?;
    refused("grant past the window", grant(NOW + CONFIRMED), "sign_in_required")?;
    assert_eq!(
        held(
            "logout of another sid",
            <A as ProviderSessions<D>>::logout(tx, &logout("sid-other", "jti-1"), NOW)
        )?,
        0
    );
    held("grant after another logout", grant(NOW))?;
    assert_eq!(
        held(
            "logout",
            <A as ProviderSessions<D>>::logout(tx, &logout("sid-1", "jti-2"), NOW)
        )?,
        1
    );
    refused("grant after logout", grant(NOW), "sign_in_required")?;
    assert_eq!(
        held(
            "replayed logout",
            <A as ProviderSessions<D>>::logout(tx, &logout("sid-1", "jti-2"), NOW)
        )?,
        0
    );
    Ok(())
}

pub fn a_due_sign_in_is_confirmed_or_rejected<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: ProviderSessions<D> + OidcSignIn<D> + Reader<D> + Owner<D>,
{
    let db: &D::Conn = tx;
    let token = held("session", <A as OidcSignIn<D>>::reader_session(tx, READER, NOW))?;
    let owner = some(
        "owner session",
        held("owner session", <A as OidcSignIn<D>>::owner_session(tx, NOW))?,
    )?;
    held(
        "record",
        <A as ProviderSessions<D>>::record(
            tx,
            SignIn {
                id: SIGN_IN,
                identity: &identity(SUBJECT, None, &[]),
                role: "administrator",
                principal: Some(READER),
                reader_token: Some(&token),
                owner_token: Some(&owner),
                sealed: Some(SEALED),
            },
            NOW,
            CONFIRMED,
        ),
    )?;
    let due = |now: i64| -> Result<Vec<_>, String> {
        Ok(
            held("due", <A as ProviderSessions<D>>::due(tx, now, CHECK, CONFIRMED, 10))?
                .into_iter()
                .map(|d| (d.id, d.subject, d.role, d.sealed))
                .collect(),
        )
    };
    assert_eq!(due(NOW + CHECK - 1)?, NOTHING_DUE);
    assert_eq!(
        due(NOW + CHECK)?,
        [(
            SIGN_IN.to_owned(),
            SUBJECT.to_owned(),
            "administrator".to_owned(),
            SEALED.to_vec()
        )]
    );
    assert_eq!(
        held("owner", <A as Owner<D>>::for_session(db, Some(&owner), NOW + CHECK))?.as_deref(),
        Some(OWNER)
    );
    held(
        "confirm as a reader",
        <A as ProviderSessions<D>>::confirmed(tx, SIGN_IN, "reader", None, NOW + CHECK, CONFIRMED),
    )?;
    assert_eq!(
        held(
            "owner after the role changed",
            <A as Owner<D>>::for_session(db, Some(&owner), NOW + CHECK)
        )?,
        None
    );
    assert_eq!(due(NOW + CHECK)?, NOTHING_DUE);
    let grant = |now: i64| <A as Reader<D>>::grant(db, Some(&token), SOURCE, now);
    held("grant inside the renewed window", grant(NOW + CHECK + CONFIRMED - 1))?;
    assert_eq!(due(NOW + 2 * CHECK)?.len(), 1);
    held("unrefreshable", <A as ProviderSessions<D>>::unrefreshable(tx, SIGN_IN))?;
    assert_eq!(due(NOW + 2 * CHECK)?, NOTHING_DUE);
    held("grant of an unrefreshable sign-in", grant(NOW + 2 * CHECK))?;
    held("reject", <A as ProviderSessions<D>>::rejected(tx, SIGN_IN))?;
    refused("grant after rejection", grant(NOW + 2 * CHECK), "sign_in_required")?;
    Ok(())
}

fn save_provider<'c, D, A>(tx: &D::Tx<'c>, env: &Environment, aead: &Aead) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Identity<D>,
{
    let db: &D::Conn = tx;
    let key = Some(aead);
    let change = |issuer: &str| Change {
        issuer: issuer.to_owned(),
        client_id: "wordperch".to_owned(),
        client_secret: Some("synthetic-secret".to_owned()),
        name: "Home sign-in".to_owned(),
        role_claim: "groups".to_owned(),
        admin_groups: vec!["admins".to_owned()],
        reader_groups: vec!["readers".to_owned()],
    };
    let wrong = held(
        "check",
        <A as Identity<D>>::check(db, env, key, change("ftp://id.example.test")),
    )?;
    assert_eq!(wrong.err(), Some("oidc_misconfigured"));
    let checked = held(
        "checked",
        held("check", <A as Identity<D>>::check(db, env, key, change(ISSUER)))?,
    )?;
    assert_eq!(checked.secret, SecretChange::Set);
    let sealed = held("seal", aead.encrypt(b"synthetic-secret", aad::OIDC_CLIENT_SECRET))?;
    held("save", <A as Identity<D>>::save(tx, &checked, Some(&sealed), NOW))?;
    Ok(())
}

pub fn provider_settings_round_trip_through_check_and_save<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Identity<D>,
{
    let db: &D::Conn = tx;
    let env = Environment {
        callback_base: CALLBACK.to_owned(),
        ..Environment::default()
    };
    let aead = held("key", held("keyset", Keyset::generate())?.aead())?;
    let key = Some(&aead);
    let blank = held("setup", <A as Identity<D>>::setup(db, &env, key))?;
    assert_eq!(
        (blank.source, blank.password_sign_in, blank.has_secret),
        (None, true, false)
    );
    assert_eq!(
        held(
            "password off without a provider",
            <A as Identity<D>>::set_password_sign_in(tx, &env, key, false)
        )?,
        Err("oidc_required")
    );
    save_provider::<D, A>(tx, &env, &aead)?;
    let settings = some(
        "provider",
        held("provider", <A as Identity<D>>::provider(db, &env, key))?,
    )?;
    assert_eq!(
        (
            settings.issuer.as_str(),
            settings.client_id.as_str(),
            settings.name.as_str()
        ),
        (ISSUER, "wordperch", "Home sign-in")
    );
    assert_eq!(settings.client_secret.as_deref(), Some("synthetic-secret"));
    assert_eq!(settings.redirect_uri, format!("{CALLBACK}/api/v2/auth/oidc/callback"));
    assert_eq!(settings.admin_roles, ["admins"]);
    assert_eq!(settings.reader_roles, ["readers"]);
    assert!(held("provider without the key", <A as Identity<D>>::provider(db, &env, None))?.is_none());
    let saved = held("setup after save", <A as Identity<D>>::setup(db, &env, None))?;
    assert_eq!((saved.source, saved.has_secret), (Some("admin"), true));
    assert_eq!(saved.issuer.as_deref(), Some(ISSUER));
    held(
        "password off",
        held(
            "password off",
            <A as Identity<D>>::set_password_sign_in(tx, &env, key, false),
        )?,
    )?;
    assert!(!held(
        "password sign-in",
        <A as Identity<D>>::password_sign_in(db, &env, key)
    )?);
    assert_eq!(
        held("remove without password sign-in", <A as Identity<D>>::remove(tx, &env))?,
        Err("password_sign_in_required")
    );
    held(
        "password on",
        held(
            "password on",
            <A as Identity<D>>::set_password_sign_in(tx, &env, key, true),
        )?,
    )?;
    held("remove", held("remove", <A as Identity<D>>::remove(tx, &env))?)?;
    assert!(held("provider after remove", <A as Identity<D>>::provider(db, &env, key))?.is_none());
    assert_eq!(
        held("setup after remove", <A as Identity<D>>::setup(db, &env, key))?.source,
        None
    );
    assert_eq!(
        <A as Identity<D>>::normal_email(" Ada@Example.TEST ").as_deref(),
        Some(EMAIL)
    );
    assert_eq!(<A as Identity<D>>::normal_email("a@b"), None);
    Ok(())
}
