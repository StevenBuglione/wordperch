use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use futures_util::future::join_all;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;
use wordperch_intelligence_api::projects::{Project, ProjectsCalls as _, Shape, Standing};
use wordperch_intelligence_api::spaces::{Shelf, Shut, Sight, Space, SpacesCalls as _};
use wordperch_intelligence_api::tasks::store::{Tasks as _, now_ms};
use wordperch_intelligence_api::tasks::wire::{Mode, Wire as _};
use wordperch_intelligence_api::threads::{Filter, Threads as _};
use wordperch_library_api::events::Events as _;
use wordperch_signals::hub::Forget;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Call, Stop, id_in, no_content, ok};
use super::super::book::with_book_titled;
use super::super::catalog::{self, Reader};
use super::super::reading::param;
use super::space::{fences, may_use_ai};
use super::{account_ids, accounts, again, early_reader, on_threads, reader_id, reply, trust};
use crate::Services;
use crate::hosts::Threads;

pub(super) mod answer;

const CHATS: usize = 50;
const LARGEST: usize = 16 * 1024;

#[derive(Debug, Clone)]
pub(in crate::api) enum ProjectRoute {
    List,
    Create,
    Change { id: String },
    Delete { id: String },
    Space { id: String },
    ForgetAll { id: String },
}

pub(super) fn route(method: &axum::http::Method, rest: &str) -> Option<ProjectRoute> {
    use axum::http::Method;
    if rest.is_empty() {
        return match *method {
            Method::GET => Some(ProjectRoute::List),
            Method::POST => Some(ProjectRoute::Create),
            _ => None,
        };
    }
    let path = rest.strip_prefix('/')?;
    let (raw, part) = path.split_once('/').unwrap_or((path, ""));
    let id = super::super::segment(raw)?;
    Some(match (method, part) {
        (&Method::PATCH, "") if !path.contains('/') => ProjectRoute::Change { id },
        (&Method::DELETE, "") if !path.contains('/') => ProjectRoute::Delete { id },
        (&Method::GET, "space") => ProjectRoute::Space { id },
        (&Method::DELETE, "known") => ProjectRoute::ForgetAll { id },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: ProjectRoute,
) -> Result<Response, Stop> {
    match route {
        ProjectRoute::List => list_route(api, &call.parts).await,
        ProjectRoute::Create => create_route(api, call).await,
        ProjectRoute::Change { id } => change_route(api, call, id).await,
        ProjectRoute::Delete { id } => delete_route(api, &call.parts, id).await,
        ProjectRoute::Space { id } => space_route(api, &call.parts, id).await,
        ProjectRoute::ForgetAll { id } => forget_all_route(api, &call.parts, id).await,
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    goal: Option<String>,
    #[serde(default)]
    books: Option<Vec<String>>,
}

async fn opened<S: Services>(api: &Arc<Api<S>>, reader: &Reader, mut project: Project) -> Result<Project, Stop> {
    let titles = join_all(project.books.iter().map(|book| with_book_titled(api, reader, &book.id))).await;
    let who = reader.grant.id.clone();
    let ids: Vec<String> = project.books.iter().map(|book| book.id.clone()).collect();
    let private: Vec<bool> = api
        .db(move |store| {
            store.read(|db| {
                let private = ids.iter().map(|book| S::LibraryEvents::private_book(db, &who, book));
                Ok(private.collect::<Result<_, _>>()?)
            })
        })
        .await?;
    for ((book, title), private) in project.books.iter_mut().zip(titles).zip(private) {
        book.standing = match title {
            Ok(title) => {
                book.title = title;
                if private { Standing::Private } else { Standing::Open }
            }
            Err(_) => Standing::Closed,
        };
    }
    Ok(project)
}

fn closed(project: &Project) -> Vec<String> {
    let closed = project.books.iter().filter(|book| book.standing == Standing::Closed);
    closed.map(|book| book.id.clone()).collect()
}

pub(super) async fn found<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: &str,
) -> Result<(Project, Vec<Shut>), Stop> {
    let (who, asked) = (reader.grant.id.clone(), id.to_owned());
    let project = api
        .db(move |store| store.read(|db| S::AiProjects::one(db, &who, &asked)))
        .await?;
    let project = opened(api, reader, project).await?;
    let (who, asked, closed) = (reader.grant.id.clone(), id.to_owned(), closed(&project));
    let shut = api
        .db(move |store| store.write(|tx| S::AiProjects::shut(tx, &who, &asked, &closed, now_ms())))
        .await?;
    Ok((project, shut))
}

fn hide_private<S: Services>(db: &Connection, reader: &str, listed: &mut [Project]) -> wordperch_store::Result<()> {
    for book in listed.iter_mut().flat_map(|project| &mut project.books) {
        if S::LibraryEvents::private_book(db, reader, &book.id)? {
            book.standing = Standing::Private;
        }
    }
    Ok(())
}

async fn list_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, false).await?;
    let listed = api
        .db(move |store| {
            store.read(|db| {
                let mut listed = S::AiProjects::list(db, &reader)?;
                hide_private::<S>(db, &reader, &mut listed)?;
                Ok(listed)
            })
        })
        .await?;
    Ok(ok(&json!({ "projects": listed.wire(Mode::Full) })))
}

async fn shape<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    wanted: Wanted,
    has: &[(String, String)],
) -> Result<Shape, Stop> {
    let Some(books) = wanted.books else {
        return Ok(Shape {
            name: wanted.name,
            goal: wanted.goal,
            books: None,
        });
    };
    if books.len() > wordperch_intelligence_api::projects::BOOKS {
        return Err(Stop::Fail(Error::Failure("ai_project_full")));
    }
    let titled = join_all(books.iter().map(|book| async move {
        id_in(book, 1..=128, "book_not_found")?;
        match has.iter().find(|(id, _)| id == book) {
            Some(known) => Ok(known.clone()),
            None => Ok((book.clone(), with_book_titled(api, reader, book).await?)),
        }
    }));
    let titled = titled.await.into_iter().collect::<Result<_, Stop>>()?;
    Ok(Shape {
        name: wanted.name,
        goal: wanted.goal,
        books: Some(titled),
    })
}

async fn create_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, false).await?;
    let wanted: Wanted = call.json(LARGEST, "invalid_ai_project").await.map_err(again)?;
    let opened = catalog::reader(api, token, false).await?;
    let shape = shape(api, &opened, wanted, &[]).await?;
    let id = wordperch_store::uuid()?;
    let (who, made) = (reader.clone(), id.clone());
    let project = api
        .db(move |store| {
            store.write(|tx| {
                S::AiProjects::create(tx, &who, &made, &shape, now_ms())?;
                S::AiProjects::one(tx, &who, &made)
            })
        })
        .await?;
    api.shared_changed(&reader, Space::Project(id));
    Ok(reply(&project))
}

fn writing<S: Services>(t: &Threads<S>, reader: &str, project: &str, ids: &[String]) -> wordperch_store::Result<bool> {
    let known = accounts::<S>(reader.to_owned(), ids.to_vec());
    t.tasks().store().read(|db| {
        for archived in [false, true] {
            let filter = Filter {
                project: Some(project.to_owned()),
                archived,
                ..Filter::default()
            };
            let listed = t.list(db, reader, &filter, &known)?;
            if listed.threads.iter().any(|thread| thread.live_task.is_some()) {
                return Ok(true);
            }
        }
        Ok(false)
    })
}

async fn change_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, false).await?;
    let wanted: Wanted = call.json(LARGEST, "invalid_ai_project").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_project_not_found")?;
    let (who, asked) = (reader.clone(), id.clone());
    let had = api
        .db(move |store| store.read(|db| S::AiProjects::one(db, &who, &asked)))
        .await?;
    let has: Vec<_> = had.books.into_iter().map(|book| (book.id, book.title)).collect();
    let opened = catalog::reader(api, token, false).await?;
    let shape = shape(api, &opened, wanted, &has).await?;
    let ids = account_ids(api, &reader).await?;
    let (who, asked) = (reader.clone(), id.clone());
    let project = on_threads(api, move |t| {
        if shape.books.is_some() {
            if writing::<S>(t, &who, &asked, &ids)? {
                return Err(Error::Failure("ai_thread_busy"));
            }
            fences::<S>(t.tasks().store(), &who, Some(&Space::Project(asked.clone())))?;
        }
        t.tasks().store().write(|tx| {
            S::AiProjects::change(tx, &who, &asked, &shape, now_ms())?;
            S::AiProjects::one(tx, &who, &asked)
        })
    })
    .await?;
    api.shared_changed(&reader, Space::Project(id));
    Ok(reply(&project))
}

async fn delete_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_project_not_found")?;
    let with_chats = match param(parts, "chats").as_deref() {
        None | Some("keep") => false,
        Some("delete") => true,
        Some(_) => return Err(Stop::Fail(Error::Failure("invalid_ai_project"))),
    };
    let ids = account_ids(api, &reader).await?;
    let (who, asked) = (reader.clone(), id.clone());
    let gone = on_threads(api, move |t| {
        let store = t.tasks().store();
        store.read(|db| S::AiProjects::one(db, &who, &asked))?;
        let mut gone = Vec::new();
        if with_chats {
            gone = store.read(|db| S::AiProjects::chats(db, &who, &asked))?;
            for chat in &gone {
                t.delete(&who, chat, &accounts::<S>(who.clone(), ids.clone()))?;
            }
        } else if writing::<S>(t, &who, &asked, &ids)? {
            return Err(Error::Failure("ai_thread_busy"));
        } else {
            fences::<S>(store, &who, Some(&Space::Project(asked.clone())))?;
        }
        store.write(|tx| S::AiProjects::delete(tx, &who, &asked, now_ms()))?;
        Ok(gone)
    })
    .await?;
    for thread in gone {
        wordperch_signals::hub::forget(Forget::Thread {
            reader: reader.clone(),
            thread,
        });
    }
    api.shared_changed(&reader, Space::Project(id));
    Ok(no_content())
}

async fn space_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let (reader, token) = early_reader(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_project_not_found")?;
    let opened = catalog::reader(api, token, false).await?;
    let (project, shut) = found(api, &opened, &id).await?;
    let ids = account_ids(api, &reader).await?;
    let page = on_threads(api, move |t| {
        let store = t.tasks().store();
        let space = Space::Project(id.clone());
        let fences = fences::<S>(store, &reader, Some(&space))?;
        store.read(|db| {
            let ai = may_use_ai::<S>(db, &reader)?;
            let filter = Filter {
                project: Some(id.clone()),
                fences: Some(fences.clone()),
                ..Filter::default()
            };
            let mut chats = t
                .list(db, &reader, &filter, &accounts::<S>(reader.clone(), ids.clone()))?
                .threads;
            let shelf = if ai {
                S::AiSpaces::shelf(db, &reader, &space, &Sight { fences, shut })?
            } else {
                Shelf::default()
            };
            let all = chats.len();
            chats.retain(|chat| !chat.later);
            let count = chats.len();
            chats.truncate(CHATS);
            Ok::<_, Error>(json!({
                "project": project.wire(Mode::Full),
                "ai": ai,
                "chats": chats.wire(Mode::Full),
                "chatCount": count,
                "laterChats": all - count,
                "archivedChats": shelf.archived_chats,
                "known": shelf.known.wire(Mode::Full),
                "laterKnown": shelf.later,
            }))
        })
    })
    .await?;
    Ok(ok(&page))
}

async fn forget_all_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_project_not_found")?;
    let (who, asked) = (reader.clone(), id.clone());
    api.db(move |store| {
        store.write(|tx| {
            S::AiProjects::one(tx, &who, &asked)?;
            S::AiSpaces::forget_all(tx, &who, &Space::Project(asked.clone()), now_ms())
        })
    })
    .await?;
    api.shared_changed(&reader, Space::Project(id));
    Ok(no_content())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
