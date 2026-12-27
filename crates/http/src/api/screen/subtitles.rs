use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_content::film::{self, Line, Words};
use wordperch_content::helper::{Helper, Limits};
use wordperch_contract::types::{VideoLine, VideoSubtitleFile, VideoSubtitleTrack, VideoSubtitles};
use wordperch_store::Error;
use wordperch_video_api::{Format, Opened, Subtitles};

use super::measure::{self, shared};
use super::play::{Play, WHOLE, opened};
use super::streaming::admitted;
use super::{not_found, wire};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, ok};
use crate::api::plugins::blocking;
use crate::api::support::private;

const LIMITS: Limits = Limits {
    timeout: Duration::from_mins(1),
    output_bytes: 16 << 20,
    ..measure::LIMITS
};
const FILE: &str = "file-";

const fn readable(format: Format) -> bool {
    matches!(format, Format::Mp4 | Format::QuickTime)
}

fn id(at: usize) -> String {
    format!("{FILE}{at}")
}

pub(super) fn told(files: &[Subtitles], ticket: &str) -> Vec<VideoSubtitleFile> {
    let files = files.iter().enumerate().map(|(at, file)| VideoSubtitleFile {
        id: id(at),
        address: format!("api/v2/play/{WHOLE}/subtitles/{}?ticket={ticket}", id(at)),
        language: file.language.clone(),
        name: file.name.clone(),
        forced: file.forced,
        sounds: file.sounds,
    });
    files.collect()
}

fn lines(lines: Vec<Line>) -> Vec<VideoLine> {
    let lines = lines.into_iter().map(|line| VideoLine {
        start_ms: wire::whole(line.start_ms),
        end_ms: wire::whole(line.end_ms),
        text: line.text,
    });
    lines.collect()
}

fn inner(found: film::Subtitles) -> VideoSubtitleTrack {
    VideoSubtitleTrack {
        id: found.track.to_string(),
        language: found.language,
        name: found.name,
        forced: false,
        sounds: false,
        lines: lines(found.lines),
    }
}

fn unread(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "the subtitles of a film could not be read");
    Stop::Fail(Error::Failure("video_unreachable"))
}

async fn within<S: Services>(api: &Arc<Api<S>>, play: &Play, helper: &Helper) -> Result<Vec<VideoSubtitleTrack>, Stop> {
    if !readable(play.format) {
        return Ok(Vec::new());
    }
    let helper = Helper::new(helper.program(), LIMITS);
    let file = opened(api, &play.watcher, &play.video.source, &play.video.file.place).await?;
    let found = blocking(move || Ok(film::subtitles(&helper, shared(&file.file)))).await?;
    Ok(found.map_err(unread)?.into_iter().map(inner).collect())
}

async fn read<S: Services>(
    api: &Arc<Api<S>>,
    play: &Play,
    helper: &Helper,
    files: impl Iterator<Item = (usize, Subtitles)>,
) -> Result<Vec<VideoSubtitleTrack>, Stop> {
    let mut there: Vec<(usize, Subtitles, Opened)> = Vec::new();
    for (at, file) in files {
        match opened(api, &play.watcher, &play.video.source, &file.place).await {
            Ok(open) => there.push((at, file, open)),
            Err(Stop::Fail(Error::Failure("video_not_found"))) => {}
            Err(stop) => return Err(stop),
        }
    }
    if there.is_empty() {
        return Ok(Vec::new());
    }
    let helper = Helper::new(helper.program(), LIMITS);
    let (there, found) = blocking(move || {
        let asked = there.iter().map(|(_, file, open)| Words {
            file: shared(&open.file),
            language: file.language.clone(),
        });
        let found = film::words(&helper, asked.collect());
        Ok((there, found))
    })
    .await?;
    let found = there.into_iter().zip(found.map_err(unread)?);
    let tracks = found
        .filter(|(_, said)| !said.is_empty())
        .map(|((at, file, _), said)| VideoSubtitleTrack {
            id: id(at),
            language: file.language,
            name: file.name,
            forced: file.forced,
            sounds: file.sounds,
            lines: lines(said),
        });
    Ok(tracks.collect())
}

pub(super) async fn whole<S: Services>(api: &Arc<Api<S>>, parts: &Parts, part: &str) -> Result<Response, Stop> {
    let sending = admitted(api, parts, part).await?;
    let play = &sending.play;
    let Some(helper) = &api.prepare.helper else {
        return Ok(ok(&VideoSubtitles { tracks: Vec::new() }));
    };
    let mut tracks = within(api, play, helper).await?;
    let files = play.subtitles.iter().cloned().enumerate();
    tracks.extend(read(api, play, helper, files).await?);
    Ok(ok(&VideoSubtitles { tracks }))
}

fn clock(ms: i64) -> String {
    let (seconds, ms) = (ms / 1_000, ms % 1_000);
    format!(
        "{:02}:{:02}:{:02}.{ms:03}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn webvtt(lines: &[VideoLine]) -> Result<String, std::fmt::Error> {
    let mut out = "WEBVTT\n".to_owned();
    for line in lines {
        let text = line
            .text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        write!(out, "\n{} --> {}\n{text}\n", clock(line.start_ms), clock(line.end_ms))?;
    }
    Ok(out)
}

pub(super) async fn file<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    part: &str,
    track: &str,
) -> Result<Response, Stop> {
    let sending = admitted(api, parts, part).await?;
    let play = &sending.play;
    let mut files = play.subtitles.iter().cloned().enumerate();
    let one = files.find(|(at, _)| id(*at) == track).ok_or_else(not_found)?;
    let helper = api.prepare.helper.as_ref().ok_or_else(not_found)?;
    let found = read(api, play, helper, std::iter::once(one)).await?.pop();
    let lines = found.map_or_else(Vec::new, |found| found.lines);
    let text = webvtt(&lines).map_err(|_| Error::Internal("the subtitles could not be written"))?;
    let mut reply = text.into_response();
    let headers = reply.headers_mut();
    private(headers);
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/vtt; charset=utf-8"),
    );
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webvtt_keeps_the_times_rows_and_signs() {
        let line = |start_ms, end_ms, text: &str| VideoLine {
            start_ms,
            end_ms,
            text: text.to_owned(),
        };
        let lines = [
            line(1_000, 2_500, "Is that\nthe ferry?"),
            line(3_723_004, 3_724_000, "Salt & <light> --> more"),
        ];
        assert_eq!(
            webvtt(&lines).unwrap(),
            "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nIs that\nthe ferry?\n\n\
             01:02:03.004 --> 01:02:04.000\nSalt &amp; &lt;light&gt; --&gt; more\n"
        );
    }
}
