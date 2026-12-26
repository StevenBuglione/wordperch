use sha2::{Digest as _, Sha256};
use wordperch_contract::types::{
    VideoCard, VideoKind, VideoMark, VideoPicture, VideoPictureKind, VideoPlace, VideoWithin,
};
use wordperch_video_api::{Card, Kind, Mark, PictureKind, Place};

pub(super) fn whole(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(super) fn version(stamp: &str) -> String {
    let digest = Sha256::digest(stamp);
    wordperch_crypto::tokens::to_hex(digest.get(..12).unwrap_or_default())
}

pub(super) fn picture_kind(name: &str) -> Option<PictureKind> {
    match name {
        "poster" => Some(PictureKind::Poster),
        "backdrop" => Some(PictureKind::Backdrop),
        "still" => Some(PictureKind::Still),
        _ => None,
    }
}

const fn kind(kind: Kind) -> VideoKind {
    match kind {
        Kind::Series | Kind::Collection => VideoKind::Series,
        Kind::Season => VideoKind::Season,
        Kind::Episode => VideoKind::Episode,
        Kind::Film | Kind::Clip => VideoKind::Film,
    }
}

pub(super) fn pictures(card: Card) -> Vec<VideoPicture> {
    let pictures = card.pictures.into_iter().map(|(kind, stamp)| VideoPicture {
        kind: match kind {
            PictureKind::Poster => VideoPictureKind::Poster,
            PictureKind::Backdrop => VideoPictureKind::Backdrop,
            PictureKind::Still => VideoPictureKind::Still,
        },
        version: version(&stamp),
    });
    pictures.collect()
}

fn place(place: Place) -> VideoPlace {
    VideoPlace {
        position_ms: whole(place.at_ms),
        duration_ms: place.duration_ms.map(whole),
        going: place.going,
        watched: place.finished,
        changed_at: place.changed_at,
        device: place.said_by,
    }
}

pub(super) fn card(mut card: Card) -> VideoCard {
    let within = card.within.take().map(|within| VideoWithin {
        series: within.series,
        title: within.title,
        season: within.season.map(i64::from),
        episode: within.episode.map(i64::from),
    });
    VideoCard {
        work: card.work.clone(),
        kind: kind(card.kind),
        title: card.title.clone(),
        year: card.year.map(i64::from),
        duration_ms: card.duration_ms.map(whole),
        place: card.place.take().map(place),
        within,
        pictures: pictures(card),
    }
}

pub(super) fn cards(found: Vec<Card>) -> Vec<VideoCard> {
    found.into_iter().map(card).collect()
}

pub(super) fn marks(found: Vec<Mark>) -> Vec<VideoMark> {
    let marks = found.into_iter().map(|mark| VideoMark {
        start_ms: whole(mark.start_ms),
        title: mark.title,
    });
    marks.collect()
}
