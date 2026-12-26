use std::collections::HashMap;
use std::sync::Arc;

use axum::http::Method;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::{Library, Upstream as _};
use wordperch_contract::types as t;
use wordperch_library_api::catalog::query::scoped;
use wordperch_library_api::tidy::{
    About, Certainty, Decision, MOST_SUGGESTED, Place, Reason, Recorded, Side, Step, Suggestion, Tidied, Tidy as _,
};
use wordperch_sources_api::Sources as _;
use wordperch_store::{Error, Result, now};

use super::Api;
use super::account::{Call, Stop, ok, sent_from_here};
use crate::Services;

const LARGEST: usize = 64 * 1024;
const INVALID: Error = Error::Failure("invalid_answer");
const CHANGED: Error = Error::Failure("suggestion_changed");
const NOT_FOUND: Error = Error::Failure("step_not_found");

#[derive(Debug, Clone)]
pub(super) enum Action {
    Look,
    Join,
    KeepApart(String),
    Undo(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Action> {
    let rest = local.strip_prefix("admin/tidy")?;
    match (method, rest) {
        (&Method::GET, "") => Some(Action::Look),
        (&Method::POST, "/join") => Some(Action::Join),
        (&Method::POST, _) => {
            let id = rest.strip_prefix("/suggestions/")?.strip_suffix("/apart")?;
            super::segment(id).map(Action::KeepApart)
        }
        (&Method::DELETE, _) => super::segment(rest.strip_prefix("/steps/")?).map(Action::Undo),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    action: Action,
) -> std::result::Result<Response, Stop> {
    let wanted: Vec<(String, Wanted)> = match action {
        Action::Look => Vec::new(),
        Action::Join => {
            sent_from_here(api, &call.parts)?;
            let asked: t::TidyJoin = call.json(LARGEST, "invalid_answer").await?;
            if asked.suggestions.is_empty() || asked.suggestions.len() > MOST_SUGGESTED {
                return Err(Stop::Fail(INVALID));
            }
            let asked = asked.suggestions.into_iter();
            asked.map(|one| (one.id, Wanted::Join(one.stays))).collect()
        }
        Action::KeepApart(id) => {
            sent_from_here(api, &call.parts)?;
            vec![(id, Wanted::KeepApart)]
        }
        Action::Undo(id) => {
            sent_from_here(api, &call.parts)?;
            let undone = api
                .db(move |store| store.write(|tx| S::LibraryTidy::undo(tx, &id)))
                .await?;
            if !undone {
                return Err(Stop::Fail(NOT_FOUND));
            }
            api.home.catalog_changed();
            Vec::new()
        }
    };
    if !wanted.is_empty() {
        api.db(move |store| store.write(|tx| decide::<S>(tx, &wanted, now())))
            .await?;
        api.home.catalog_changed();
    }
    Ok(ok(&api.db(|store| store.read(shown::<S>)).await?))
}

enum Wanted {
    Join(Option<String>),
    KeepApart,
}

fn active<S: Services>(db: &Connection) -> Result<String> {
    Ok(S::AccountsReader::active_connection(db)?.unwrap_or_default())
}

fn recorded<S: Services>(db: &Connection) -> Result<(Vec<Recorded>, HashMap<String, String>)> {
    let mut names = HashMap::new();
    let mut recorded = Vec::new();
    for one in S::Sources::same_people(db)? {
        names.insert(one.source.clone(), one.name);
        recorded.push(Recorded {
            place: Place {
                connection: one.connection,
                id: one.person,
            },
            source: one.source,
            record: one.record,
        });
    }
    Ok((recorded, names))
}

fn look<S: Services>(db: &Connection) -> Result<(Tidied, HashMap<String, String>)> {
    let (recorded, names) = recorded::<S>(db)?;
    Ok((S::LibraryTidy::look(db, &active::<S>(db)?, &recorded)?, names))
}

pub(super) fn join_namesakes<S: Services>(db: &Connection, now: i64) -> Result<()> {
    let (recorded, _) = recorded::<S>(db)?;
    for found in S::LibraryTidy::namesakes(db, &active::<S>(db)?, &recorded)? {
        if same_readers::<S>(db, &found.libraries, now)? {
            let stays = found.suggestion.stays;
            S::LibraryTidy::decide(db, &found.suggestion, Decision::JoinItself { stays }, now)?;
        }
    }
    Ok(())
}

fn same_readers<S: Services>(db: &Connection, libraries: &[Place], now: i64) -> Result<bool> {
    let mut known: Option<Vec<String>> = None;
    for library in libraries {
        let reached = Library {
            connection: &library.connection,
            section: &library.id,
        };
        let readers = S::AccountsUpstream::readers_of(db, reached, now)?;
        let Some(readers) = S::LibraryTidy::shown_to(db, library, readers)? else {
            return Ok(false);
        };
        if known.get_or_insert_with(|| readers.clone()) != &readers {
            return Ok(false);
        }
    }
    Ok(known.is_some())
}

fn decide<S: Services>(db: &Connection, wanted: &[(String, Wanted)], now: i64) -> Result<()> {
    let (found, _) = look::<S>(db)?;
    let mut touched: Vec<&Place> = Vec::new();
    for (id, wanted) in wanted {
        let suggestion = found.suggestions.iter().find(|one| one.id == *id).ok_or(CHANGED)?;
        let decision = decision(suggestion, wanted)?;
        if suggestion.sides.iter().any(|side| touched.contains(&&side.place)) {
            return Err(INVALID);
        }
        touched.extend(suggestion.sides.iter().map(|side| &side.place));
        S::LibraryTidy::decide(db, suggestion, decision, now)?;
    }
    Ok(())
}

fn decision(suggestion: &Suggestion, wanted: &Wanted) -> Result<Decision> {
    let stays = match wanted {
        Wanted::KeepApart => return Ok(Decision::KeepApart),
        Wanted::Join(None) => Some(suggestion.stays),
        Wanted::Join(Some(id)) => suggestion.sides.iter().position(|side| shown_id(&side.place) == *id),
    };
    stays.map(|stays| Decision::Join { stays }).ok_or(INVALID)
}

fn shown_id(place: &Place) -> String {
    scoped(&place.connection, &place.id)
}

fn count(books: usize) -> i64 {
    i64::try_from(books).unwrap_or(i64::MAX)
}

const fn about(about: About) -> t::TidyAbout {
    match about {
        About::Author => t::TidyAbout::Author,
        About::Series => t::TidyAbout::Series,
    }
}

fn shown<S: Services>(db: &Connection) -> Result<t::AdminTidy> {
    let (Tidied { suggestions, steps }, names) = look::<S>(db)?;
    Ok(t::AdminTidy {
        suggestions: suggestions.into_iter().map(|one| suggested(one, &names)).collect(),
        done: steps.into_iter().map(step).collect(),
    })
}

fn suggested(one: Suggestion, names: &HashMap<String, String>) -> t::TidySuggestion {
    let stays = one.sides.get(one.stays).map(|side| shown_id(&side.place));
    t::TidySuggestion {
        id: one.id,
        about: about(one.about),
        certainty: match one.certainty {
            Certainty::Spelling => t::TidyCertainty::Spelling,
            Certainty::Likely => t::TidyCertainty::Likely,
            Certainty::Guess => t::TidyCertainty::Guess,
        },
        sides: one.sides.into_iter().map(side).collect(),
        stays: stays.unwrap_or_default(),
        why: one.why.into_iter().map(|why| reason(why, names)).collect(),
    }
}

fn side(side: Side) -> t::TidySide {
    t::TidySide {
        id: shown_id(&side.place),
        name: side.name,
        books: count(side.books),
        covers: side.covers,
        titles: side.titles,
    }
}

fn reason(why: Reason, names: &HashMap<String, String>) -> t::TidyReason {
    let (kind, number, source) = match why {
        Reason::Spelling => (t::TidyReasonKind::Spelling, None, None),
        Reason::Shortened => (t::TidyReasonKind::Shortened, None, None),
        Reason::Turned => (t::TidyReasonKind::Turned, None, None),
        Reason::Name => (t::TidyReasonKind::Name, None, None),
        Reason::Author => (t::TidyReasonKind::Author, None, None),
        Reason::Fills(number) => (t::TidyReasonKind::Fills, Some(number), None),
        Reason::Source(source) => {
            let name = names.get(&source).cloned();
            (t::TidyReasonKind::Source, None, Some(name.unwrap_or(source)))
        }
    };
    t::TidyReason { kind, number, source }
}

fn step(step: Step) -> t::TidyStep {
    t::TidyStep {
        id: step.id,
        about: about(step.about),
        outcome: if step.apart {
            t::TidyOutcome::Apart
        } else {
            t::TidyOutcome::Joined
        },
        name: step.name,
        names: step.names,
        books: count(step.books),
        at: step.at,
    }
}
