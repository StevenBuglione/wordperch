use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::catalog::reader;
use super::covers::{CoverRow, Picker, covers_asked};
use super::view;
use crate::Services;

#[derive(Debug, Serialize)]
struct GenreRow {
    name: String,
    books: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    covers: Option<Vec<CoverRow>>,
}

pub(in crate::api) async fn genres<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let covers = covers_asked(&parts.uri)?;
    let reader = reader(api, token, display).await?;
    let (_, view, is_ready) = view(api, &reader).await?;
    if !is_ready {
        return Ok(ok(&json!({ "genres": [] })));
    }
    let (principal, connection) = (reader.grant.id.clone(), reader.connection.clone());
    let genres: Vec<GenreRow> = api
        .db(move |store| {
            store.read(|db| {
                let genres = S::LibraryCatalogQuery::view_genres(&view, db)?;
                let mut rows: Vec<GenreRow> = genres
                    .iter()
                    .map(|genre| GenreRow {
                        name: genre.name.clone(),
                        books: genre.books.len(),
                        covers: None,
                    })
                    .collect();
                if let Some(many) = covers {
                    let picker = Picker {
                        db,
                        view: &view,
                        principal: &principal,
                        states: &S::LibraryCatalogStates::reading_states(db, &principal, &connection)?,
                        many,
                    };
                    let books = genres.into_iter().map(|genre| (genre.name, genre.books)).collect();
                    let mut shown = picker.rows::<S>(books)?;
                    for row in &mut rows {
                        row.covers = shown.remove(&row.name);
                    }
                }
                Ok::<_, wordperch_store::Error>(rows)
            })
        })
        .await?;
    Ok(ok(&json!({ "genres": genres })))
}
