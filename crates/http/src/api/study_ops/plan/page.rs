use crate::hosts::{Cache, Choice, Operations, Ticket};
use std::sync::Arc;
use wordperch_core::language::Language;
use wordperch_intelligence_api::assistant::models::{Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::study::cache::Cache as _;
use wordperch_intelligence_api::study::operations::Operations as _;

use wordperch_intelligence_api::rules::scope::{Scope, unprinted};
use wordperch_intelligence_api::rules::study::{
    Progress, StudyHistory, StudyPage, StudyRequest, StudySource, build_study_page, source_only_question,
};
use wordperch_intelligence_api::tasks::wire::{Mode, Wire};

use wordperch_store::now;

use super::super::{Api, Stop, stale};
use super::compare::compares_with;
use super::{Planned, Studied, Work, current, encoded, immediate, require_current};
use crate::api::ai::connected::choice_for;
use crate::api::catalog::Reader;
use crate::api::running;
use crate::{Ports, Services};

pub(super) async fn plan_page<S: Services>(
    api: &Arc<Api<S>>,
    studied: Studied<'_>,
    (edition, original): (&str, Option<&Arc<Ticket<S>>>),
    input: &StudyRequest,
    history: StudyHistory,
    operations: &Operations<S>,
) -> Result<Planned<S>, Stop> {
    let Studied { reader, book } = studied;
    let (r, b, e) = (reader.clone(), book.to_owned(), edition.to_owned());
    let asked = input.sources();
    let (reading, sources) = api
        .db(move |store| {
            store.read(|db| {
                current::<S>(db, &r, &b, &e)?;
                let reading = S::AiScope::read_scope::<Ports<S>>(db, &r.grant.id, &e, &b)?;
                let sources = S::AiScope::sources::<Ports<S>>(db, &e, &reading, &asked)?;
                Ok((reading, sources))
            })
        })
        .await?;
    if let Some(page) = resumed(input, &history, &reading) {
        return Ok(immediate(operations, reader, book, edition, input, page));
    }
    if input.resume_only {
        return Err(stale());
    }
    let preview = build_study_page(
        input,
        reading.up_to,
        &sources,
        None,
        Progress::new(&history.summary(), history.record.complete).numbered(reading.numbered),
    );
    if let Some(original) = original {
        compares_with::<S>(original, &sources, reading.up_to, edition)?;
    }
    if sources.is_empty() {
        let page = caught_up(api, studied, edition, preview).await?;
        return Ok(immediate(operations, reader, book, edition, input, page));
    }
    let choice = chosen(api, studied, input).await?;
    if choice.is_none() && source_only_question(input, &sources).is_some() {
        return Ok(immediate(operations, reader, book, edition, input, preview));
    }
    let read = Read {
        sources,
        history,
        up_to: reading.up_to,
        numbered: reading.numbered,
        preview,
        choice,
    };
    Ok(sealed(
        operations,
        &api.study.cache,
        reader,
        (book, edition),
        input,
        read,
    ))
}

pub(super) fn resumed(input: &StudyRequest, history: &StudyHistory, reading: &Scope) -> Option<StudyPage> {
    if input.mode != "quiz" || input.restart {
        return None;
    }
    let active = history.active.as_ref().filter(|a| a.authorized(reading))?;
    let different = input.note_id.is_some() || input.chapter.is_some() && input.chapter != active.chapter;
    Some(StudyPage {
        mode: if different { "resume" } else { "quiz" }.into(),
        record: history.summary(),
        cached: true,
        numbered: unprinted(reading.numbered),
        ..active.clone()
    })
}

pub(super) async fn caught_up<S: Services>(
    api: &Arc<Api<S>>,
    studied: Studied<'_>,
    edition: &str,
    preview: StudyPage,
) -> Result<StudyPage, Stop> {
    let (r, b, e) = (studied.reader.clone(), studied.book.to_owned(), edition.to_owned());
    let ahead = api
        .db(move |store| {
            store.read(|db| {
                current::<S>(db, &r, &b, &e)?;
                S::AiScope::behind::<Ports<S>>(db, &r.grant.id, &b)
            })
        })
        .await?;
    Ok(if ahead {
        StudyPage {
            mode: "catchUp".into(),
            ..preview
        }
    } else {
        preview
    })
}

pub(super) async fn chosen<S: Services>(
    api: &Arc<Api<S>>,
    studied: Studied<'_>,
    input: &StudyRequest,
) -> Result<Option<Choice<S>>, Stop> {
    let routes = running::routes(api).await?;
    let (r, b, mode) = (studied.reader.clone(), studied.book.to_owned(), input.mode.clone());
    let requested = choice_for(api, &r.grant.id, Some(&b), &mode, input.choice.clone()).await?;
    Ok(api
        .db(move |store| {
            store.read(|db| {
                require_current::<S>(db, &r, now())?;
                S::AiModels::resolve(db, &r.grant.id, Some(&b), &mode, requested.as_deref(), &routes)
            })
        })
        .await?)
}

pub(super) struct Read<S: Services> {
    sources: Vec<StudySource>,
    history: StudyHistory,
    up_to: Option<i32>,
    numbered: bool,
    preview: StudyPage,
    choice: Option<Choice<S>>,
}

pub(super) fn sealed<S: Services>(
    operations: &Operations<S>,
    cache: &Cache<S>,
    reader: &Reader,
    (book, edition): (&str, &str),
    input: &StudyRequest,
    read: Read<S>,
) -> Planned<S> {
    let Read {
        sources,
        history,
        up_to,
        numbered,
        preview,
        choice,
    } = read;
    let quiz = input.mode == "quiz";
    let sealing = Sealing::<S> {
        reader,
        book,
        edition,
        input,
        sources: &sources,
        history: &history,
        up_to,
        choice: choice.as_ref(),
    };
    let key = study_key(operations, &sealing);
    let revision = if quiz {
        history.revision.to_string()
    } else {
        String::new()
    };
    let proof = operations.seal(&[
        &key,
        &revision,
        input.operation_id.as_deref().unwrap_or_default(),
        input.compare_to.as_deref().unwrap_or_default(),
    ]);
    let cached = if choice.is_none() || input.restart {
        None
    } else {
        cache.get(&key)
    };
    let dispatch = cached.is_none() && choice.is_some();
    let first = if dispatch {
        StudyPage {
            preparing: true,
            questions: Vec::new(),
            ..preview.clone()
        }
    } else {
        preview.clone()
    };
    Planned {
        preview: first,
        edition: edition.to_owned(),
        proof,
        dispatch,
        choice,
        comparison_allowed: false,
        cost: None,
        original: None,
        language: Language::default(),
        work: Some(Work {
            input: input.clone(),
            sources,
            history,
            page: preview,
            up_to,
            numbered,
            key,
            cached,
        }),
    }
}

pub(super) struct Sealing<'a, S: Services> {
    reader: &'a Reader,
    book: &'a str,
    edition: &'a str,
    input: &'a StudyRequest,
    sources: &'a [StudySource],
    history: &'a StudyHistory,
    up_to: Option<i32>,
    choice: Option<&'a Choice<S>>,
}

pub(super) fn study_key<S: Services>(operations: &Operations<S>, sealing: &Sealing<'_, S>) -> String {
    let &Sealing {
        reader,
        book,
        edition,
        input,
        sources,
        history,
        up_to,
        choice,
    } = sealing;
    let bare = StudyRequest {
        operation_id: None,
        compare_to: None,
        ..input.clone()
    };
    let sources_json = serde_json::Value::Array(sources.iter().map(|s| s.wire(Mode::Lean)).collect()).to_string();
    let weak = if input.mode == "quiz" {
        serde_json::to_string(&history.record.weak).unwrap_or_default()
    } else {
        String::new()
    };
    let reach = up_to.map_or_else(|| "null".to_owned(), |u| u.to_string());
    let profile = choice.map_or_default(Choice::<S>::profile);
    let generation = choice.map_or_default(|c| c.model().to_owned());
    let revisions = choice.map_or_else(
        || ("null".to_owned(), "null".to_owned()),
        |c| (c.gate().preferences.to_string(), c.gate().book.to_string()),
    );
    operations.seal(&[
        "study-v1",
        &reader.grant.id,
        book,
        edition,
        &profile,
        &generation,
        &revisions.0,
        &revisions.1,
        &reach,
        &encoded(&bare),
        &sources_json,
        &weak,
    ])
}
