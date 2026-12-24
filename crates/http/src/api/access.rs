mod asking;
mod declared;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, StatusCode, Uri};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_contract::contract::Needs;
use wordperch_core::utf16::utf16_len;
use wordperch_intelligence_api::voice::session::Lost;
use wordperch_permissions_api::{Administration, Ask, Permission, Permissions as _, Role, Scope, SignedIn, Through};
use wordperch_store::Error;

pub(super) use asking::{Asking, Token, granted, private_to_ai};

use super::account::{DRAIN, drain};
use super::script_keys::KeyUse;
use super::support::{cookie, error, failure, query};
use super::{Api, script_keys};
use crate::Services;

pub(super) const READER_COOKIE: &str = "wordperch-reader";
pub(super) const DISPLAY_COOKIE: &str = "wordperch-display";
pub(super) const OWNER_COOKIE: &str = "wordperch-owner";
const TICKET: usize = 43;

#[derive(Clone)]
enum Shown {
    App {
        session: Option<String>,
        administration: Option<String>,
    },
    Tv(String),
    Key {
        principal: Option<String>,
        scopes: Vec<Scope>,
    },
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::App { .. } => "App",
            Self::Tv(_) => "Tv",
            Self::Key { .. } => "Key",
        })
    }
}

#[derive(Debug, Clone)]
pub(super) struct Admitted {
    who: Arc<SignedIn>,
    shown: Shown,
    asked: Option<(Permission, Option<Scope>)>,
    refused: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Manner {
    Request,
    Socket,
}

fn token(headers: &HeaderMap, name: &str) -> Option<String> {
    cookie(headers, name).map(str::to_owned)
}

fn shown(headers: &HeaderMap, key: Option<&KeyUse>, path: &str, from_a_tv_too: bool) -> Shown {
    if let Some(key) = key {
        return Shown::Key {
            principal: key.principal(),
            scopes: key.scopes(),
        };
    }
    let session = token(headers, READER_COOKIE);
    let on_a_tv = path == "/api/v2/display" || path.starts_with("/api/v2/display/");
    if on_a_tv || (from_a_tv_too && session.is_none()) {
        match token(headers, DISPLAY_COOKIE) {
            Some(tv) => return Shown::Tv(tv),
            None if on_a_tv => return Shown::Tv(String::new()),
            None => {}
        }
    }
    Shown::App {
        session,
        administration: token(headers, OWNER_COOKIE),
    }
}

impl Shown {
    fn signed_in<S: Services>(&self, db: &Connection, now: i64) -> wordperch_store::Result<SignedIn> {
        let person = |caller| S::AccountsStanding::person(db, caller, now);
        Ok(match self {
            Self::App {
                session,
                administration,
            } => SignedIn {
                person: session.as_deref().map(Caller::App).map(person).transpose()?.flatten(),
                through: Through::App,
                administration: S::AccountsStanding::administration(
                    db,
                    administration.as_deref(),
                    session.as_deref(),
                    now,
                )?,
            },
            Self::Tv(tv) => SignedIn {
                person: person(Caller::Tv(tv))?,
                through: Through::Tv,
                administration: Administration::Closed,
            },
            Self::Key { principal, scopes } => SignedIn {
                person: principal
                    .as_deref()
                    .map(Caller::Known)
                    .map(person)
                    .transpose()?
                    .flatten(),
                through: Through::Key(scopes.clone()),
                administration: Administration::Closed,
            },
        })
    }
}

fn refusal(who: &SignedIn, permission: Permission) -> &'static str {
    if matches!(who.through, Through::Key(_)) {
        "api_key_scope"
    } else if permission.administers() {
        "owner_required"
    } else if who.person.is_none() {
        "sign_in_required"
    } else {
        "permission_denied"
    }
}

fn decide<S: Services>(who: &SignedIn, (permission, scope): (Permission, Option<Scope>)) -> Result<(), &'static str> {
    if S::Permissions::allows(&Ask::own(who, permission).opened_to(scope)) {
        Ok(())
    } else {
        Err(refusal(who, permission))
    }
}

pub(super) fn may<S: Services>(who: &SignedIn, permission: Permission) -> bool {
    S::Permissions::allows(&Ask::own(who, permission))
}

pub(super) fn person_may<S: Services>(
    db: &Connection,
    principal: &str,
    through: Through,
    permission: Permission,
) -> wordperch_store::Result<bool> {
    let who = SignedIn {
        person: S::AccountsStanding::person(db, Caller::Known(principal), wordperch_store::now())?,
        through,
        administration: Administration::Closed,
    };
    Ok(may::<S>(&who, permission))
}

pub(super) fn lost<S: Services>(
    db: &Connection,
    session: &str,
    principal: &str,
) -> wordperch_store::Result<Option<Lost>> {
    let who = SignedIn {
        person: S::AccountsStanding::person(db, Caller::App(session), wordperch_store::now())?,
        through: Through::App,
        administration: Administration::Closed,
    };
    Ok(if who.person.as_ref().is_none_or(|person| person.id != principal) {
        Some(Lost::SignIn)
    } else if may::<S>(&who, Permission::UseAi) {
        None
    } else {
        Some(Lost::Ai)
    })
}

fn found(extensions: &Extensions) -> Result<&Admitted, Error> {
    extensions
        .get::<Admitted>()
        .ok_or(Error::Internal("a handler ran before its request was admitted"))
}

pub(super) fn of(parts: &Parts) -> Result<&Admitted, Error> {
    found(&parts.extensions)
}

pub(super) fn of_request(request: &Request) -> Result<&Admitted, Error> {
    found(request.extensions())
}

impl Admitted {
    pub(super) fn who(&self) -> &SignedIn {
        &self.who
    }

    pub(super) fn opened(&self) -> Option<&str> {
        match &self.shown {
            Shown::App { administration, .. } => administration.as_deref(),
            Shown::Tv(_) | Shown::Key { .. } => None,
        }
    }

    pub(super) fn session(&self) -> Option<&str> {
        match &self.shown {
            Shown::App { session, .. } => session.as_deref(),
            Shown::Tv(_) | Shown::Key { .. } => None,
        }
    }

    pub(super) fn by_server_code(&self) -> bool {
        self.who.administration == Administration::ServerCode
    }

    pub(super) fn may<S: Services>(&self, permission: Permission) -> bool {
        may::<S>(&self.who, permission)
    }

    pub(super) fn is_an_admin(&self) -> bool {
        self.who
            .person
            .as_ref()
            .is_some_and(|person| person.role == Role::Admin)
    }

    pub(super) fn may_share<S: Services>(&self, shared: Option<&str>) -> bool {
        let in_reach = |allowed: &[String], id: &str| {
            let id = [id.to_owned()];
            !S::AccountsUpstream::scoped_sections(Some(allowed), wordperch_folders_api::NATIVE, &id).is_empty()
        };
        let person = self.who.person.as_ref();
        let sees_what_is_shared = person.is_some_and(|person| match (&person.libraries, shared) {
            (None, _) => true,
            (Some(allowed), Some(id)) => in_reach(allowed, id),
            (Some(_), None) => false,
        });
        let allowed = self.may::<S>(Permission::Upload) && self.may::<S>(Permission::EditDetails);
        sees_what_is_shared && (allowed || self.is_an_admin())
    }

    pub(super) const fn refused(&self) -> Option<&'static str> {
        self.refused
    }

    pub(super) fn still<S: Services>(&self, db: &Connection) -> wordperch_store::Result<()> {
        let Some(asked) = self.asked else {
            return Ok(());
        };
        let who = self.shown.signed_in::<S>(db, wordperch_store::now())?;
        decide::<S>(&who, asked).map_err(Error::Failure)
    }
}

fn reply(code: &'static str) -> Response {
    let status = if code == "sign_in_required" {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::FORBIDDEN
    };
    error(status, code)
}

pub(super) async fn admit<S: Services>(
    api: &Arc<Api<S>>,
    mut request: Request,
    manner: Manner,
) -> Result<Request, Response> {
    let path = request.uri().path();
    let path = path.strip_prefix(api.base.as_str()).unwrap_or(path);
    let key = script_keys::of_request(&request);
    let Some(declared) = declared::declared(request.method(), path) else {
        if key.is_some() {
            return Err(error(StatusCode::FORBIDDEN, "api_key_scope"));
        }
        tracing::error!(method = %request.method(), path, "this request has no declared permission, so it is refused");
        return Err(error(StatusCode::FORBIDDEN, "permission_denied"));
    };
    let shown = shown(request.headers(), key, path, declared.from_a_tv_too);
    let with_a_ticket =
        key.is_none() && matches!(declared.needs, Needs::Ticketed(..)) && ticket(request.uri()).is_some();
    let asked = declared
        .needs
        .permission()
        .filter(|_| !with_a_ticket)
        .map(|needed| (needed, declared.needs.scope()));
    let (who, shown) = api
        .db(move |store| {
            let who = store.read(|db| shown.signed_in::<S>(db, wordperch_store::now()))?;
            Ok((who, shown))
        })
        .await
        .map_err(|e| failure(&e))?;
    let verdict = match (declared.needs, asked) {
        (Needs::Nobody(_), _) if key.is_some() => Err("api_key_scope"),
        (_, Some(asked)) => decide::<S>(&who, asked),
        (_, None) => Ok(()),
    };
    let refused = verdict.err();
    if let Some(code) = refused
        && (manner == Manner::Request || matches!(shown, Shown::Key { .. }))
    {
        drain(request.into_body(), DRAIN).await;
        return Err(reply(code));
    }
    request.extensions_mut().insert(Admitted {
        who: Arc::new(who),
        shown,
        asked,
        refused,
    });
    Ok(request)
}

pub(super) fn ticket(uri: &Uri) -> Option<String> {
    query(uri, "ticket").filter(|ticket| utf16_len(ticket) == TICKET)
}

#[cfg(test)]
pub(super) fn known(method: &axum::http::Method, path: &str) -> bool {
    declared::declared(method, path).is_some()
}

pub(super) fn scope_of(request: &Request, base: &str) -> Option<Scope> {
    let path = request.uri().path();
    declared::declared(request.method(), path.strip_prefix(base).unwrap_or(path))?
        .needs
        .scope()
}
