use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::adding::{Adding as _, Audience, Listed};
use wordperch_sources_api::Sources as _;
use wordperch_sources_api::books::{Books as _, Choice, Offer};
use wordperch_sources_api::records::{BookQuery, BookRecord, Identifier, Question};
use wordperch_sources_api::source::{Answer, Answered, MOST_CANDIDATES};
use wordperch_store::{Error, Result, now};

use super::super::super::access;
use super::super::super::account::{Call, Stop, ok, personal};
use super::super::super::{Api, catalog};
use super::super::details::{self, own};
use super::super::shown::{self, at};
use super::{Source, fields, fitting, keep_years, may_leave, named, settle, sources};
use crate::Services;

const INVALID: Error = Error::Failure("invalid_answer");

type Changed<T> = std::result::Result<T, Stop>;

async fn change<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: &str,
    work: impl FnOnce(&Connection, &Listed, i64) -> Result<T> + Send + 'static,
) -> Changed<T> {
    let who = access::of(parts)?.clone();
    let (places, item) = (api.places(), id.to_owned());
    personal(api, parts, false, true, move |db, grant, now| {
        let own = own::<S>(db, at(&places, &grant.id, now), &who, &item)?;
        if !own.editable {
            return Err(Error::Failure("permission_denied"));
        }
        let listed = Listed {
            entry: own.entry,
            audience: own.audience,
            reader: Some(grant.id.clone()),
        };
        work(db, &listed, now)
    })
    .await
}

pub(in crate::api::adding) async fn answered<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: &str,
    input: &t::AddedBookAnswer,
) -> Changed<bool> {
    let (offer, candidate) = (input.question.clone(), input.candidate.clone());
    let asking = sources(api).await?;
    let done = change(api, parts, id, move |db, listed, now| {
        let book = named(&listed.entry);
        match S::SourceBooks::choose(db, book, &offer, candidate.as_deref(), now)? {
            Choice::NoSuchOffer => Ok(None),
            Choice::NotOffered => Err(INVALID),
            Choice::Done => {
                let introductions = super::introductions(&asking);
                settle::<S>(db, listed, &introductions, now)?;
                Ok(Some(listed.audience))
            }
        }
    })
    .await?;
    if let Some(audience) = done {
        refresh(api, parts, audience).await?;
    }
    Ok(done.is_some())
}

async fn refresh<S: Services>(api: &Arc<Api<S>>, parts: &Parts, audience: Audience) -> Changed<()> {
    api.added_changed();
    api.adding.looking.nudge();
    let reader = personal(api, parts, false, false, |_, grant, _| Ok(grant.id.clone())).await?;
    catalog::native::list(api, &reader).await?;
    api.home.catalog_changed();
    api.tell_the_others(&reader, audience);
    Ok(())
}

pub(in crate::api::adding) async fn again<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
) -> Changed<Response> {
    let on = !sources(api).await?.is_empty();
    change(api, parts, &id, move |db, listed, _| {
        if on && may_leave::<S>(db, &listed.entry)? {
            S::SourceBooks::again(db, named(&listed.entry), true)?;
        }
        Ok(())
    })
    .await?;
    api.adding.looking.nudge();
    Ok(ok(&shown::one(api, parts, id).await?))
}

pub(in crate::api::adding) async fn leave<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
) -> Changed<Response> {
    let audience = change(api, parts, &id, |db, listed, now| {
        for field in details::EDITABLE {
            S::Adding::take_back(db, &listed.entry, field, now)?;
        }
        S::SourceBooks::leave(db, named(&listed.entry))?;
        S::Adding::looked_up(db, &listed.entry, &[], now)?;
        keep_years::<S>(db, &listed.entry, &[], now)?;
        fitting::lift::<S>(
            db,
            &listed.entry,
            listed.audience,
            wordperch_library_api::fitting::Lifted::Edited(None),
            now,
        )?;
        Ok(listed.audience)
    })
    .await?;
    refresh(api, parts, audience).await?;
    Ok(ok(&shown::one(api, parts, id).await?))
}

fn question(input: t::AddedBookSearch) -> Option<Question> {
    let words = |text: Option<String>| text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
    if let Some(isbn) = words(input.isbn) {
        let value = wordperch_content::naming::isbn13(Some(&isbn))?;
        return Some(Question::ReadBook(Identifier {
            kind: "isbn".to_owned(),
            value,
        }));
    }
    let title = words(input.title)?;
    (title.len() <= 512).then(|| {
        Question::FindBooks(BookQuery {
            title,
            authors: words(input.author).into_iter().collect(),
            ..BookQuery::default()
        })
    })
}

fn can_answer(source: &Source, question: &Question) -> bool {
    let about = source.introduction().books.as_ref();
    about.is_some_and(|about| match question {
        Question::ReadBook(number) => about.reads.contains(&number.kind),
        Question::FindBooks(_) => about.finds,
        Question::ReadPerson(_) | Question::FindPeople(_) => false,
    })
}

pub(super) struct Heard {
    pub(super) source: String,
    pub(super) version: String,
    name: String,
    pub(super) answered: Option<Answered<Vec<BookRecord>>>,
}

pub(super) async fn ask_all<S: Services>(api: &Arc<Api<S>>, question: Question, open: bool) -> Result<Vec<Heard>> {
    let mut asking = sources(api).await?;
    asking.retain(|source| can_answer(source, &question));
    let question = Arc::new(question);
    let mut answers = Vec::with_capacity(asking.len());
    for source in asking {
        let about = Arc::clone(&source);
        let allowance = api
            .db(move |store| store.read(|db| Ok(S::SourceBooks::allowance(db, about.introduction(), now())?)))
            .await?;
        let asked = Arc::clone(&question);
        let about = source.introduction().clone();
        let answer =
            (open && allowance > 0).then(|| tokio::spawn(async move { source.books(&asked, allowance).await }));
        answers.push((about, answer));
    }
    let mut heard = Vec::with_capacity(answers.len());
    for (about, answer) in answers {
        let answered = match answer {
            Some(answer) => answer.await.ok(),
            None => None,
        };
        heard.push(Heard {
            source: about.id,
            version: about.version,
            name: about.name,
            answered,
        });
    }
    Ok(heard)
}

fn offered<S: Services>(db: &Connection, listed: &Listed, heard: Vec<Heard>, now: i64) -> Result<(Offer, Vec<String>)> {
    let (mut found, mut silent, mut left) = (Vec::new(), Vec::new(), MOST_CANDIDATES);
    for one in heard {
        let Some(answered) = one.answered else {
            silent.push(one.name);
            continue;
        };
        S::Sources::spent(db, &one.source, answered.requests, now)?;
        S::SourceBooks::noted(db, &one.source, &answered.answer, now)?;
        match answered.answer {
            Answer::Found(mut records) => {
                records.truncate(left);
                left -= records.len();
                found.push((one.source, records));
            }
            Answer::Nothing => {}
            Answer::Busy { .. } | Answer::Failed(_) => silent.push(one.name),
        }
    }
    Ok((S::SourceBooks::offer(db, named(&listed.entry), found)?, silent))
}

pub(in crate::api::adding) async fn search<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Changed<Response> {
    let input: t::AddedBookSearch = call.json(4096, "invalid_answer").await?;
    let question = question(input).ok_or(Stop::Fail(INVALID))?;
    let open = change(api, &call.parts, &id, |db, listed, _| may_leave::<S>(db, &listed.entry)).await?;
    let heard = ask_all(api, question, open).await?;
    let (offer, silent) = change(api, &call.parts, &id, move |db, listed, now| {
        offered::<S>(db, listed, heard, now)
    })
    .await?;
    Ok(ok(&t::AddedBookSearched {
        question: offer.id,
        candidates: offer.books.into_iter().map(fields::candidate).collect(),
        silent,
    }))
}
