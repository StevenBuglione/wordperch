#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::borrow::Cow;
use std::sync::Arc;

use rusqlite::{Connection, Transaction};
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_crypto::tokens::verifier;
use wordperch_library_api::inbox::ACCOUNT;
use wordperch_notify_api::push::{Device, Message, Push as _};
use wordperch_permissions_api::Role;
use wordperch_store::Result;

use super::access::Admitted;
use super::signed_in::Notice;
use super::{Api, push};
use crate::Services;

const BY_CODE: &str = "Someone with the code from the server computer";
const UNEXPECTED: &str = "If you didn\u{2019}t expect this, ask whoever runs your server.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Change {
    SignInCode { replaces: bool },
    SignedOut { device: Option<String> },
    ProviderUnlinked,
    Role(Role),
}

impl Change {
    const fn title(&self) -> &'static str {
        match self {
            Self::SignInCode { .. } => "New sign-in code for your account",
            Self::SignedOut { .. } => "One of your devices was signed out",
            Self::ProviderUnlinked => "Your sign-in changed",
            Self::Role(Role::Admin) => "You\u{2019}re an admin now",
            Self::Role(Role::Reader) => "You\u{2019}re no longer an admin",
        }
    }

    fn words(&self) -> Cow<'static, str> {
        match self {
            Self::SignInCode { replaces: true } => {
                "made a new sign-in code for your account. Using it sets a new password and signs out your devices."
            }
            Self::SignInCode { replaces: false } => {
                "made a sign-in code for your account. Whoever uses it can sign in as you."
            }
            Self::SignedOut { device } => {
                let device = device.as_deref().unwrap_or("one of your devices");
                return Cow::Owned(format!(
                    "signed you out on {device}. Your books, notes and progress stay in your account."
                ));
            }
            Self::ProviderUnlinked => {
                "unlinked your account from the other sign-in service, so you can\u{2019}t sign in with it any more."
            }
            Self::Role(Role::Admin) => "made you an admin. You can open Your server and manage it.",
            Self::Role(Role::Reader) => {
                "changed your role from Admin to Reader. You can\u{2019}t open Your server any more."
            }
        }
        .into()
    }
}

#[derive(Debug)]
pub(super) struct Told {
    message: Message,
    devices: Vec<Device>,
}

impl Told {
    pub(super) fn deliver<S: Services>(self, api: &Arc<Api<S>>) {
        push::tell(api, self.devices, self.message);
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
        _ if own => "You".to_owned(),
        Some(admin) => S::AccountsOwnerReaders::name(tx, admin)?.unwrap_or_else(|| "An admin".to_owned()),
        None => "An admin".to_owned(),
    };
    let here = admitted.session().filter(|_| own).map(verifier);
    post::<S>(tx, principal, &who, change, here, now)
}

pub(super) fn every_admin_ended<S: Services>(tx: &Transaction<'_>, admins: &[String], now: i64) -> Result<Vec<Told>> {
    admins
        .iter()
        .map(|admin| by_code::<S>(tx, admin, &Change::Role(Role::Reader), now))
        .collect()
}

fn by_code<S: Services>(tx: &Transaction<'_>, principal: &str, change: &Change, now: i64) -> Result<Told> {
    post::<S>(tx, principal, BY_CODE, change, None, now)
}

fn post<S: Services>(
    tx: &Transaction<'_>,
    principal: &str,
    who: &str,
    change: &Change,
    except: Option<[u8; 32]>,
    now: i64,
) -> Result<Told> {
    let notice = Notice {
        principal: principal.to_owned(),
        about: ACCOUNT,
        device: wordperch_store::uuid()?,
        title: change.title(),
        body: format!("{who} {} {UNEXPECTED}", change.words()),
    };
    notice.post::<S>(tx, now)?;
    let devices = match except {
        Some(session) => S::NotifyPush::elsewhere(tx, principal, &session)?,
        None => S::NotifyPush::for_principal(tx, principal)?,
    };
    Ok(Told {
        message: notice.message(now),
        devices,
    })
}
