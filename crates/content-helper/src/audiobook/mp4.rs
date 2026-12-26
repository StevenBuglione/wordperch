use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use wordperch_content::audiobook::{MOST_MARKS, Mark};

use super::{LONGEST_MS, four};
use crate::audio;

const LARGEST_INDEX: u64 = 64 << 20;
const MOST_BOXES: usize = 4096;
const LONGEST_SAMPLE: u64 = 4096;
const PROTECTED: [&[u8; 4]; 3] = [b"enca", b"drms", b"aavd"];

#[derive(Debug, Default)]
pub(super) struct Known {
    pub(super) locked: bool,
    pub(super) marks: Vec<Mark>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }
    fn small(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }
    fn number(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_be_bytes)
    }
    fn long(&mut self) -> Option<u64> {
        self.take(8)?.try_into().ok().map(u64::from_be_bytes)
    }
}

fn boxes(mut inside: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut found = Vec::new();
    while found.len() < MOST_BOXES {
        let mut head = Reader(inside);
        let (Some(size), Some(name)) = (head.number(), head.take(4)) else {
            break;
        };
        let (Ok(name), Ok(size)) = (<[u8; 4]>::try_from(name), usize::try_from(size)) else {
            break;
        };
        let size = if size == 0 { inside.len() } else { size };
        let Some((whole, rest)) = inside.split_at_checked(size) else {
            break;
        };
        let Some(body) = whole.get(8..) else {
            break;
        };
        found.push((name, body));
        inside = rest;
    }
    found
}

fn within<'a>(inside: &'a [u8], names: &[&[u8; 4]]) -> Option<&'a [u8]> {
    names.iter().try_fold(inside, |inside, name| {
        let found = boxes(inside).into_iter().find(|(found, _)| found == *name);
        found.map(|(_, body)| body)
    })
}

fn index(file: &mut File) -> Option<Vec<u8>> {
    let mut at = 0u64;
    for _ in 0..MOST_BOXES {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut size = u64::from(u32::from_be_bytes(four(file)?));
        let name = four(file)?;
        let mut head = 8;
        if size == 1 {
            let mut long = [0; 8];
            file.read_exact(&mut long).ok()?;
            size = u64::from_be_bytes(long);
            head = 16;
        }
        let body = size.checked_sub(head);
        if &name == b"moov" {
            let mut index = Vec::new();
            let most = body.filter(|_| size > 0).unwrap_or(LARGEST_INDEX);
            if most > LARGEST_INDEX {
                return None;
            }
            file.take(most).read_to_end(&mut index).ok()?;
            return Some(index);
        }
        body?;
        at = at.checked_add(size)?;
    }
    None
}

fn is_sound(track: &[u8]) -> bool {
    within(track, &[b"mdia", b"hdlr"])
        .and_then(|handler| handler.get(8..12))
        .is_some_and(|kind| kind == b"soun")
}

fn is_protected(track: &[u8]) -> bool {
    within(track, &[b"mdia", b"minf", b"stbl", b"stsd"])
        .and_then(|entries| entries.get(12..16))
        .is_some_and(|name| PROTECTED.iter().any(|locked| name == *locked))
}

fn track_id(track: &[u8]) -> Option<u32> {
    let mut head = Reader(within(track, &[b"tkhd"])?);
    let long = head.number()? >> 24 == 1;
    head.take(if long { 16 } else { 8 })?;
    head.number()
}

fn scale(track: &[u8]) -> Option<u64> {
    let mut head = Reader(within(track, &[b"mdia", b"mdhd"])?);
    let long = head.number()? >> 24 == 1;
    head.take(if long { 16 } else { 8 })?;
    head.number().map(u64::from).filter(|scale| *scale > 0)
}

fn table(samples: &[u8], name: [u8; 4]) -> Option<(usize, Reader<'_>)> {
    let mut table = Reader(within(samples, &[&name])?);
    table.number()?;
    let count = usize::try_from(table.number()?).ok()?;
    Some((count, table))
}

fn starts(samples: &[u8], scale: u64) -> Option<Vec<(u64, u64)>> {
    let (runs, mut table) = table(samples, *b"stts")?;
    let mut at = 0u64;
    let mut starts = Vec::new();
    for _ in 0..runs {
        let (count, step) = (table.number()?, u64::from(table.number()?));
        for _ in 0..count {
            if starts.len() == MOST_MARKS {
                return Some(starts);
            }
            let next = at.checked_add(step)?;
            let shown = |at: u64| at.checked_mul(1000).map(|at| at / scale);
            starts.push((shown(at)?, shown(next)?));
            at = next;
        }
    }
    Some(starts)
}

fn sizes(samples: &[u8]) -> Option<Vec<u64>> {
    let mut table = Reader(within(samples, &[b"stsz"])?);
    table.number()?;
    let (same, count) = (u64::from(table.number()?), usize::try_from(table.number()?).ok()?);
    let count = count.min(MOST_MARKS);
    if same > 0 {
        return Some(vec![same; count]);
    }
    (0..count).map(|_| table.number().map(u64::from)).collect()
}

fn chunks(samples: &[u8]) -> Option<Vec<u64>> {
    if let Some((count, mut table)) = table(samples, *b"stco") {
        return (0..count.min(MOST_MARKS))
            .map(|_| table.number().map(u64::from))
            .collect();
    }
    let (count, mut table) = table(samples, *b"co64")?;
    (0..count.min(MOST_MARKS)).map(|_| table.long()).collect()
}

fn places(samples: &[u8]) -> Option<Vec<(u64, u64)>> {
    let mut sizes = sizes(samples)?.into_iter();
    let (runs, mut table) = table(samples, *b"stsc")?;
    let mut runs = (0..runs.min(MOST_MARKS))
        .map_while(|_| {
            let run = (table.number()?, table.number()?);
            table.number()?;
            Some(run)
        })
        .peekable();
    let mut each = 0;
    let mut places = Vec::new();
    for (chunk, mut at) in (1u32..).zip(chunks(samples)?) {
        while let Some((_, count)) = runs.next_if(|(first, _)| *first <= chunk) {
            each = count;
        }
        for _ in 0..each {
            let Some(size) = sizes.next() else {
                return Some(places);
            };
            places.push((at, size));
            at = at.checked_add(size)?;
        }
    }
    Some(places)
}

fn written(bytes: &[u8]) -> Option<String> {
    let wide = |from: fn([u8; 2]) -> u16, bytes: &[u8]| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().map(|pair| from(*pair)).collect();
        String::from_utf16_lossy(&units)
    };
    let text = match bytes {
        [0xfe, 0xff, rest @ ..] => wide(u16::from_be_bytes, rest),
        [0xff, 0xfe, rest @ ..] => wide(u16::from_le_bytes, rest),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        plain => String::from_utf8_lossy(plain).into_owned(),
    };
    audio::text(&text)
}

fn sample(file: &mut File, at: u64, size: u64) -> Option<String> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(at)).ok()?;
    file.take(size.min(LONGEST_SAMPLE)).read_to_end(&mut bytes).ok()?;
    let (length, text) = bytes.split_first_chunk()?;
    let length = usize::from(u16::from_be_bytes(*length));
    written(text.get(..length).unwrap_or(text))
}

fn told_by_a_track(file: &mut File, index: &[u8], tracks: &[&[u8]]) -> Option<Vec<Mark>> {
    let sound = tracks.iter().find(|track| is_sound(track))?;
    let ids = within(sound, &[b"tref", b"chap"])?;
    let wanted: Vec<u32> = ids.as_chunks().0.iter().map(|id| u32::from_be_bytes(*id)).collect();
    boxes(index)
        .into_iter()
        .filter(|(name, _)| name == b"trak")
        .filter(|(_, track)| track_id(track).is_some_and(|id| wanted.contains(&id)))
        .find_map(|(_, track)| {
            let kind = within(track, &[b"mdia", b"hdlr"])?.get(8..12)?;
            if kind != b"text" && kind != b"sbtl" {
                return None;
            }
            let samples = within(track, &[b"mdia", b"minf", b"stbl"])?;
            let times = starts(samples, scale(track)?)?;
            let places = places(samples)?;
            let marks = times.into_iter().zip(places).map(|((start, end), (at, size))| Mark {
                title: sample(file, at, size),
                start_ms: start,
                end_ms: Some(end),
            });
            let marks: Vec<Mark> = marks.filter(|mark| mark.start_ms <= LONGEST_MS).collect();
            (!marks.is_empty()).then_some(marks)
        })
}

fn told_by_a_list(index: &[u8]) -> Option<Vec<Mark>> {
    let mut list = Reader(within(index, &[b"udta", b"chpl"])?);
    let version = list.number()? >> 24;
    if version > 0 {
        list.number()?;
    }
    let count = list.small()?;
    let mut marks = Vec::new();
    for _ in 0..count {
        let (Some(start), Some(length)) = (list.long(), list.small()) else {
            break;
        };
        let Some(title) = list.take(usize::from(length)) else {
            break;
        };
        marks.push(Mark {
            title: written(title),
            start_ms: start / 10_000,
            end_ms: None,
        });
    }
    Some(marks)
}

pub(super) fn read(path: &Path) -> Option<Known> {
    let mut file = File::open(path).ok()?;
    let mut head = [0; 8];
    file.read_exact(&mut head).ok()?;
    if !head.ends_with(b"ftyp") {
        return None;
    }
    let index = index(&mut file)?;
    let found = boxes(&index);
    let tracks: Vec<&[u8]> = found
        .iter()
        .filter(|(name, _)| name == b"trak")
        .map(|(_, track)| *track)
        .collect();
    let locked = tracks.iter().any(|track| is_sound(track) && is_protected(track));
    let marks = told_by_a_track(&mut file, &index, &tracks)
        .or_else(|| told_by_a_list(&index))
        .unwrap_or_default();
    Some(Known { locked, marks })
}
