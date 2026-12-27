use axum::extract::Request;
use axum::http::Method;

use super::routes::{Assisted, Library, Route};
use super::{
    ai, ai_accounts, ask, catch_up, chapter_question, detail, fallback, helpers, home, study_ops, test_me, voice,
};

pub(super) fn admits(route: &Route, request: &Request) -> bool {
    !matches!(route, Route::Assisted(Assisted::Voice(voice::Route::Live))) || fallback::upgrading(request.headers())
}

pub(super) fn pages(method: &Method, local: &str) -> Option<Route> {
    home::route(method, local)
        .map(Library::Home)
        .or_else(|| detail::route(method, local).map(Library::BookPage))
        .map(Route::Library)
}

pub(super) fn intelligence(method: &Method, local: &str) -> Option<Route> {
    ai::route(method, local)
        .map(Assisted::Ai)
        .or_else(|| ai_accounts::route(method, local).map(Assisted::AiAccounts))
        .or_else(|| voice::route(method, local).map(Assisted::Voice))
        .or_else(|| ask::route(method, local).map(Assisted::Ask))
        .or_else(|| study_ops::route(method, local).map(Assisted::StudyOps))
        .or_else(|| catch_up::route(method, local).map(Assisted::CatchUp))
        .or_else(|| test_me::route(method, local).map(Assisted::TestMe))
        .or_else(|| helpers::route(method, local).map(Assisted::Helpers))
        .or_else(|| chapter_question::route(method, local).map(Assisted::ChapterQuestion))
        .map(Route::Assisted)
}

pub(super) fn segment(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.contains('/') {
        return None;
    }
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .ok()
        .map(std::borrow::Cow::into_owned)
}
