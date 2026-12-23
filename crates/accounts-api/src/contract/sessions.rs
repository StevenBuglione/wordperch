use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::{DAY, ELSEWHERE, NOW, OTHER, OWNER, READER, SOURCE, held, refused, some};
use crate::Common;
use crate::invitations::Invitations;
use crate::keys::{Input, Keys};
use crate::oidc_sign_in::OidcSignIn;
use crate::owner::{Claim, Owner, SESSION_SECONDS, Stay};
use crate::reader::Reader;

fn reader_key(libraries: Option<&[&str]>) -> Input {
    Input {
        label: "  Reading script  ".to_owned(),
        scopes: vec!["notes:read".to_owned(), "library:read".to_owned()],
        libraries: libraries.map(|l| l.iter().map(|id| (*id).to_owned()).collect()),
        expires_in_days: Some(30),
    }
}

pub fn a_reader_session_grants_its_reader_until_sign_out<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Reader<D> + OidcSignIn<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(
        held("active connection", <A as Reader<D>>::active_connection(db))?.as_deref(),
        Some(SOURCE)
    );
    let token = held("session", <A as OidcSignIn<D>>::reader_session(tx, READER, NOW))?;
    let grant = held("grant", <A as Reader<D>>::grant(db, Some(&token), SOURCE, NOW))?;
    assert_eq!((grant.id.as_str(), grant.name.as_str()), (READER, "Ada"));
    assert_eq!((grant.key, grant.display, grant.renew), (false, false, false));
    let digest = held("session digest", grant.session())?;
    assert_eq!(digest, grant.digest);
    let found = held("for digest", <A as Reader<D>>::for_digest(db, &digest, SOURCE, NOW))?;
    assert_eq!(found.id, READER);
    refused(
        "a digest of the wrong length",
        <A as Reader<D>>::for_digest(db, &[1, 2, 3], SOURCE, NOW),
        "sign_in_required",
    )?;
    assert!(held(
        "current",
        <A as Reader<D>>::still_current(db, &grant, SOURCE, NOW)
    )?);
    refused(
        "grant on another connection",
        <A as Reader<D>>::grant(db, Some(&token), ELSEWHERE, NOW),
        "sign_in_required",
    )?;
    refused(
        "grant without a token",
        <A as Reader<D>>::grant(db, None, SOURCE, NOW),
        "sign_in_required",
    )?;
    refused(
        "grant with a malformed token",
        <A as Reader<D>>::grant(db, Some("short"), SOURCE, NOW),
        "sign_in_required",
    )?;
    let later = NOW + 2 * DAY;
    assert!(held("aged grant", <A as Reader<D>>::grant(db, Some(&token), SOURCE, later))?.renew);
    assert!(held("renew", <A as Reader<D>>::renew(tx, &digest, later))?);
    assert!(
        !held(
            "renewed grant",
            <A as Reader<D>>::grant(db, Some(&token), SOURCE, later)
        )?
        .renew
    );
    assert!(!held("renew again", <A as Reader<D>>::renew(tx, &digest, later))?);
    assert_eq!(
        held("sign out", <A as Reader<D>>::sign_out(tx, &token))?.as_deref(),
        Some(READER)
    );
    assert_eq!(held("sign out again", <A as Reader<D>>::sign_out(tx, &token))?, None);
    refused(
        "grant after sign-out",
        <A as Reader<D>>::grant(db, Some(&token), SOURCE, NOW),
        "sign_in_required",
    )?;
    assert!(!held(
        "current after sign-out",
        <A as Reader<D>>::still_current(db, &grant, SOURCE, NOW)
    )?);
    Ok(())
}

pub fn a_key_grant_has_no_session_digest<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Reader<D> + Keys<D>,
{
    let db: &D::Conn = tx;
    let created = held(
        "create",
        <A as Keys<D>>::create(tx, Some(READER), &reader_key(Some(&["1"])), NOW),
    )?;
    let grant = held(
        "key grant",
        <A as Reader<D>>::grant(db, Some(&created.secret), SOURCE, NOW),
    )?;
    assert_eq!((grant.id.as_str(), grant.name.as_str()), (READER, "Ada"));
    assert_eq!((grant.key, grant.renew), (true, false));
    assert_eq!(grant.key_libraries, Some(vec!["1".to_owned()]));
    refused("session of a key grant", grant.session(), "Required value was null.")?;
    assert!(held(
        "current",
        <A as Reader<D>>::still_current(db, &grant, SOURCE, NOW)
    )?);
    refused(
        "key grant on another connection",
        <A as Reader<D>>::grant(db, Some(&created.secret), ELSEWHERE, NOW),
        "sign_in_required",
    )?;
    held("revoke", <A as Keys<D>>::revoke(tx, Some(READER), &created.key.id, NOW))?;
    refused(
        "grant of a revoked key",
        <A as Reader<D>>::grant(db, Some(&created.secret), SOURCE, NOW),
        "sign_in_required",
    )?;
    let owner_key = Input {
        label: OWNER.to_owned(),
        scopes: vec!["admin".to_owned()],
        ..reader_key(None)
    };
    let owner = held("create an owner key", <A as Keys<D>>::create(tx, None, &owner_key, NOW))?;
    let owner_access = held(
        "owner access",
        <A as Keys<D>>::authenticate(db, &owner.secret, None, NOW, false),
    )?;
    assert!(some("owner access", owner_access)?.owner());
    refused(
        "grant of an owner key",
        <A as Reader<D>>::grant(db, Some(&owner.secret), SOURCE, NOW),
        "sign_in_required",
    )?;
    refused(
        "an owner key limited to libraries",
        <A as Keys<D>>::create(
            tx,
            None,
            &Input {
                libraries: Some(vec!["1".to_owned()]),
                ..owner_key
            },
            NOW,
        ),
        "invalid_api_key",
    )?;
    Ok(())
}

pub fn a_key_is_created_used_and_revoked<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Keys<D> + Common<D>,
{
    let db: &D::Conn = tx;
    let created = held(
        "create",
        <A as Keys<D>>::create(tx, Some(READER), &reader_key(Some(&["1", " 1 ", "2"])), NOW),
    )?;
    let key = &created.key;
    assert_eq!(key.label, "Reading script");
    assert_eq!(key.scopes, ["library:read", "notes:read"]);
    assert_eq!(key.libraries, Some(vec!["1".to_owned(), "2".to_owned()]));
    assert_eq!(key.expires_at, Some(NOW + 30 * DAY));
    assert!(created.secret.ends_with(&key.hint));
    assert_eq!((key.revoked_at, key.expired, key.uses), (None, false, 0));
    assert!(<A as Keys<D>>::token_shaped(&created.secret));
    assert!(!<A as Common<D>>::token_shaped(&created.secret));
    let header = format!("Bearer {}", created.secret);
    assert_eq!(<A as Keys<D>>::bearer(&header), Some(created.secret.as_str()));
    assert_eq!(<A as Keys<D>>::scope_for("GET", "/api/v2/books"), Some("library:read"));
    assert_eq!(<A as Keys<D>>::scope_for("GET", "/api/v2/me/keys"), None);
    let admin = Input {
        scopes: vec!["admin".to_owned()],
        ..reader_key(None)
    };
    refused(
        "a reader key with the admin scope",
        <A as Keys<D>>::create(tx, Some(READER), &admin, NOW),
        "invalid_api_key",
    )?;
    let used = NOW + 60;
    let access = some(
        "access",
        held(
            "authenticate",
            <A as Keys<D>>::authenticate(db, &created.secret, Some(SOURCE), used, true),
        )?,
    )?;
    assert_eq!(access.principal.as_deref(), Some(READER));
    assert_eq!(
        (
            access.may(Some("notes:read")),
            access.may(Some("notes:write")),
            access.owner()
        ),
        (true, false, false)
    );
    assert!(
        held(
            "without a connection",
            <A as Keys<D>>::authenticate(db, &created.secret, None, used, false)
        )?
        .is_none()
    );
    held(
        "log use",
        <A as Keys<D>>::log_use(db, &access, "GET", "/api/v2/books", 200, used),
    )?;
    let listed = held("list", <A as Keys<D>>::list(db, Some(READER), used))?.keys;
    let first = some("listed key", listed.first())?;
    assert_eq!((listed.len(), first.uses, first.last_used_at), (1, 1, Some(used)));
    assert_eq!(some("recent use", first.recent.first())?.path, "/api/v2/books");
    assert!(
        held("other keys", <A as Keys<D>>::list(db, Some(OTHER), used))?
            .keys
            .is_empty()
    );
    refused(
        "revoke as another reader",
        <A as Keys<D>>::revoke(tx, Some(OTHER), &key.id, used),
        "api_key_not_found",
    )?;
    held("revoke", <A as Keys<D>>::revoke(tx, Some(READER), &key.id, used + 60))?;
    let revoked = held("list after revoke", <A as Keys<D>>::list(db, Some(READER), used + 60))?.keys;
    assert_eq!(some("revoked key", revoked.first())?.revoked_at, Some(used + 60));
    assert!(
        held(
            "authenticate a revoked key",
            <A as Keys<D>>::authenticate(db, &created.secret, Some(SOURCE), used + 60, false)
        )?
        .is_none()
    );
    Ok(())
}

pub fn an_invitation_needs_an_owner_session<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Invitations<D> + Owner<D> + OidcSignIn<D> + Common<D> + crate::local::Local<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(held("owner", <A as Owner<D>>::name(db))?.as_deref(), Some(OWNER));
    refused(
        "independent enrollment needs an owner",
        <A as crate::local::Local<D>>::invite(tx, None, Some("Newcomer"), None, NOW),
        "owner_required",
    )?;
    refused(
        "no profile without a credential",
        <A as crate::local::Local<D>>::profile(db, None, NOW),
        "sign_in_required",
    )?;
    refused(
        "invite without an owner session",
        <A as Invitations<D>>::invite(tx, None, SOURCE, "Newcomer", NOW),
        "owner_required",
    )?;
    assert_eq!(
        held(
            "claim",
            <A as Owner<D>>::claim(tx, &"c".repeat(43), "Other", Stay::Brief, NOW)
        )?,
        Claim::Unavailable
    );
    let session = some(
        "owner session",
        held("owner session", <A as OidcSignIn<D>>::owner_session(tx, NOW))?,
    )?;
    assert_eq!(
        held(
            "owner for session",
            <A as Owner<D>>::for_session(db, Some(&session), NOW)
        )?
        .as_deref(),
        Some(OWNER)
    );
    assert_eq!(
        held(
            "expired owner session",
            <A as Owner<D>>::for_session(db, Some(&session), NOW + SESSION_SECONDS)
        )?,
        None
    );
    assert_eq!(
        held("no owner session", <A as Owner<D>>::for_session(db, None, NOW))?,
        None
    );
    let first = held(
        "invite",
        <A as Invitations<D>>::invite(tx, Some(&session), SOURCE, "Newcomer", NOW),
    )?;
    assert!(first.expires_at > NOW);
    assert!(<A as Common<D>>::token_shaped(&first.code));
    let second = held(
        "invite again",
        <A as Invitations<D>>::invite(tx, Some(&session), SOURCE, "Newcomer", NOW + 1),
    )?;
    assert_ne!(first.code, second.code);
    refused(
        "invite on another connection",
        <A as Invitations<D>>::invite(tx, Some(&session), ELSEWHERE, "Newcomer", NOW),
        "source_changed",
    )?;
    Ok(())
}
