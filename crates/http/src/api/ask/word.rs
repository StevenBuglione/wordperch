use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_intelligence_api::assistant::models::ModelsCalls as _;
use wordperch_intelligence_api::tasks::store::Link;

use axum::response::Response;
use wordperch_core::{thrown, utf16};
use wordperch_intelligence_api::rules::words::{Dictionary, Lookup, WordInput, WordLocation, WordLookup};
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Call, Stop, ok};
use super::super::book::with_book_titled;
use super::super::catalog::{Reader, reader};
use super::super::running::{self, Calls};
use super::{WordRequest, checked, choose, refused, scope_of, write_request};
use crate::{Ports, Services};

pub(in crate::api) fn dictionary() -> Result<Option<Arc<Dictionary>>, Stop> {
    static LOADED: Mutex<Option<HashMap<String, Option<Arc<Dictionary>>>>> = Mutex::new(None);
    let Some(path) = std::env::var("WORDPERCH_DICTIONARY")
        .ok()
        .filter(|p| !utf16::is_blank(p))
    else {
        return Ok(None);
    };
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    let loaded = loaded.get_or_insert_with(HashMap::new);
    if let Some(found) = loaded.get(&path) {
        return Ok(found.clone());
    }
    let file = std::path::Path::new(&path);
    let read = if file.is_file() {
        let fail = |message: String| Stop::Fail(Error::Unhandled(message));
        let bytes = std::fs::read(file).map_err(|_| fail(path.clone()))?;
        let text = String::from_utf8(bytes).map_err(|e| {
            let length = thrown::malformed_utf8(e.as_bytes()).unwrap_or(1);
            fail(format!("Input length = {length}"))
        })?;
        Some(Arc::new(Dictionary::read(&text)))
    } else {
        None
    };
    loaded.insert(path, read.clone());
    Ok(read)
}

pub(in crate::api) async fn word<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: WordRequest,
    dictionary: Option<Arc<Dictionary>>,
    link: Option<&Link>,
) -> Result<WordLookup, Stop> {
    let length = |text: &Option<String>| text.as_deref().map_or(0, utf16::utf16_len);
    if utf16::utf16_len(&input.word) > 80
        || length(&input.sentence) > 2000
        || length(&input.translate_to) > 8
        || input
            .operation_id
            .as_deref()
            .is_some_and(|o| !wordperch_core::reading::shared::is_uuid(o))
        || input.location.is_some() && (input.operation_id.is_none() || input.sentence.is_some())
    {
        return Err(refused("invalid_word"));
    }
    let (_, edition, scope) = scope_of(api, reader, book).await?;
    let choice = choose(
        api,
        reader,
        Some(book),
        "word",
        input.choice.clone(),
        input.model.as_deref(),
    )
    .await?;
    let (key, define) = (input.operation_id.clone(), input.define);
    let asked = WordInput {
        word: input.word,
        sentence: input.sentence,
        translate_to: input.translate_to,
        define,
        location: input.location.map(|l| WordLocation {
            edition: l.edition,
            href: l.href,
            start: l.start,
            end: l.end,
        }),
    };
    let model = choice.is_some();
    let mut lookup = Lookup::start(&scope, Some(&edition), &asked, dictionary.as_deref(), model).map_err(refused)?;
    let calls = Calls {
        api: Arc::clone(api),
        reader: reader.clone(),
        book: book.to_owned(),
        edition,
        scope: Arc::new(scope),
        note: None,
    };
    let Some(choice) = choice else {
        lookup.translate(false);
        checked(api, &calls, None).await?;
        return Ok(lookup.out);
    };
    let tasks = running::tasks(api)?;
    let runner = calls.runner(calls.gated(&tasks, None, link));
    if let Some((word, sentence)) = lookup.define().map(|(w, s)| (w.to_owned(), s.to_owned())) {
        let reply = S::AiModels::run_word::<Ports<S>>(&runner, &choice, &word, &sentence, None, key.as_deref()).await;
        S::AiModels::looked_up(|r| lookup.defined(r), reply)?;
    }
    if let Some((word, sentence, language)) = lookup.translate(true) {
        let operation = key.as_deref().map(|key| {
            if define {
                wordperch_core::java::name_uuid(format!("translate:{key}").as_bytes())
            } else {
                key.to_owned()
            }
        });
        let reply =
            S::AiModels::run_word::<Ports<S>>(&runner, &choice, &word, &sentence, Some(language), operation.as_deref())
                .await;
        S::AiModels::looked_up(|r| lookup.translated(r), reply)?;
    }
    with_book_titled(api, reader, book).await?;
    checked(api, &calls, Some(&choice)).await?;
    Ok(lookup.out)
}

pub(super) async fn word_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
) -> Result<Response, Stop> {
    let (token, input): (_, WordRequest) = write_request(api, call, false, "invalid_word").await?;
    let dictionary = dictionary()?;
    let reader = reader(api, token, false).await?;
    Ok(ok(&word(api, &reader, &book, input, dictionary, None).await?))
}
