use wordperch_content::film::{Film, MOST_MARKS, Mark};

use super::bytes::{Source, part};
use super::mark;

const MOST_TRACKS: usize = 100;
const LONGEST_NAME: u64 = 1_024;
const NERO_UNIT: u64 = 10_000;

#[derive(Debug, Clone, Copy)]
struct Space {
    from: u64,
    to: u64,
}

#[derive(Debug, Clone, Copy)]
struct Part {
    kind: [u8; 4],
    inside: Space,
}

fn next(source: &mut Source, space: Space) -> Option<Part> {
    let head = source.at(space.from, 8)?;
    let kind = head.get(4..8)?.try_into().ok()?;
    let (start, length) = match part(&head, 0, 4)? {
        0 => (8, space.to.checked_sub(space.from)?),
        1 => (16, part(&source.at(space.from + 8, 8)?, 0, 8)?),
        length => (8, length),
    };
    let to = space.from.checked_add(length)?;
    (length >= start && to <= space.to).then_some(Part {
        kind,
        inside: Space {
            from: space.from + start,
            to,
        },
    })
}

fn parts(source: &mut Source, mut space: Space) -> Vec<Part> {
    let mut found = Vec::new();
    while space.to.saturating_sub(space.from) >= 8 {
        let Some(part) = next(source, space) else {
            break;
        };
        space.from = part.inside.to;
        found.push(part);
    }
    found
}

fn first(source: &mut Source, space: Space, kind: [u8; 4]) -> Option<Space> {
    let mut found = parts(source, space).into_iter();
    found.find(|part| part.kind == kind).map(|part| part.inside)
}

fn deep(source: &mut Source, space: Space, path: &[[u8; 4]]) -> Option<Space> {
    path.iter().try_fold(space, |space, kind| first(source, space, *kind))
}

fn whole(source: &mut Source, space: Space) -> Option<Vec<u8>> {
    source.at(space.from, space.to.checked_sub(space.from)?)
}

struct Clock {
    unit: u64,
    length: u64,
}

impl Clock {
    fn read(source: &mut Source, space: Space) -> Option<Self> {
        let bytes = whole(source, space)?;
        let long = bytes.first() == Some(&1);
        let (unit, length) = if long {
            (part(&bytes, 20, 4)?, part(&bytes, 24, 8)?)
        } else {
            (part(&bytes, 12, 4)?, part(&bytes, 16, 4)?)
        };
        (unit > 0).then_some(Self { unit, length })
    }

    fn ms(&self, at: u64) -> Option<u64> {
        let ms = u128::from(at) * 1_000 / u128::from(self.unit);
        u64::try_from(ms).ok()
    }
}

struct Track {
    id: u64,
    handler: [u8; 4],
    space: Space,
    marks: Option<u64>,
}

fn track(source: &mut Source, space: Space) -> Option<Track> {
    let head = first(source, space, *b"tkhd")?;
    let head = source.up_to(head.from, 24)?;
    let id = if head.first() == Some(&1) {
        part(&head, 20, 4)?
    } else {
        part(&head, 12, 4)?
    };
    let handler = deep(source, space, &[*b"mdia", *b"hdlr"])?;
    let handler = source.at(handler.from + 8, 4)?.try_into().ok()?;
    let chapters = deep(source, space, &[*b"tref", *b"chap"]);
    let marks = chapters.and_then(|space| part(&source.at(space.from, 4)?, 0, 4));
    Some(Track {
        id,
        handler,
        space,
        marks,
    })
}

fn picture_name(kind: &str) -> &str {
    match kind {
        "avc1" | "avc3" => "h264",
        "hvc1" | "hev1" | "dvh1" | "dvhe" => "hevc",
        "av01" => "av1",
        "vp08" => "vp8",
        "vp09" => "vp9",
        "mp4v" => "mpeg4",
        "vc-1" => "vc1",
        "apch" | "apcn" | "apcs" | "apco" | "ap4h" | "ap4x" => "prores",
        other => other,
    }
}

fn sound_name(kind: &str) -> &str {
    match kind {
        "mp4a" => "aac",
        "ac-3" => "ac3",
        "ec-3" => "eac3",
        "ac-4" => "ac4",
        "dtsc" | "dtsh" | "dtsl" | "dtse" | "dtsx" => "dts",
        "mlpa" => "truehd",
        "Opus" => "opus",
        "fLaC" => "flac",
        ".mp3" => "mp3",
        "sowt" | "twos" | "lpcm" | "ipcm" | "fpcm" => "pcm",
        other => other,
    }
}

const TABLE: [[u8; 4]; 3] = [*b"mdia", *b"minf", *b"stbl"];

fn entry(source: &mut Source, track: &Track) -> Option<(String, Vec<u8>)> {
    let table = deep(source, track.space, &TABLE)?;
    let kinds = first(source, table, *b"stsd")?;
    let head = source.up_to(kinds.from + 8, 40)?;
    let kind = head.get(4..8).filter(|kind| kind.is_ascii())?;
    let kind = String::from_utf8_lossy(kind).trim().to_owned();
    Some((kind, head))
}

fn describe(source: &mut Source, track: &Track, film: &mut Film) {
    let Some((kind, head)) = entry(source, track) else {
        return;
    };
    match &track.handler {
        b"vide" if film.picture.is_none() => {
            film.picture = Some(picture_name(&kind).to_owned());
            let side = |from| part(&head, from, 2).and_then(|side| u32::try_from(side).ok());
            film.width = side(32).unwrap_or(0);
            film.height = side(34).unwrap_or(0);
        }
        b"soun" => film.sounds.push(sound_name(&kind).to_owned()),
        _ => {}
    }
}

fn nero(source: &mut Source, movie: Space) -> Option<Vec<Mark>> {
    let list = deep(source, movie, &[*b"udta", *b"chpl"])?;
    let bytes = whole(source, list)?;
    let mut place = if bytes.first() == Some(&0) { 5 } else { 9 };
    let count = part(&bytes, place - 1, 1)?;
    let mut marks = Vec::new();
    for _ in 0..count {
        let start = part(&bytes, place, 8)?;
        let length = usize::try_from(part(&bytes, place + 8, 1)?).ok()?;
        let name = bytes.get(place + 9..place + 9 + length)?;
        marks.push(mark(start / NERO_UNIT, &String::from_utf8_lossy(name)));
        place += 9 + length;
    }
    Some(marks)
}

fn row(bytes: &[u8], head: usize, wide: usize, index: usize) -> Option<u64> {
    part(bytes, index.checked_mul(wide)?.checked_add(head)?, wide.min(8))
}

fn starts(times: &[u8]) -> Option<Vec<u64>> {
    let (mut starts, mut now) = (Vec::new(), 0_u64);
    for index in 0..usize::try_from(part(times, 4, 4)?).ok()? {
        let pair = row(times, 8, 8, index)?;
        for _ in 0..pair >> 32 {
            if starts.len() >= MOST_MARKS {
                return Some(starts);
            }
            starts.push(now);
            now = now.checked_add(pair & 0xFFFF_FFFF)?;
        }
    }
    Some(starts)
}

fn sizes(bytes: &[u8], count: usize) -> Option<Vec<u64>> {
    let same = part(bytes, 4, 4)?;
    if same > 0 {
        return Some(vec![same; count]);
    }
    (0..count).map(|index| row(bytes, 12, 4, index)).collect()
}

fn places(pieces: &[u8], runs: &[u8], wide: usize, sizes: &[u64]) -> Option<Vec<u64>> {
    let mut places = Vec::new();
    let runs_there = usize::try_from(part(runs, 4, 4)?).ok()?;
    let mut run = 0;
    for piece in 0..usize::try_from(part(pieces, 4, 4)?).ok()? {
        let number = u64::try_from(piece).ok()? + 1;
        while run + 1 < runs_there && part(runs, 8 + (run + 1) * 12, 4)? <= number {
            run += 1;
        }
        let mut place = row(pieces, 8, wide, piece)?;
        for _ in 0..part(runs, 12 + run * 12, 4)? {
            let Some(size) = sizes.get(places.len()) else {
                return Some(places);
            };
            places.push(place);
            place = place.checked_add(*size)?;
        }
    }
    Some(places)
}

fn words(sample: &[u8]) -> Option<String> {
    let length = usize::try_from(part(sample, 0, 2)?).ok()?;
    let text = sample.get(2..2 + length)?;
    let wide = |of: fn([u8; 2]) -> u16| {
        let (pairs, _) = text.get(2..)?.as_chunks::<2>();
        let letters: Vec<u16> = pairs.iter().map(|pair| of(*pair)).collect();
        Some(String::from_utf16_lossy(&letters))
    };
    match text {
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        _ => Some(String::from_utf8_lossy(text).into_owned()),
    }
}

fn told(source: &mut Source, track: &Track) -> Option<Vec<Mark>> {
    let clock = deep(source, track.space, &[*b"mdia", *b"mdhd"])?;
    let clock = Clock::read(source, clock)?;
    let table = deep(source, track.space, &TABLE)?;
    let mut part_of = |kind| {
        let space = first(source, table, kind)?;
        whole(source, space)
    };
    let starts = starts(&part_of(*b"stts")?)?;
    let sizes = sizes(&part_of(*b"stsz")?, starts.len())?;
    let runs = part_of(*b"stsc")?;
    let (pieces, wide) = match part_of(*b"stco") {
        Some(pieces) => (pieces, 4),
        None => (part_of(*b"co64")?, 8),
    };
    let places = places(&pieces, &runs, wide, &sizes)?;
    let mut marks = Vec::new();
    for ((start, size), place) in starts.into_iter().zip(sizes).zip(places) {
        let sample = source.at(place, size.min(LONGEST_NAME))?;
        marks.push(mark(clock.ms(start)?, &words(&sample).unwrap_or_default()));
    }
    Some(marks)
}

pub(super) fn read(source: &mut Source) -> Option<Film> {
    let all = Space {
        from: 0,
        to: source.size(),
    };
    let movie = first(source, all, *b"moov")?;
    let mut film = Film::default();
    if let Some(clock) = first(source, movie, *b"mvhd").and_then(|space| Clock::read(source, space)) {
        film.duration_ms = clock.ms(clock.length);
    }
    let spaces = parts(source, movie).into_iter().filter(|part| part.kind == *b"trak");
    let spaces: Vec<Space> = spaces.take(MOST_TRACKS).map(|part| part.inside).collect();
    let tracks: Vec<Track> = spaces.into_iter().filter_map(|space| track(source, space)).collect();
    for track in &tracks {
        describe(source, track, &mut film);
    }
    let named = tracks.iter().find_map(|track| track.marks);
    let named = tracks.iter().find(|track| Some(track.id) == named);
    let named = named.and_then(|track| told(source, track)).unwrap_or_default();
    let listed = nero(source, movie).unwrap_or_default();
    film.marks = if listed.len() > named.len() { listed } else { named };
    film.picture.is_some().then_some(film)
}
