use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{Suggestion, SuggestionFields, Suggestions};
use wordperch_core::utf16::take;
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::running::{CallError, LOOKUP_TIMEOUT, Running as _};
use wordperch_plugins_api::types::{BookQuery, MetadataCandidate};

use super::{Plugins, Who, cookie_reader, reader_token};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::support::private_json;

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
    book: String,
) -> Result<Response, Stop> {
    let token = reader_token(api, parts).await?;
    let reader = cookie_reader(api, token).await?;
    let title = crate::api::book::with_book_titled(api, &reader, &book).await?;
    plugins.books.saw(&reader.grant.id, &book);
    let who = Who::Reader {
        reader: Box::new(reader),
    };
    let gate = who.gate(plugins).await?;
    let query = BookQuery {
        title,
        authors: Vec::new(),
        isbn: None,
        language: None,
    };
    let mut suggestions = Vec::new();
    for running in plugins.host.running() {
        if !gate.serves(running.id()) {
            continue;
        }
        for source in &running.contributions().metadata_sources {
            match running.lookup(&source.id, &query, LOOKUP_TIMEOUT).await {
                Ok(found) => suggestions.extend(found.into_iter().take(5).map(|candidate| Suggestion {
                    plugin: running.id().to_owned(),
                    source: source.label.clone(),
                    fields: fields(candidate),
                })),
                Err(CallError::Unavailable) => {}
                Err(why) => {
                    tracing::info!(target: "wordperch_plugins", plugin = running.id(), %why, "a plugin's lookup failed");
                }
            }
        }
    }
    Ok(private_json(StatusCode::OK, &Suggestions { suggestions }))
}

fn fields(candidate: MetadataCandidate) -> SuggestionFields {
    SuggestionFields {
        reference: candidate.reference,
        title: candidate.title,
        authors: candidate.authors,
        description: candidate.description.map(|d| take(&d, 4000).into_owned()),
        first_published_year: candidate.first_published_year.map(i64::from),
        subjects: candidate.subjects.into_iter().take(20).collect(),
        isbn13: candidate.isbn13,
        page_count: candidate.page_count.map(i64::from),
        link: candidate.link.filter(|link| link.starts_with("https://")),
    }
}
