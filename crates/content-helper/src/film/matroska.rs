use wordperch_content::film::{Film, MOST_MARKS, Mark};

use super::bytes::{Source, number};
use super::mark;

pub(super) const START: [u8; 4] = [0x1A, 0x45, 0xDF, 0xA3];

const SEGMENT: u64 = 0x1853_8067;
const SEEK_HEAD: u64 = 0x114D_9B74;
const SEEK: u64 = 0x4DBB;
const SEEK_ID: u64 = 0x53AB;
const SEEK_PLACE: u64 = 0x53AC;
const INFO: u64 = 0x1549_A966;
const TIME_UNIT: u64 = 0x2A_D7B1;
const LENGTH: u64 = 0x4489;
const TRACKS: u64 = 0x1654_AE6B;
const TRACK: u64 = 0xAE;
const TRACK_KIND: u64 = 0x83;
const CODEC: u64 = 0x86;
const PICTURE: u64 = 0xE0;
const WIDTH: u64 = 0xB0;
const HEIGHT: u64 = 0xBA;
const CLUSTER: u64 = 0x1F43_B675;
const CHAPTERS: u64 = 0x1043_A770;
const EDITION: u64 = 0x45B9;
const CHAPTER: u64 = 0xB6;
const CHAPTER_HIDDEN: u64 = 0x98;
const CHAPTER_START: u64 = 0x91;
const CHAPTER_SHOWN: u64 = 0x80;
const CHAPTER_NAME: u64 = 0x85;
const NANOSECONDS: u64 = 1_000_000;
const MOST_TOP: usize = 1_000;

#[derive(Debug, Clone, Copy)]
struct Part {
    id: u64,
    from: u64,
    to: u64,
}

fn wide(first: u8) -> Option<usize> {
    let zeros = usize::try_from(first.leading_zeros()).ok()?;
    (zeros < 8).then_some(zeros + 1)
}

fn next(source: &mut Source, from: u64, end: u64) -> Option<Part> {
    let head = source.up_to(from, 12)?;
    let id_wide = wide(*head.first()?).filter(|wide| *wide <= 4)?;
    let id = number(head.get(..id_wide)?)?;
    let size = head.get(id_wide..)?;
    let size_wide = wide(*size.first()?)?;
    let marker = 1_u64.checked_shl(u32::try_from(7 * size_wide).ok()?)?;
    let size = number(size.get(..size_wide)?)? & (marker - 1);
    let from = from.checked_add(u64::try_from(id_wide + size_wide).ok()?)?;
    let to = if size == marker - 1 {
        end
    } else {
        from.checked_add(size)?
    };
    (to <= end).then_some(Part { id, from, to })
}

fn parts(source: &mut Source, of: Part) -> Vec<Part> {
    let mut found = Vec::new();
    let mut from = of.from;
    while from < of.to && found.len() < MOST_TOP {
        let Some(part) = next(source, from, of.to) else {
            break;
        };
        from = part.to;
        found.push(part);
        if part.id == CLUSTER {
            break;
        }
    }
    found
}

fn first(source: &mut Source, of: Part, id: u64) -> Option<Part> {
    parts(source, of).into_iter().find(|part| part.id == id)
}

fn bytes(source: &mut Source, part: Part) -> Option<Vec<u8>> {
    source.at(part.from, part.to.checked_sub(part.from)?)
}

fn whole(source: &mut Source, of: Part, id: u64) -> Option<u64> {
    let part = first(source, of, id)?;
    number(&bytes(source, part)?)
}

fn text(source: &mut Source, of: Part, id: u64) -> Option<String> {
    let part = first(source, of, id)?;
    let bytes = bytes(source, part)?;
    Some(String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_owned())
}

fn length(source: &mut Source, info: Part) -> Option<u64> {
    let unit = whole(source, info, TIME_UNIT).unwrap_or(NANOSECONDS);
    let part = first(source, info, LENGTH)?;
    let bytes = bytes(source, part)?;
    let units = match bytes.as_slice() {
        [a, b, c, d] => f64::from(f32::from_be_bytes([*a, *b, *c, *d])),
        long => f64::from_be_bytes(long.try_into().ok()?),
    };
    let unit = f64::from(u32::try_from(unit).ok()?);
    let length = std::time::Duration::try_from_secs_f64(units * unit / 1e9).ok()?;
    u64::try_from(length.as_millis()).ok()
}

fn picture_name(codec: &str) -> String {
    let known = match codec {
        "V_MPEG4/ISO/AVC" => "h264",
        "V_MPEGH/ISO/HEVC" => "hevc",
        "V_AV1" => "av1",
        "V_VP8" => "vp8",
        "V_VP9" => "vp9",
        "V_MPEG2" => "mpeg2",
        "V_MPEG1" => "mpeg1",
        "V_PRORES" => "prores",
        "V_MS/VFW/FOURCC" => "vfw",
        other if other.starts_with("V_MPEG4/") => "mpeg4",
        other => return other.trim_start_matches("V_").to_lowercase(),
    };
    known.to_owned()
}

fn sound_name(codec: &str) -> String {
    let known = match codec {
        "A_MPEG/L3" => "mp3",
        other if other.starts_with("A_AAC") => "aac",
        other if other.starts_with("A_DTS") => "dts",
        other if other.starts_with("A_PCM") => "pcm",
        other => return other.trim_start_matches("A_").to_lowercase(),
    };
    known.to_owned()
}

fn describe(source: &mut Source, track: Part, film: &mut Film) {
    let kind = whole(source, track, TRACK_KIND);
    let codec = text(source, track, CODEC).unwrap_or_default();
    match kind {
        Some(1) if film.picture.is_none() => {
            film.picture = Some(picture_name(&codec));
            if let Some(picture) = first(source, track, PICTURE) {
                let mut side = |id| whole(source, picture, id).and_then(|side| u32::try_from(side).ok());
                film.width = side(WIDTH).unwrap_or(0);
                film.height = side(HEIGHT).unwrap_or(0);
            }
        }
        Some(2) => film.sounds.push(sound_name(&codec)),
        _ => {}
    }
}

fn chapter(source: &mut Source, part: Part) -> Option<Mark> {
    if whole(source, part, CHAPTER_HIDDEN) == Some(1) {
        return None;
    }
    let start = whole(source, part, CHAPTER_START)?;
    let shown = first(source, part, CHAPTER_SHOWN);
    let name = shown.and_then(|shown| text(source, shown, CHAPTER_NAME));
    Some(mark(start / NANOSECONDS, &name.unwrap_or_default()))
}

fn chapters(source: &mut Source, part: Part) -> Vec<Mark> {
    let Some(edition) = first(source, part, EDITION) else {
        return Vec::new();
    };
    let all = parts(source, edition).into_iter().filter(|part| part.id == CHAPTER);
    let all: Vec<Part> = all.take(MOST_MARKS).collect();
    all.into_iter().filter_map(|part| chapter(source, part)).collect()
}

fn far(source: &mut Source, segment: Part, places: Part) -> Option<Part> {
    for seek in parts(source, places).into_iter().filter(|part| part.id == SEEK) {
        if whole(source, seek, SEEK_ID) == Some(CHAPTERS) {
            let from = segment.from.checked_add(whole(source, seek, SEEK_PLACE)?)?;
            return next(source, from, segment.to).filter(|part| part.id == CHAPTERS);
        }
    }
    None
}

pub(super) fn read(source: &mut Source) -> Option<Film> {
    let end = source.size();
    let head = next(source, 0, end)?;
    let segment = next(source, head.to, end).filter(|part| part.id == SEGMENT)?;
    let top = parts(source, segment);
    let one = |id| top.iter().find(|part| part.id == id).copied();
    let mut film = Film {
        duration_ms: one(INFO).and_then(|info| length(source, info)),
        ..Film::default()
    };
    for track in parts(source, one(TRACKS)?) {
        if track.id == TRACK {
            describe(source, track, &mut film);
        }
    }
    let list = one(CHAPTERS).or_else(|| far(source, segment, one(SEEK_HEAD)?));
    film.marks = list.map_or_default(|list| chapters(source, list));
    film.picture.is_some().then_some(film)
}
