#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use rusqlite::{Connection, Transaction};
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_crypto::tokens::verifier;
use wordperch_library_api::inbox::ACCOUNT;
use wordperch_library_api::inbox::told::{self, AccountChange, By};
use wordperch_notify_api::push::{Device, Notice as Alert, Push as _};
use wordperch_permissions_api::Role;
use wordperch_store::Result;

use super::access::Admitted;
use super::signed_in::Notice;
use super::{Api, push};
use crate::Services;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Change {
    SignInCode { replaces: bool },
    SignedOut { device: Option<String> },
    ProviderUnlinked,
    Role(Role),
}

impl Change {
    fn told(&self) -> AccountChange {
        match self {
            Self::SignInCode { replaces } => AccountChange::NewCode { replaces: *replaces },
            Self::SignedOut { device } => AccountChange::SignedOut { device: device.clone() },
            Self::ProviderUnlinked => AccountChange::ProviderUnlinked,
            Self::Role(Role::Admin) => AccountChange::NowAdmin,
            Self::Role(Role::Reader) => AccountChange::NowReader,
        }
    }
}

#[derive(Debug)]
pub(super) struct Told {
    notice: Alert,
    devices: Vec<Device>,
}

impl Told {
    pub(super) fn deliver<S: Services>(self, api: &Arc<Api<S>>) {
        push::tell(api, self.devices, self.notice);
    }
}

pub(super) fn role<S: Services>(db: &Connection, principal: &str, now: i64) -> Result<Option<Role>> {
    Ok(S::AccountsStanding::person(db, Caller::Known(principal), now)?.map(|person| person.role))
}

pub(super) fn tell<S: Services>(
    tx: &Transaction<'_>,
    admitted: &Admitted,
    principal: &str,
    change: &Change,
    now: i64,
) -> Result<Told> {
    if admitted.by_server_code() {
        return by_code::<S>(tx, principal, change, now);
    }
    let person = admitted.who().id();
    let own = person == Some(principal);
    let who = match person {
        _ if own => By::You,
        Some(admin) => By::Admin(S::AccountsOwnerReaders::name(tx, admin)?),
        None => By::Admin(None),
    };
    let here = admitted.session().filter(|_| own).map(verifier);
    post::<S>(tx, principal, who, change, here, now)
}

pub(super) fn every_admin_ended<S: Services>(tx: &Transaction<'_>, admins: &[String], now: i64) -> Result<Vec<Told>> {
    admins
        .iter()
        .map(|admin| by_code::<S>(tx, admin, &Change::Role(Role::Reader), now))
        .collect()
}

fn by_code<S: Services>(tx: &Transaction<'_>, principal: &str, change: &Change, now: i64) -> Result<Told> {
    post::<S>(tx, principal, By::ServerCode, change, None, now)
}

fn post<S: Services>(
    tx: &Transaction<'_>,
    principal: &str,
    by: By,
    change: &Change,
    except: Option<[u8; 32]>,
    now: i64,
) -> Result<Told> {
    let notice = Notice {
        principal: principal.to_owned(),
        about: ACCOUNT,
        device: wordperch_store::uuid()?,
        told: told::Told::AccountChanged {
            by,
            change: change.told(),
        },
    };
    notice.post::<S>(tx, now)?;
    let devices = match except {
        Some(session) => S::NotifyPush::elsewhere(tx, principal, &session)?,
        None => S::NotifyPush::for_principal(tx, principal)?,
    };
    Ok(Told {
        notice: notice.alert(now),
        devices,
    })
}
