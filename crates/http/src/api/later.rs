#[cfg(test)]
mod tests;

use axum::http::{StatusCode, header};
use axum::response::Response;

use super::routes::{Library, Route};
use super::support::{Refused, private_json};
use super::{annotations, books, reading};

const NEVER_STORABLE: [&str; 13] = [
    "card_review_changed",
    "checkpoint_preconditions",
    "expected_json",
    "invalid_anchor",
    "invalid_card_grade",
    "invalid_checkpoint",
    "invalid_display_request",
    "invalid_finish",
    "invalid_note",
    "invalid_preferences",
    "note_not_found",
    "operation_reused",
    "request_too_large",
];

const SAID_AS_THEY_ARE: [&str; 5] = [
    "book_not_found",
    "checkpoint_reader_changed",
    "note_changed",
    "sign_in_required",
    "untrusted_origin",
];

pub(super) const fn waits_in_apps(route: &Route) -> bool {
    matches!(
        route,
        Route::Library(
            Library::Book(books::Route::AddNote { .. } | books::Route::Mark { .. })
                | Library::Annotation(
                    annotations::Route::ChangeNote(_)
                        | annotations::Route::DeleteNote(_)
                        | annotations::Route::Grade { .. }
                )
                | Library::Reading(reading::Route::SaveProgress(_) | reading::Route::SaveDisplayProgress(_))
        )
    )
}

pub(super) fn told(reply: Response) -> Response {
    let Some(Refused(code)) = reply.extensions().get::<Refused>() else {
        return reply;
    };
    let about_the_item = NEVER_STORABLE.contains(&code.as_str()) || SAID_AS_THEY_ARE.contains(&code.as_str());
    if about_the_item || !reply.status().is_client_error() {
        return reply;
    }
    tracing::info!(code, "what an app sent from its queue was refused for now");
    let mut later = private_json(
        StatusCode::SERVICE_UNAVAILABLE,
        &serde_json::json!({
            "code": "reader_unavailable",
            "because": code,
            "refused": reply.status().as_u16(),
        }),
    );
    if let Some(wait) = reply.headers().get(header::RETRY_AFTER) {
        later.headers_mut().insert(header::RETRY_AFTER, wait.clone());
    }
    later
}
