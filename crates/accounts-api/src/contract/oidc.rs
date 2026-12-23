use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;
use wordperch_crypto::{Aead, Keyset, aad};

use super::{
    CHECK, CONFIRMED, ISSUER, NOW, OTHER, READER, SIGN_IN, SOURCE, SUBJECT, UNFINISHED, held, identity, reader_session,
    refused, some,
};
use crate::identity::{Change, Environment, Identity, SecretChange};
use crate::oidc::{Identity as Who, Logout};
use crate::oidc_sign_in::{OidcSignIn, PENDING_SECONDS, Started};
use crate::outside::{Linking, Opening, OutsideIdentity};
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

pub fn a_provider_identity_opens_only_the_account_it_was_linked_to<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: OutsideIdentity<D> + OwnerReaders<D>,
{
    let db: &D::Conn = tx;
    let ada = identity(SUBJECT, &["readers", "admins"]);
    let link = |reader: &str, who: &Who| held("link", <A as OutsideIdentity<D>>::link(tx, reader, who, "reader", NOW));
    let open = |who: &Who| held("open", <A as OutsideIdentity<D>>::open(tx, who, "reader", NOW + 1));
    assert!(matches!(open(&ada)?, Opening::NotLinked));
    assert_eq!(link(READER, &ada)?, Linking::Linked);
    assert_eq!(link(OTHER, &ada)?, Linking::InUse);
    assert_eq!(link(UNFINISHED, &identity("subject-cy", &[]))?, Linking::AccountNeeded);
    assert!(held("linked", <A as OwnerReaders<D>>::oidc_linked(db, READER))?);
    assert!(!held("other linked", <A as OwnerReaders<D>>::oidc_linked(db, OTHER))?);
    assert!(matches!(open(&ada)?, Opening::Opened { principal, .. } if principal == READER));
    let link_of = |issuer: &str| held("link of", <A as OutsideIdentity<D>>::link_of(db, READER, issuer));
    assert_eq!(link_of(ISSUER)?, Some((NOW, Some(NOW + 1))));
    assert_eq!(
        held("last groups", <A as OwnerReaders<D>>::last_groups(db, READER))?,
        ["admins", "readers"]
    );
    let elsewhere = Who {
        issuer: "https://another.example.test".to_owned(),
        ..ada.clone()
    };
    assert!(matches!(open(&elsewhere)?, Opening::NotLinked));
    held("unlink", <A as OutsideIdentity<D>>::unlink(tx, READER))?;
    assert_eq!(link_of(ISSUER)?, None);
    assert!(matches!(open(&ada)?, Opening::NotLinked));
    Ok(())
}

pub fn a_provider_logout_ends_its_sign_ins<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: ProviderSessions<D> + OutsideIdentity<D> + Reader<D>,
{
    let db: &D::Conn = tx;
    let token = reader_session::<D, A>(tx, READER)?;
    let ada = identity(SUBJECT, &[]);
    held(
        "record",
        <A as ProviderSessions<D>>::record(
            tx,
            SignIn {
                id: SIGN_IN,
                identity: &ada,
                role: "reader",
                principal: READER,
                token: &token,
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
    A: ProviderSessions<D> + OutsideIdentity<D> + Reader<D>,
{
    let db: &D::Conn = tx;
    let token = reader_session::<D, A>(tx, READER)?;
    held(
        "record",
        <A as ProviderSessions<D>>::record(
            tx,
            SignIn {
                id: SIGN_IN,
                identity: &identity(SUBJECT, &[]),
                role: "administrator",
                principal: READER,
                token: &token,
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
    held(
        "confirm as a reader",
        <A as ProviderSessions<D>>::confirmed(tx, SIGN_IN, "reader", None, NOW + CHECK, CONFIRMED),
    )?;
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
    assert_eq!((blank.source, blank.has_secret), (None, false));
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
    held("remove", held("remove", <A as Identity<D>>::remove(tx, &env))?)?;
    assert!(held("provider after remove", <A as Identity<D>>::provider(db, &env, key))?.is_none());
    assert_eq!(
        held("setup after remove", <A as Identity<D>>::setup(db, &env, key))?.source,
        None
    );
    Ok(())
}
