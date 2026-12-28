use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::{
    DAY, ELSEWHERE, NOW, OTHER, OWNER, READER, SOURCE, UNFINISHED, held, owner_session, reader_session, refused, some,
};
use crate::Common;
use crate::keys::{Input, Keys};
use crate::local::Local;
use crate::outside::OutsideIdentity;
use crate::owner::{Claim, Owner, SESSION_SECONDS, Stay};
use crate::reader::Reader;
use crate::standing::{Caller, Standing};
use crate::upstream::Upstream;
use wordperch_permissions_api::{Administration, Role, Switches};

fn reader_key(libraries: Option<&[&str]>) -> Input {
    Input {
        label: "  Reading script  ".to_owned(),
        scopes: vec!["notes:read".to_owned(), "library:read".to_owned()],
        libraries: libraries.map(|l| l.iter().map(|id| (*id).to_owned()).collect()),
        expires_in_days: Some(30),
    }
}

pub fn work_without_a_session_opens_only_a_current_readers_libraries<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Reader<D> + Upstream<D>,
{
    let db: &D::Conn = tx;
    for (reader, remains, sources) in [
        (READER, true, vec![SOURCE.to_owned()]),
        (UNFINISHED, false, Vec::new()),
        ("nobody", false, Vec::new()),
    ] {
        let found = held("sources", <A as Upstream<D>>::sources_of(db, reader, NOW))?;
        assert_eq!(found, sources, "{reader}");
        let still = held("still a reader", <A as Reader<D>>::still_a_reader(db, reader))?;
        assert_eq!(still, remains, "{reader}");
        let first = <A as Upstream<D>>::first_source_of(db, reader, NOW);
        match found.first() {
            Some(library) => assert_eq!(&held("first source", first)?, library, "{reader}"),
            None => refused("no source", first, "sign_in_required")?,
        }
        let again = held("refused links", <A as Upstream<D>>::refused_links(db, reader, NOW))?;
        assert_eq!(again, Vec::<String>::new(), "{reader}");
        for library in found {
            let linked = held("linked", <A as Upstream<D>>::scheduled(db, reader, &library))?;
            assert!(held(
                "current",
                <A as Upstream<D>>::still_current(db, &linked, &library)
            )?);
            held(
                "ends linked",
                <A as Upstream<D>>::require_current(db, &linked, &library),
            )?;
        }
        refused(
            "folders the server doesn't have",
            <A as Upstream<D>>::scheduled(db, reader, "native-folders"),
            if remains { "no_library" } else { "sign_in_required" },
        )?;
    }
    Ok(())
}

pub fn a_reader_session_grants_its_reader_until_sign_out<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Reader<D> + OutsideIdentity<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(
        held("active connection", <A as Reader<D>>::active_connection(db))?.as_deref(),
        Some(SOURCE)
    );
    let token = reader_session::<D, A>(tx, READER)?;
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
    held(
        "ends as it began",
        <A as Reader<D>>::require_current(db, &grant, SOURCE, NOW),
    )?;
    refused(
        "grant on another connection",
        <A as Reader<D>>::grant(db, Some(&token), ELSEWHERE, NOW),
        "no_library",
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
    let ended = <A as Reader<D>>::require_current(db, &grant, SOURCE, NOW);
    refused("ends after sign-out", ended, "sign_in_required")?;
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
        "no_library",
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
        <A as Keys<D>>::authenticate(db, &owner.secret, NOW, false),
    )?;
    let owner_access = some("owner access", owner_access)?;
    assert_eq!(
        (owner_access.principal, owner_access.scopes),
        (None, vec!["admin".to_owned()])
    );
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
            <A as Keys<D>>::authenticate(db, &created.secret, used, true),
        )?,
    )?;
    assert_eq!(access.principal.as_deref(), Some(READER));
    assert_eq!(access.scopes, ["library:read", "notes:read"]);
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
            <A as Keys<D>>::authenticate(db, &created.secret, used + 60, false)
        )?
        .is_none()
    );
    Ok(())
}

pub fn a_person_is_known_by_their_session_until_it_ends<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: OutsideIdentity<D> + Reader<D> + Standing<D>,
{
    let db: &D::Conn = tx;
    let token = reader_session::<D, A>(tx, READER)?;
    let person = |caller: Caller<'_>, now: i64| held("person", <A as Standing<D>>::person(db, caller, now));
    let known = some("the reader", person(Caller::App(&token), NOW)?)?;
    assert_eq!(known.id, READER);
    assert_eq!(known.role, Role::Reader);
    assert_eq!(known.switches, Switches::ON);
    assert_eq!(known.libraries, None);
    assert_eq!(Some(known), person(Caller::Known(READER), NOW)?);
    assert_eq!(person(Caller::Tv(&token), NOW)?, None, "a phone's session is no TV");
    assert_eq!(person(Caller::App(&token), i64::MAX)?, None, "an expired session");
    assert_eq!(person(Caller::App(""), NOW)?, None);
    assert_eq!(person(Caller::App(&"w".repeat(43)), NOW)?, None);
    assert_eq!(person(Caller::Known("nobody"), NOW)?, None);
    held("sign out", <A as Reader<D>>::sign_out(tx, &token))?;
    assert_eq!(person(Caller::App(&token), NOW)?, None, "a session that was signed out");
    Ok(())
}

pub fn an_invitation_needs_an_owner_session<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Owner<D> + Common<D> + Local<D> + Standing<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(held("owner", <A as Owner<D>>::name(db))?.as_deref(), Some(OWNER));
    refused(
        "an invitation without an owner session",
        <A as Local<D>>::invite(tx, None, Some("Newcomer"), None, NOW),
        "owner_required",
    )?;
    refused(
        "no profile without a credential",
        <A as Local<D>>::profile(db, None, NOW),
        "sign_in_required",
    )?;
    assert_eq!(
        held(
            "a wrong code",
            <A as Owner<D>>::claim(tx, &"w".repeat(43), "Other", Stay::Brief, NOW)
        )?,
        Claim::Invalid
    );
    let session = owner_session::<D, A>(tx)?;
    let opened = |token: Option<&str>, now: i64| {
        held(
            "administration",
            <A as Standing<D>>::administration(db, token, None, now),
        )
    };
    assert_eq!(opened(Some(&session), NOW)?, Administration::ServerCode);
    assert_eq!(opened(Some(&session), NOW + SESSION_SECONDS)?, Administration::Closed);
    assert_eq!(opened(None, NOW)?, Administration::Closed);
    assert_eq!(opened(Some(&"w".repeat(43)), NOW)?, Administration::Closed);
    let invite =
        |name: Option<&str>, reader: Option<&str>| <A as Local<D>>::invite(tx, Some(&session), name, reader, NOW);
    let first = held("invite", invite(Some("Newcomer"), None))?;
    assert!(first.expires_at > NOW);
    assert!(<A as Common<D>>::token_shaped(&first.code));
    let second = held("invite again", invite(Some("Newcomer"), None))?;
    assert_ne!(first.code, second.code);
    refused("a newcomer without a name", invite(None, None), "invalid_account_name")?;
    refused(
        "a reader without a username yet",
        invite(None, Some(UNFINISHED)),
        "invalid_account_name",
    )?;
    assert_eq!(held("a reader's own name", invite(None, Some(READER)))?.username, "ada");
    refused("nobody", invite(Some("someone"), Some("nobody")), "reader_not_found")?;
    Ok(())
}
