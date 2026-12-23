use super::{Checked, Finding, READER, everything, inside, named, wrong};
use crate::Plugin;
use crate::music::{Item, Kind, Music, Stream};
use crate::test_host::{ServiceFault, TestHost};

fn song<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Result<Item, Finding> {
    let items = everything(host)?;
    if let Some(track) = items.iter().find(|item| item.kind == Kind::Track) {
        return Ok(track.clone());
    }
    for item in &items {
        if let Some(track) = inside(&host().listener(READER), item)?.into_iter().next() {
            return Ok(track);
        }
    }
    wrong(
        "no album or playlist you recorded has a track to play",
        "Record the tracks of an album or playlist.",
    )
}

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    named(&host(), "music-stream", r#""STREAMS" in "plays""#)
}

pub fn a_track_plays_from_any_point<P: Plugin + Music + Stream + Default>(host: fn() -> TestHost<P>) -> Checked {
    let track = song(host)?;
    let play = |offset: u64| {
        host().listener(READER).open(&track.id, offset).or_else(|failure| {
            wrong(
                &format!("open() failed for '{}' from byte {offset}: {failure:?}", track.title),
                "Record the audio your service sends, and return a Track that passes it on.",
            )
        })
    };
    let (info, whole) = play(0)?;
    let length = u64::try_from(whole.len()).unwrap_or(u64::MAX);
    if whole.is_empty() || info.length != length {
        return wrong(
            &format!("the track says it is {} bytes long and has {length}", info.length),
            "Return the whole track's length in AudioInfo, whatever point it was opened from.",
        );
    }
    for offset in [1, length / 2, length - 1, length, length + 10] {
        let (info, rest) = play(offset)?;
        let at = usize::try_from(offset).unwrap_or(usize::MAX).min(whole.len());
        if info.length != length || Some(rest.as_slice()) != whole.get(at..) {
            return wrong(
                &format!("opened from byte {offset}, the track isn't the same track from that byte on"),
                "Use media::open with the offset you are given. It skips what a service can't.",
            );
        }
    }
    Ok(())
}

pub fn a_track_cut_short_is_a_failure<P: Plugin + Music + Stream + Default>(host: fn() -> TestHost<P>) -> Checked {
    let track = song(host)?;
    if host().manifest().service.is_none() {
        return Ok(());
    }
    let cut = host().with_service_fault(ServiceFault::Cut);
    if cut.listener(READER).open(&track.id, 0).is_ok() {
        return wrong(
            "the connection ended early, and the track looked complete",
            "Return the error from Media::read out of Track::next. None means the end.",
        );
    }
    Ok(())
}

pub fn only_audio_is_played<P: Plugin + Music + Stream + Default>(host: fn() -> TestHost<P>) -> Checked {
    let track = song(host)?;
    if host().manifest().service.is_none() {
        return Ok(());
    }
    let page = ServiceFault::Status {
        status: 200,
        retry_after: None,
        body: "<html>Sign in</html>".to_owned(),
    };
    if host()
        .with_service_fault(page)
        .listener(READER)
        .open(&track.id, 0)
        .is_ok()
    {
        return wrong(
            "a web page was passed on as audio",
            "Check the answer's status and content type before returning a Track.",
        );
    }
    Ok(())
}
