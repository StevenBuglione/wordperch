use std::ops::Deref;
use std::sync::Arc;

use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_library_api::events::Events as _;
use wordperch_permissions_api::{Administration, Permission, Scope, SignedIn, Through};
use wordperch_store::{Error, at_one_moment, now};

use super::{decide, may, person_may};
use crate::Services;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::api) struct Asking {
    pub(in crate::api) through: Through,
    pub(in crate::api) permission: Permission,
    pub(in crate::api) scope: Option<Scope>,
}

#[derive(Clone)]
pub(in crate::api) struct Token {
    text: String,
    asking: Option<Arc<Asking>>,
}

impl Token {
    pub(in crate::api) fn of(parts: &Parts, text: String) -> Self {
        let asking = super::of(parts).ok().and_then(|admitted| {
            admitted
                .asked
                .filter(|(permission, _)| !permission.administers())
                .map(|(permission, scope)| {
                    Arc::new(Asking {
                        through: admitted.who.through.clone(),
                        permission,
                        scope,
                    })
                })
        });
        Self { text, asking }
    }

    pub(in crate::api) fn asking(&self) -> Option<Arc<Asking>> {
        self.asking.clone()
    }
}

impl Deref for Token {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl From<String> for Token {
    fn from(text: String) -> Self {
        Self { text, asking: None }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::api) struct Granted {
    pub(in crate::api) libraries: Option<Vec<String>>,
    pub(in crate::api) download: bool,
}

pub(in crate::api) fn granted<S: Services>(
    db: &Connection,
    principal: &str,
    asking: Option<&Asking>,
) -> wordperch_store::Result<Granted> {
    let person =
        S::AccountsStanding::person(db, Caller::Known(principal), now())?.ok_or(Error::Failure("sign_in_required"))?;
    let mut who = SignedIn {
        person: Some(person),
        through: asking.map_or(Through::App, |asking| asking.through.clone()),
        administration: Administration::Closed,
    };
    if let Some(asking) = asking {
        decide::<S>(&who, (asking.permission, asking.scope)).map_err(Error::Failure)?;
    }
    who.through = Through::App;
    let download = may::<S>(&who, Permission::Download);
    Ok(Granted {
        libraries: who.person.and_then(|person| person.libraries),
        download,
    })
}

pub(in crate::api) fn private_to_ai<S: Services>(
    db: &Connection,
    principal: &str,
    books: &[&str],
) -> wordperch_store::Result<Vec<bool>> {
    at_one_moment(db, |db| {
        if !person_may::<S>(db, principal, Through::Agent, Permission::UseAi)? {
            return Err(Error::Failure("permission_denied"));
        }
        let private = books
            .iter()
            .map(|book| S::LibraryEvents::private_book(db, principal, book));
        Ok(private.collect::<Result<_, _>>()?)
    })
}
