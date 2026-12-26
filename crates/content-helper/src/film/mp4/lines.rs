use wordperch_content::film::{LONGEST_LINE, Line, MOST_LINES, MOST_SUBTITLES, Subtitles};

use super::super::bytes::{Source, part};
use super::super::{spoken, title};
use super::{Clock, Space, Track, deep, entry, first, movie, samples, tracks, whole, words};

const LARGEST_SAMPLE: u64 = 4_000;
const _: () = assert!(
    LONGEST_LINE == 1_000,
    "a sample holds a line in UTF-8, four bytes a letter"
);

fn language(source: &mut Source, track: &Track) -> Option<String> {
    let head = deep(source, track.space, &[*b"mdia", *b"mdhd"])?;
    let head = whole(source, head)?;
    let packed = part(&head, if head.first() == Some(&1) { 32 } else { 20 }, 2)?;
    let letter = |shift: u32| u8::try_from((packed >> shift) & 0x1F).ok().map(|five| five + 0x60);
    let letters = [letter(10)?, letter(5)?, letter(0)?];
    let code = String::from_utf8(letters.to_vec()).ok()?;
    (code.bytes().all(|byte| byte.is_ascii_lowercase()) && code != "und").then_some(code)
}

fn name(source: &mut Source, track: &Track) -> Option<String> {
    let space = deep(source, track.space, &[*b"udta", *b"name"])?;
    title(&String::from_utf8_lossy(&whole(source, space)?))
}

fn delay(source: &mut Source, movie: Space, track: &Track) -> Option<u64> {
    let list = deep(source, track.space, &[*b"edts", *b"elst"])?;
    let list = whole(source, list)?;
    let clock = first(source, movie, *b"mvhd")?;
    let clock = Clock::read(source, clock)?;
    let (length, nothing) = if list.first() == Some(&1) {
        (8, u64::MAX)
    } else {
        (4, u64::from(u32::MAX))
    };
    let begins = part(&list, 8 + length, length)?;
    (begins == nothing).then(|| clock.ms(part(&list, 8, length)?)).flatten()
}

fn lines(source: &mut Source, movie: Space, track: &Track) -> Option<Vec<Line>> {
    let delay = delay(source, movie, track).unwrap_or(0);
    let mut lines = Vec::new();
    for one in samples(source, track, MOST_LINES)? {
        let sample = source.at(one.place, one.size.min(LARGEST_SAMPLE))?;
        if let Some(text) = words(&sample).as_deref().and_then(spoken) {
            lines.push(Line {
                start_ms: one.start_ms.checked_add(delay)?,
                end_ms: one.end_ms.checked_add(delay)?,
                text,
            });
        }
    }
    Some(lines)
}

pub(in super::super) fn subtitles(source: &mut Source) -> Option<Vec<Subtitles>> {
    let movie = movie(source)?;
    let tracks = tracks(source, movie);
    let marks: Vec<u64> = tracks.iter().filter_map(|track| track.marks).collect();
    let mut found = Vec::new();
    for track in tracks.iter().filter(|track| !marks.contains(&track.id)) {
        let kind = entry(source, track).map(|(kind, _)| kind);
        if found.len() == MOST_SUBTITLES || !matches!(kind.as_deref(), Some("tx3g" | "text")) {
            continue;
        }
        let lines = lines(source, movie, track).unwrap_or_default();
        if !lines.is_empty() {
            found.push(Subtitles {
                track: track.id,
                language: language(source, track),
                name: name(source, track),
                lines,
            });
        }
    }
    Some(found)
}
