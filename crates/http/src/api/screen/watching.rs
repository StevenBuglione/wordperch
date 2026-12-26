use std::sync::Arc;

use axum::http::Method;
use axum::response::Response;
use wordperch_video_api::PictureKind;

use super::{artwork, films, play, wire};
use crate::Services;
use crate::api::account::{Call, Stop};
use crate::api::{Api, segment};

#[derive(Debug, Clone)]
pub(in crate::api) enum Watch {
    Shelf {
        display: bool,
    },
    Continue {
        display: bool,
    },
    Work {
        display: bool,
        work: String,
    },
    Picture {
        display: bool,
        work: String,
        kind: Option<PictureKind>,
    },
    Watched {
        display: bool,
        work: String,
    },
    OffTv(String),
    History,
    ForgetHistory,
    Report {
        display: bool,
        play: String,
    },
    End {
        display: bool,
        play: String,
    },
}

pub(super) fn route(method: &Method, rest: &str, display: bool) -> Option<Watch> {
    match (method, rest) {
        (&Method::GET, "video") => return Some(Watch::Shelf { display }),
        (&Method::GET, "video/continue") => return Some(Watch::Continue { display }),
        (&Method::GET, "video/history") if !display => return Some(Watch::History),
        (&Method::DELETE, "video/history") if !display => return Some(Watch::ForgetHistory),
        _ => {}
    }
    let rest = rest.strip_prefix("video/")?;
    if let Some(rest) = rest.strip_prefix("plays/") {
        return playing(method, rest, display);
    }
    let rest = rest.strip_prefix("works/")?;
    let (work, asked) = rest.split_once('/').unwrap_or((rest, ""));
    let work = segment(work)?;
    match (method, asked) {
        (&Method::GET, "") => Some(Watch::Work { display, work }),
        (&Method::PUT, "watched") => Some(Watch::Watched { display, work }),
        (&Method::PUT, "off-tv") if !display => Some(Watch::OffTv(work)),
        (&Method::GET, picture) => {
            let named = segment(picture.strip_prefix("artwork/")?)?;
            let kind = wire::picture_kind(&named);
            Some(Watch::Picture { display, work, kind })
        }
        _ => None,
    }
}

fn playing(method: &Method, rest: &str, display: bool) -> Option<Watch> {
    match (method, rest.split_once('/')) {
        (&Method::POST, Some((play, "report"))) => {
            let play = segment(play)?;
            Some(Watch::Report { display, play })
        }
        (&Method::DELETE, None) => {
            let play = segment(rest)?;
            Some(Watch::End { display, play })
        }
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Watch) -> Result<Response, Stop> {
    match route {
        Watch::Shelf { display } => films::shelf(api, &call.parts, display).await,
        Watch::Continue { display } => films::going(api, &call.parts, display).await,
        Watch::Work { display, work } => films::work(api, &call.parts, display, work).await,
        Watch::Picture { display, work, kind } => artwork::picture(api, &call.parts, display, work, kind).await,
        Watch::Watched { display, work } => films::watched(api, call, display, work).await,
        Watch::OffTv(work) => films::off_tv(api, call, work).await,
        Watch::History => films::history(api, &call.parts).await,
        Watch::ForgetHistory => films::forget_history(api, &call.parts).await,
        Watch::Report { display, play } => play::report(api, call, display, &play).await,
        Watch::End { display, play } => play::end(api, &call.parts, display, &play).await,
    }
}
