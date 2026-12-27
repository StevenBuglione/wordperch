use std::sync::Arc;
use std::time::Duration;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_content::film::{self, Subtitles};
use wordperch_content::helper::{Helper, Limits};
use wordperch_contract::types::{VideoLine, VideoSubtitleTrack, VideoSubtitles};
use wordperch_store::Error;
use wordperch_video_api::Format;

use super::measure::{self, shared};
use super::play::opened;
use super::streaming::admitted;
use super::wire;
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, ok};
use crate::api::plugins::blocking;

const LIMITS: Limits = Limits {
    timeout: Duration::from_mins(1),
    output_bytes: 16 << 20,
    ..measure::LIMITS
};

const fn readable(format: Format) -> bool {
    matches!(format, Format::Mp4 | Format::QuickTime)
}

fn track(found: Subtitles) -> VideoSubtitleTrack {
    let lines = found.lines.into_iter().map(|line| VideoLine {
        start_ms: wire::whole(line.start_ms),
        end_ms: wire::whole(line.end_ms),
        text: line.text,
    });
    VideoSubtitleTrack {
        id: found.track.to_string(),
        language: found.language,
        name: found.name,
        lines: lines.collect(),
    }
}

pub(super) async fn whole<S: Services>(api: &Arc<Api<S>>, parts: &Parts, part: &str) -> Result<Response, Stop> {
    let sending = admitted(api, parts, part).await?;
    let play = &sending.play;
    let (Some(helper), true) = (&api.prepare.helper, readable(play.format)) else {
        return Ok(ok(&VideoSubtitles { tracks: Vec::new() }));
    };
    let helper = Helper::new(helper.program(), LIMITS);
    let file = opened(api, &play.watcher, &play.video.source, &play.video.file.place).await?;
    let found = blocking(move || Ok(film::subtitles(&helper, shared(&file.file)))).await?;
    let found = found.map_err(|error| {
        tracing::warn!(%error, "the subtitles of a film could not be read");
        Stop::Fail(Error::Failure("video_unreachable"))
    })?;
    Ok(ok(&VideoSubtitles {
        tracks: found.into_iter().map(track).collect(),
    }))
}
