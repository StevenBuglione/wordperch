use std::sync::Arc;

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::answers;
use wordperch_intelligence_api::assistant::models::Chat;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::projects::{MOVABLE, Project, Standing};
use wordperch_intelligence_api::rules::conversation::message_text;
use wordperch_intelligence_api::rules::history::{about, history};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::rules::spaces::{quoted, settle_text, with_sources};
use wordperch_intelligence_api::spaces::{SharedLedger, Sight, Space, SpacesCalls as _, Team, TeamBook, open};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_intelligence_api::threads::{Answer, Question};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::{Error, Result};

use super::super::super::Api;
use super::super::super::access::private_to_ai;
use super::super::super::account::Stop;
use super::super::super::ask::{Turned, talk};
use super::super::super::catalog::Reader;
use super::super::space::noted::{Around, Noted, notes};
use super::super::space::{self, fences};
use super::super::threads::text_of;
use super::found;
use crate::{Ports, Services};

const NAME: usize = 80;
const GOAL: usize = 200;

fn listed<S: Services>(db: &Connection, reader: &str, project: &Project) -> Result<String> {
    let mut parts = vec![format!("Project: {}", quoted(&project.name, NAME))];
    if !project.goal.is_empty() {
        parts.push(format!("The reader's goal for it: {}", quoted(&project.goal, GOAL)));
    }
    let mut told = Vec::new();
    for book in &project.books {
        match book.standing {
            Standing::Private => {}
            Standing::Closed => told.push(format!("Title: {}\nClosed: it can't be opened now.", book.title)),
            Standing::Open => {
                let edition = S::LibraryNotes::edition_for(db, reader, &book.id)?;
                let scope = edition.map(|edition| S::AiScope::read_scope::<Ports<S>>(db, reader, &edition, &book.id));
                let scope = scope.transpose()?.unwrap_or_else(Scope::default);
                told.push(format!("book_id: {}\n{}", book.id, about(&book.title, &scope)));
            }
        }
    }
    if told.is_empty() {
        told.push("It has no book that can be looked in now.".to_owned());
    }
    parts.extend(told);
    Ok(parts.join("\n\n"))
}

fn team(project: &Project) -> Vec<TeamBook> {
    let open = project.books.iter().filter(|book| book.standing == Standing::Open);
    open.map(|book| TeamBook {
        id: book.id.clone(),
        title: book.title.clone(),
    })
    .collect()
}

async fn chat<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    project: Project,
    question: &mut Question,
    ledger: &SharedLedger,
) -> std::result::Result<Chat, Stop> {
    let (who, thread) = (reader.grant.id.clone(), question.thread.id.clone());
    let (words, shared) = (text_of(&question.message), Arc::clone(ledger));
    let (listed, known, noted, told) = api
        .db(move |store| {
            let space = Space::Project(project.id.clone());
            let fences = fences::<S>(store, &who, Some(&space))?;
            store.read(|db| {
                let Some(team) = open(&shared).team.clone() else {
                    return Err(Error::Failure("server_error"));
                };
                let told = S::AiSpaces::told_of(db, &thread, &team.shut)?;
                let sight = Sight {
                    fences,
                    shut: team.shut,
                };
                let known = S::AiSpaces::brief(db, &space, &sight, &mut open(&shared), now_ms())?;
                let around = Around::Project(&team.books);
                let noted = notes::<S>(db, &who, around, &words, Noted::Written(&shared))?;
                Ok((listed::<S>(db, &who, &project)?, known, noted, told))
            })
        })
        .await?;
    question.earlier.retain(|message| !told.contains(&message.id));
    Ok(Chat {
        title: utf16::take(&text_of(&question.message), 300).into_owned(),
        question: message_text(&question.message),
        history: history(&question.earlier),
        about: Some(listed),
        several: true,
        known,
        notes: noted,
        ..Chat::default()
    })
}

pub(in crate::api::ai) async fn project_answer<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    project: &str,
    mut question: Question,
) -> std::result::Result<Answer, Stop> {
    if !MOVABLE.contains(&question.thread.mode.as_str()) {
        return Err(Stop::Fail(Error::Failure("ai_thread_mode_unsupported")));
    }
    let id = reader.grant.id.clone();
    let (project, shut) = found(api, reader, project).await?;
    let opened = api.ledgers.open(&id, &question.thread.id, &question.operation);
    open(&opened.ledger).team = Some(Team {
        project: project.id.clone(),
        books: team(&project),
        shut,
    });
    let chat = Box::pin(chat(api, reader, project, &mut question, &opened.ledger)).await?;
    let turned = Turned {
        choice: &question.choice,
        operation: &question.operation,
        link: Some(&question.link),
        over: None,
    };
    let written = Box::pin(talk(api, reader, chat, turned)).await;
    let depends = space::finish(api, &id, &question.thread.id).await?;
    let used = open(&opened.ledger).drew_on.clone();
    let private = api.db(move |store| {
        store.read(|db| {
            let used: Vec<&str> = used.iter().map(String::as_str).collect();
            private_to_ai::<S>(db, &id, &used)
        })
    });
    if private.await?.contains(&true) {
        return Err(Stop::Fail(Error::Failure("intelligence_book_private")));
    }
    let mut ledger = open(&opened.ledger);
    let text = settle_text(&written?.text, &mut ledger);
    let answer = with_sources(answers::chat_parts(text), &ledger);
    drop(ledger);
    Ok(Answer { depends, ..answer })
}
