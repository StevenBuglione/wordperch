use std::fmt::Debug;
use std::ops::Deref;

use serde_json::Value;
use wordperch_core::db::Db;
use wordperch_crypto::Keyset;

use super::{EMAIL, NOW, ORIGIN, OTHER, READER, SOURCE, held, refused, some};
use crate::identity::{GroupPermission, Identity};
use crate::oidc_sign_in::OidcSignIn;
use crate::owner_readers::{Counts, OwnerReaders};
use crate::permissions::{Permissions, ReaderPermissions, Stored};
use crate::vault::{CODEX, OPENROUTER, Status, Swap, Vault};

const NO_STATUS: [Status; 0] = [];

fn group(name: &str, libraries: Option<&[&str]>) -> GroupPermission {
    GroupPermission {
        group: name.to_owned(),
        libraries: libraries.map(|l| l.iter().map(|id| (*id).to_owned()).collect()),
        download: false,
        upload: true,
        metadata: true,
        intelligence: false,
    }
}

fn texts(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| (*text).to_owned()).collect()
}

pub fn the_owner_lists_readers_and_their_sign_in_emails<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: OwnerReaders<D> + OidcSignIn<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(
        held("active source", <A as OwnerReaders<D>>::active_source(db))?,
        Some((SOURCE.to_owned(), ORIGIN.to_owned()))
    );
    assert_eq!(
        held("counts", <A as OwnerReaders<D>>::counts(db, NOW))?,
        Counts {
            origin: Some(ORIGIN.to_owned()),
            books: Some(12),
            readers: 2,
            devices: 0,
        }
    );
    let shown = |step: &str| -> Result<Vec<_>, String> {
        Ok(held(step, <A as OwnerReaders<D>>::list(db, NOW))?
            .readers
            .into_iter()
            .map(|r| (r.name, r.active, r.signed_in))
            .collect())
    };
    let row = |name: &str, active: bool, signed_in: bool| (name.to_owned(), active, signed_in);
    assert_eq!(
        shown("list")?,
        [row("Ada", true, false), row("Bo", true, false), row("Cy", false, false)]
    );
    held("session", <A as OidcSignIn<D>>::reader_session(tx, READER, NOW))?;
    assert_eq!(
        shown("list after a sign-in")?,
        [row("Ada", true, true), row("Bo", true, false), row("Cy", false, false)]
    );
    assert_eq!(
        held("name", <A as OwnerReaders<D>>::name(db, READER))?.as_deref(),
        Some("Ada")
    );
    assert_eq!(held("unknown name", <A as OwnerReaders<D>>::name(db, "missing"))?, None);
    assert!(held(
        "set email",
        <A as OwnerReaders<D>>::set_sign_in_email(tx, READER, Some(EMAIL), NOW)
    )?);
    assert_eq!(
        held("email", <A as OwnerReaders<D>>::sign_in_email(db, READER))?.as_deref(),
        Some(EMAIL)
    );
    assert!(!held(
        "take another reader's email",
        <A as OwnerReaders<D>>::set_sign_in_email(tx, OTHER, Some(EMAIL), NOW)
    )?);
    assert_eq!(
        held("other email", <A as OwnerReaders<D>>::sign_in_email(db, OTHER))?,
        None
    );
    assert!(held(
        "clear email",
        <A as OwnerReaders<D>>::set_sign_in_email(tx, READER, None, NOW + 1)
    )?);
    assert_eq!(
        held("cleared email", <A as OwnerReaders<D>>::sign_in_email(db, READER))?,
        None
    );
    Ok(())
}

pub fn permissions_come_from_groups_until_the_owner_sets_them<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Permissions<D> + Identity<D>,
{
    let db: &D::Conn = tx;
    assert_eq!(
        held("read", <A as Permissions<D>>::read(db, READER))?,
        ReaderPermissions::default()
    );
    assert_eq!(
        held("read stored", <A as Permissions<D>>::read_stored(db, READER))?,
        Stored::default()
    );
    assert_eq!(held("set by", <A as Permissions<D>>::set_by(db, READER))?, None);
    let mappings = [group("readers", Some(&["3"]))];
    assert!(<A as Identity<D>>::groups_valid(&mappings));
    assert!(!<A as Identity<D>>::groups_valid(&[
        group("readers", None),
        group(" readers ", None)
    ]));
    held("replace groups", <A as Identity<D>>::replace_groups(tx, &mappings, NOW))?;
    held(
        "apply groups",
        <A as Identity<D>>::apply_groups(tx, READER, &texts(&["readers"]), NOW),
    )?;
    let granted = held("granted", <A as Permissions<D>>::read_stored(db, READER))?;
    assert_eq!(granted.libraries, Some(texts(&["3"])));
    assert!(!granted.download && granted.upload && !granted.intelligence);
    assert_eq!(
        held("set by groups", <A as Permissions<D>>::set_by(db, READER))?.as_deref(),
        Some("groups")
    );
    assert_eq!(
        held("read granted", <A as Permissions<D>>::read(db, READER))?.libraries,
        Some(vec![Value::from(3)])
    );
    let chosen = Stored {
        libraries: Some(texts(&["2", "10", "2", "Fiction"])),
        upload: false,
        daily_requests: Some(5),
        monthly_requests: Some(50),
        ..Stored::default()
    };
    held(
        "write",
        <A as Permissions<D>>::write(db, READER, &chosen, NOW + 1, "owner"),
    )?;
    let expected = Stored {
        libraries: Some(texts(&["10", "2", "Fiction"])),
        ..chosen.clone()
    };
    assert_eq!(
        held("written", <A as Permissions<D>>::read_stored(db, READER))?,
        expected
    );
    assert_eq!(
        held("read written", <A as Permissions<D>>::read(db, READER))?.libraries,
        Some(vec![Value::from(10), Value::from(2), Value::from("Fiction")])
    );
    held(
        "apply groups over the owner",
        <A as Identity<D>>::apply_groups(tx, READER, &texts(&["readers"]), NOW + 2),
    )?;
    assert_eq!(held("kept", <A as Permissions<D>>::read_stored(db, READER))?, expected);
    refused(
        "a daily limit above the monthly one",
        <A as Permissions<D>>::write(
            db,
            READER,
            &Stored {
                daily_requests: Some(60),
                ..chosen
            },
            NOW + 3,
            "owner",
        ),
        "invalid_permissions",
    )?;
    assert_eq!(
        held("another reader", <A as Permissions<D>>::read_stored(db, OTHER))?,
        Stored::default()
    );
    Ok(())
}

pub fn a_vault_secret_is_replaced_only_from_the_expected_value<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Vault<D>,
{
    let db: &D::Conn = tx;
    let aead = held("key", held("keyset", Keyset::generate())?.aead())?;
    let opened = |step: &str, now: i64| -> Result<Option<_>, String> {
        Ok(held(step, <A as Vault<D>>::opened(db, &aead, READER, CODEX, now))?
            .map(|(secret, fresh)| (secret.as_str().to_owned(), fresh)))
    };
    let replace = |step: &str, expected: &str, secret: &str, now: i64| {
        held(
            step,
            <A as Vault<D>>::replace_if(tx, &aead, READER, CODEX, Swap { expected, secret }, now),
        )
    };
    assert_eq!(<A as Vault<D>>::fixed("intelligence", "codex"), Some(CODEX));
    assert_eq!(<A as Vault<D>>::fixed("intelligence", "unknown"), None);
    assert_eq!(
        held(
            "checked",
            <A as Vault<D>>::checked(OPENROUTER, " sk-synthetic ", Some("  Home  "))
        )?,
        ("sk-synthetic", Some("Home"))
    );
    refused(
        "a blank secret",
        <A as Vault<D>>::checked(OPENROUTER, "   ", None),
        "invalid_credential",
    )?;
    assert!(!replace("replace before a link", "first", "second", NOW)?);
    let handle = held("link", <A as Vault<D>>::link(tx, &aead, READER, CODEX, "first", NOW))?;
    let statuses = held("statuses", <A as Vault<D>>::statuses(db, READER, NOW))?;
    let status = some("status", statuses.first())?;
    assert_eq!(statuses.len(), 1);
    assert_eq!(
        (status.handle.as_str(), status.state.as_str(), status.title.as_str()),
        (handle.as_str(), "linked", "ChatGPT sign-in")
    );
    assert_eq!(opened("opened", NOW)?, Some(("first".to_owned(), true)));
    assert!(!replace("replace from an older secret", "older", "second", NOW + 1)?);
    assert!(replace("replace", "first", "second", NOW + 2)?);
    assert_eq!(
        opened("opened after replace", NOW + 2)?,
        Some(("second".to_owned(), true))
    );
    held("mark used", <A as Vault<D>>::mark_used(tx, READER, CODEX, NOW + 3))?;
    assert_eq!(opened("opened after use", NOW + 4)?, Some(("second".to_owned(), false)));
    assert_eq!(
        held("slot", <A as Vault<D>>::slot_of(db, READER, &handle))?,
        Some(("intelligence".to_owned(), "codex".to_owned()))
    );
    assert_eq!(
        held("another reader's slot", <A as Vault<D>>::slot_of(db, OTHER, &handle))?,
        None
    );
    held(
        "needs relink",
        <A as Vault<D>>::needs_relink(tx, READER, CODEX, NOW + 5),
    )?;
    let relink = held("statuses after relink", <A as Vault<D>>::statuses(db, READER, NOW + 5))?;
    assert_eq!(some("relink status", relink.first())?.state, "needs_relink");
    assert_eq!(opened("opened after relink", NOW + 5)?, None);
    held("remove", <A as Vault<D>>::remove(tx, READER, &handle, NOW + 6))?;
    assert_eq!(
        held("statuses after remove", <A as Vault<D>>::statuses(db, READER, NOW + 6))?,
        NO_STATUS
    );
    refused(
        "remove again",
        <A as Vault<D>>::remove(tx, READER, &handle, NOW + 7),
        "credential_not_found",
    )?;
    Ok(())
}
