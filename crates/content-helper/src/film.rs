mod beside;
mod bytes;
mod letters;
mod matroska;
mod mp4;

use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use wordperch_content::film::{Film, LONGEST_LINE, LONGEST_MARK, MOST_FILMS, MOST_MARKS, Mark, Subtitles, Words};
use wordperch_content::helper::{JobResult, Reply};

use bytes::Source;

const LONGEST_MS: u64 = 48 * 3_600 * 1_000;
const LARGEST_SIDE: u32 = 16_384;
const MOST_SOUNDS: usize = 32;
const LONGEST_CODEC: usize = 40;
const MOST_WORDS: usize = 6 << 20;

fn title(text: &str) -> Option<String> {
    let clean = text
        .chars()
        .map(|letter| if letter.is_control() { ' ' } else { letter });
    let clean: String = clean.take(LONGEST_MARK).collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

fn spoken(text: &str) -> Option<String> {
    let clean = text.chars().take(LONGEST_LINE).map(|letter| match letter {
        '\n' => '\n',
        letter if letter.is_control() => ' ',
        letter => letter,
    });
    let clean: String = clean.collect();
    let rows: Vec<&str> = clean.lines().map(str::trim).filter(|row| !row.is_empty()).collect();
    (!rows.is_empty()).then(|| rows.join("\n"))
}

fn codec(name: String) -> Option<String> {
    let usable = !name.is_empty() && name.len() <= LONGEST_CODEC && name.bytes().all(|byte| byte.is_ascii_graphic());
    usable.then_some(name)
}

fn tidied(mut film: Film) -> Film {
    film.duration_ms = film.duration_ms.filter(|length| (1..=LONGEST_MS).contains(length));
    film.picture = film.picture.and_then(codec);
    if film.width > LARGEST_SIDE || film.height > LARGEST_SIDE {
        (film.width, film.height) = (0, 0);
    }
    film.sounds = film.sounds.into_iter().filter_map(codec).take(MOST_SOUNDS).collect();
    film.sounds.dedup();
    let end = film.duration_ms.unwrap_or(LONGEST_MS);
    film.marks.retain(|mark| mark.start_ms < end);
    film.marks.sort_by_key(|mark| mark.start_ms);
    film.marks.dedup_by_key(|mark| mark.start_ms);
    film.marks.truncate(MOST_MARKS);
    film
}

fn mark(start_ms: u64, name: &str) -> Mark {
    Mark {
        start_ms,
        title: title(name),
    }
}

fn film(path: &Path) -> Option<Film> {
    let mut source = Source::open(path)?;
    let head = source.at(0, 12)?;
    let found = if head.starts_with(&matroska::START) {
        matroska::read(&mut source)
    } else {
        mp4::read(&mut source)
    };
    found.map(tidied)
}

pub(crate) fn read(files: &[PathBuf]) -> Reply {
    if files.len() > MOST_FILMS {
        return Reply::Failed {
            code: "too_many_films".to_owned(),
        };
    }
    let one = |path: &PathBuf| std::panic::catch_unwind(AssertUnwindSafe(|| film(path))).unwrap_or(None);
    Reply::Done {
        result: JobResult::Films {
            films: files.iter().map(one).collect(),
        },
    }
}

fn written(path: &Path) -> Option<Vec<Subtitles>> {
    let mut source = Source::open(path)?;
    let head = source.at(0, 12)?;
    if head.starts_with(&matroska::START) {
        return Some(Vec::new());
    }
    mp4::subtitles(&mut source)
}

pub(crate) fn subtitles(path: &Path) -> Reply {
    let found = std::panic::catch_unwind(AssertUnwindSafe(|| written(path))).unwrap_or(None);
    Reply::Done {
        result: JobResult::FilmSubtitles {
            tracks: found.unwrap_or_default(),
        },
    }
}

pub(crate) fn words(files: &[Words]) -> Reply {
    let one = |words: &Words| {
        let read = || beside::lines(&mut Source::open(&words.file)?, words.language.as_deref());
        std::panic::catch_unwind(AssertUnwindSafe(read))
            .unwrap_or(None)
            .unwrap_or_default()
    };
    let mut room = MOST_WORDS;
    let mut fitting = |words: &Words| {
        let lines = one(words);
        let size: usize = lines.iter().map(|line| line.text.len()).sum();
        let left = room.checked_sub(size);
        room = left.unwrap_or(room);
        left.map_or_else(Vec::new, |_| lines)
    };
    Reply::Done {
        result: JobResult::FilmWords {
            files: files.iter().map(&mut fitting).collect(),
        },
    }
}
