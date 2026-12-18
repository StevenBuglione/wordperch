//! A book's metadata suggestions from plugins' metadata sources (`GET /api/v2/books/{id}/suggestions`).
//!
//! The book must be one the reader may open. Each source of each plugin that may serve the reader is asked with the
//! book's title, on the plugin's own instance, within `LOOKUP_TIMEOUT`; a source that fails or takes too long adds
//! nothing. At most five candidates per source, in the source's order, each cut to the limits [`fields`] sets.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_api::types::{Suggestion, SuggestionFields, Suggestions};
use wordperch_domain::utf16::take;
use wordperch_plugins::bindings::exports::wordperch::plugin::metadata::MetadataCandidate;
use wordperch_plugins::bindings::wordperch::plugin::types::BookQuery;
use wordperch_plugins::{CallError, LOOKUP_TIMEOUT};

use super::{Plugins, Who, cookie_reader, reader_token};
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::support::private_json;

pub(super) async fn serve(api: &Arc<Api>, plugins: &Plugins, parts: &Parts, book: String) -> Result<Response, Stop> {
    // `active()`, then `detail(token, id)`: the reader's own session (or key), and the book as they may open it, a
    // borrowed one through the lender's access.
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
                Err(why) => tracing::info!(target: "wordperch_plugins", "plugin {} lookup failed: {why}", running.id()),
            }
        }
    }
    Ok(private_json(StatusCode::OK, &Suggestions { suggestions }))
}

/// A candidate's fields: the description cut to 4000 UTF-16 code units, at most 20 subjects, and a link only when
/// it is https.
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
