use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::{NOW, OTHER, READER, held, refused, some};
use crate::admin_trust::{AdminTrust, ApprovalState};
use crate::devices::{Agent, Devices, Kind, Session};
use crate::oidc_sign_in::OidcSignIn;
use crate::passkeys::Confirmed;

const PHONE: Agent<'_> = Agent {
    kind: Some("phone"),
    name: Some("Ada phone"),
    user_agent: None,
};

fn signed_in<D, A>(tx: &D::Tx<'_>, reader: &str) -> Result<(String, String), String>
where
    D: Db,
    D::Failure: Debug,
    A: Devices<D> + OidcSignIn<D>,
{
    let token = held("session", <A as OidcSignIn<D>>::reader_session(tx, reader, NOW))?;
    let described = <A as Devices<D>>::describe(PHONE);
    let arrival = some(
        "arrival",
        held("arrived", <A as Devices<D>>::arrived(tx, &token, None, &described, NOW))?,
    )?;
    assert_eq!(arrival.principal, reader);
    Ok((token, arrival.device))
}

fn confirmed<D, A>(db: &D::Conn, reader: &str, device: &str) -> Result<Confirmed, String>
where
    D: Db,
    D::Failure: Debug,
    A: Devices<D>,
{
    let session = held("session of", <A as Devices<D>>::session_of(db, reader, device, NOW))?;
    Ok(Confirmed {
        principal: reader.to_owned(),
        session: some("session", session)?,
    })
}

pub fn a_device_is_listed_renamed_and_signed_out_by_its_reader<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: Devices<D> + OidcSignIn<D>,
{
    let db: &D::Conn = tx;
    let (token, id) = signed_in::<D, A>(tx, READER)?;
    let listed = held("list", <A as Devices<D>>::list(db, READER, None, NOW))?;
    assert_eq!(listed.len(), 1);
    let device = some("device", listed.first())?;
    assert_eq!(
        (device.id.as_str(), device.name.as_deref(), device.kind),
        (id.as_str(), Some("Ada phone"), Kind::Phone)
    );
    assert_eq!(
        held("another reader's list", <A as Devices<D>>::list(db, OTHER, None, NOW))?,
        []
    );
    refused(
        "rename by another reader",
        <A as Devices<D>>::rename(tx, OTHER, &id, "Mine", NOW),
        "device_not_found",
    )?;
    refused(
        "sign-out by another reader",
        <A as Devices<D>>::end(tx, OTHER, &id, NOW),
        "device_not_found",
    )?;
    held("rename", <A as Devices<D>>::rename(tx, READER, &id, "Pocket", NOW))?;
    let renamed = held("renamed list", <A as Devices<D>>::list(db, READER, None, NOW))?;
    assert_eq!(some("renamed", renamed.first())?.name.as_deref(), Some("Pocket"));
    assert_eq!(
        held("session", <A as Devices<D>>::session(db, &token, NOW))?,
        Session::SignedIn
    );
    let session = held("session of", <A as Devices<D>>::session_of(db, READER, &id, NOW))?;
    assert_eq!(held("end", <A as Devices<D>>::end(tx, READER, &id, NOW))?, session);
    assert_eq!(
        held("ended session", <A as Devices<D>>::session(db, &token, NOW))?,
        Session::SignedOutRemotely
    );
    assert_eq!(
        held(
            "a session nobody had",
            <A as Devices<D>>::session(db, &"n".repeat(43), NOW)
        )?,
        Session::SignedOut
    );
    Ok(())
}

pub fn only_the_linked_reader_can_ask_a_trusted_device<'c, D, A>(tx: &D::Tx<'c>) -> Result<(), String>
where
    D: Db,
    D::Tx<'c>: Deref<Target = D::Conn>,
    D::Failure: Debug,
    A: AdminTrust<D> + Devices<D> + OidcSignIn<D>,
{
    let db: &D::Conn = tx;
    let (first, device) = signed_in::<D, A>(tx, READER)?;
    let ada = confirmed::<D, A>(db, READER, &device)?;
    refused(
        "link without an owner session",
        <A as AdminTrust<D>>::link(tx, None, Some(&first), &ada, true, NOW),
        "owner_required",
    )?;
    let owner = some(
        "owner session",
        held("owner session", <A as OidcSignIn<D>>::owner_session(tx, NOW))?,
    )?;
    held(
        "link",
        <A as AdminTrust<D>>::link(tx, Some(&owner), Some(&first), &ada, true, NOW),
    )?;
    assert_eq!(
        held("linked accounts", <A as AdminTrust<D>>::linked_accounts(db))?,
        [READER]
    );
    let redeemed = held("redeemer", <A as AdminTrust<D>>::redeemer(db, Some(&first), NOW))?;
    assert_eq!(redeemed, Some(ada.clone()));
    let (stranger, device) = signed_in::<D, A>(tx, OTHER)?;
    for token in [None, Some(stranger.as_str())] {
        let redeemed = held("no redeemer", <A as AdminTrust<D>>::redeemer(db, token, NOW))?;
        assert_eq!(redeemed, None);
    }
    refused(
        "a confirmation from another sign-in",
        <A as AdminTrust<D>>::link(tx, Some(&owner), Some(&stranger), &ada, true, NOW),
        "admin_proof_rejected",
    )?;
    let bo = confirmed::<D, A>(db, OTHER, &device)?;
    refused(
        "a second account",
        <A as AdminTrust<D>>::link(tx, Some(&owner), Some(&stranger), &bo, true, NOW),
        "admin_linked_elsewhere",
    )?;
    refused(
        "a request from an account that is not linked",
        <A as AdminTrust<D>>::ask(tx, Some(&stranger), NOW),
        "permission_denied",
    )?;
    let (second, _) = signed_in::<D, A>(tx, READER)?;
    let asked = held("ask", <A as AdminTrust<D>>::ask(tx, Some(&second), NOW))?;
    assert_eq!(asked.state, ApprovalState::Waiting);
    refused(
        "requests seen from the asking device",
        <A as AdminTrust<D>>::waiting(db, Some(&second), NOW),
        "admin_device_not_trusted",
    )?;
    let waiting = held("waiting", <A as AdminTrust<D>>::waiting(db, Some(&first), NOW))?;
    assert_eq!(some("request", waiting.first())?.id, asked.id);
    refused(
        "finishing before approval",
        <A as AdminTrust<D>>::finish(tx, Some(&second), &asked.id, true, NOW),
        "admin_approval_waiting",
    )?;
    held("unlink", <A as AdminTrust<D>>::unlink(tx, NOW))?;
    assert_eq!(held("trusted", <A as AdminTrust<D>>::trusted(db, None, NOW))?, []);
    assert!(!held("access", <A as AdminTrust<D>>::access(db, Some(&first), NOW))?.linked);
    Ok(())
}
