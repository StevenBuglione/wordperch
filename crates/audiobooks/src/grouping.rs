mod names;

use std::collections::{BTreeMap, BTreeSet};

use wordperch_audiobooks_api::{Chapter, State};
use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::Recording;
use wordperch_content::order::natural_order;
use wordperch_folders_api::audio::is_protected;

const LONGEST_SILENT_START: u64 = 1000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Heard {
    pub(crate) path: String,
    pub(crate) stamp: String,
    pub(crate) bytes: i64,
    pub(crate) mark: String,
    pub(crate) told: Option<Recording>,
}

impl Heard {
    fn locked(&self) -> bool {
        is_protected(&self.path) || self.told.as_ref().is_some_and(|told| told.locked)
    }

    fn plays(&self) -> bool {
        !self.locked() && self.told.as_ref().is_some_and(Recording::plays)
    }

    fn text(&self, of: fn(&Recording) -> &Option<String>) -> Option<&str> {
        self.told.as_ref().and_then(|told| of(told).as_deref())
    }

    fn whole(&self) -> bool {
        is_protected(&self.path) || names::suffix(&self.path).eq_ignore_ascii_case("m4b")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part {
    pub(crate) file: Heard,
    pub(crate) format: &'static str,
    pub(crate) length_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Book {
    pub(crate) title: String,
    pub(crate) authors: Vec<String>,
    pub(crate) narrator: Option<String>,
    pub(crate) series: Option<String>,
    pub(crate) series_number: Option<f64>,
    pub(crate) language: Option<String>,
    pub(crate) about: Option<String>,
    pub(crate) year: Option<u32>,
    pub(crate) isbn: Option<String>,
    pub(crate) cover: Option<String>,
    pub(crate) state: State,
    pub(crate) left_out: u32,
    pub(crate) files: Vec<String>,
    pub(crate) parts: Vec<Part>,
    pub(crate) chapters: Vec<Chapter>,
}

impl Book {
    pub(crate) fn length_ms(&self) -> Option<i64> {
        (!self.parts.is_empty())
            .then(|| self.parts.iter().map(|part| part.length_ms).sum())
            .flatten()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Album(String, String),
    Untitled(String),
    Pieces(String, String, String),
    Alone(String),
}

fn album(file: &Heard) -> String {
    file.text(|told| &told.album)
        .map_or_else(String::new, names::without_disc)
}

fn key(file: &Heard) -> Key {
    let (folder, _) = names::shelf(&file.path);
    let album = album(file);
    if file.whole() {
        return match names::piece(names::stem(&file.path)) {
            Some((name, _)) => Key::Pieces(folder.to_owned(), name, album),
            None => Key::Alone(file.path.clone()),
        };
    }
    match (folder.is_empty(), album.is_empty()) {
        (_, false) => Key::Album(folder.to_owned(), album),
        (false, true) => Key::Untitled(folder.to_owned()),
        (true, true) => Key::Alone(file.path.clone()),
    }
}

fn grouped(files: Vec<Heard>) -> BTreeMap<Key, Vec<Heard>> {
    let mut groups: BTreeMap<Key, Vec<Heard>> = BTreeMap::new();
    for file in files {
        groups.entry(key(&file)).or_default().push(file);
    }
    let untitled: Vec<String> = groups
        .keys()
        .filter_map(|key| match key {
            Key::Untitled(folder) => Some(folder.clone()),
            Key::Album(..) | Key::Pieces(..) | Key::Alone(_) => None,
        })
        .collect();
    for folder in untitled {
        let mut albums = groups
            .keys()
            .filter(|key| matches!(key, Key::Album(of, _) if *of == folder));
        let only = albums.next().cloned().filter(|_| albums.next().is_none());
        if let Some(only) = only
            && let Some(files) = groups.remove(&Key::Untitled(folder))
        {
            groups.entry(only).or_default().extend(files);
        }
    }
    groups
}

fn order(files: &mut [Heard]) {
    let number = |file: &Heard| -> Option<(u32, u32)> {
        let told = file.told.as_ref()?;
        let disc = names::shelf(&file.path).1.or(told.disc).unwrap_or(1);
        Some((disc, told.number?))
    };
    let told: Option<BTreeSet<_>> = files.iter().map(number).collect();
    files.sort_by(|a, b| natural_order(&a.path, &b.path));
    if told.is_some_and(|told| told.len() == files.len()) {
        files.sort_by_key(number);
    }
}

fn first(files: &[Heard], of: fn(&Recording) -> &Option<String>) -> Option<&str> {
    files.iter().find_map(|file| file.text(of))
}

fn title(files: &[Heard]) -> String {
    let title = first(files, |told| &told.title);
    let album = first(files, |told| &told.album);
    let named = match files {
        [only] if only.whole() => title.or(album),
        [_] => album.or(title),
        _ => album,
    };
    let path = files.first().map_or("", |file| file.path.as_str());
    let folder = names::shelf(path).0;
    let fallback = match files {
        [_] => names::stem(path),
        _ => folder
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or(names::stem(path)),
    };
    named.unwrap_or(fallback).to_owned()
}

fn authors(files: &[Heard]) -> Vec<String> {
    let named = first(files, |told| &told.author).unwrap_or_default();
    let mut authors: Vec<String> = Vec::new();
    for name in named.split(';').map(str::trim).filter(|name| !name.is_empty()) {
        if !authors.iter().any(|known| known == name) {
            authors.push(name.to_owned());
        }
    }
    authors
}

const fn format(format: AudioFormat) -> &'static str {
    match format {
        AudioFormat::Mp3 => "mp3",
        AudioFormat::M4a => "m4a",
        AudioFormat::Flac => "flac",
        AudioFormat::Wav => "wav",
        AudioFormat::Ogg => "ogg",
        AudioFormat::Opus => "opus",
    }
}

fn milliseconds(time: u64) -> i64 {
    i64::try_from(time).unwrap_or(i64::MAX)
}

fn chapters(parts: &[Part]) -> Vec<Chapter> {
    let titles: BTreeSet<&str> = parts
        .iter()
        .filter_map(|part| part.file.text(|told| &told.title))
        .collect();
    let telling = parts.len() > 1 && titles.len() == parts.len();
    let mut chapters = Vec::new();
    for (number, part) in (0u32..).zip(parts) {
        let marks = part.file.told.as_ref().map_or(&[][..], |told| &told.marks);
        let Some(opening) = marks.first() else {
            chapters.push(Chapter {
                title: part
                    .file
                    .text(|told| &told.title)
                    .filter(|_| telling)
                    .map(str::to_owned),
                part: number,
                start_ms: 0,
                end_ms: part.length_ms,
            });
            continue;
        };
        if opening.start_ms > LONGEST_SILENT_START {
            chapters.push(Chapter {
                title: None,
                part: number,
                start_ms: 0,
                end_ms: Some(milliseconds(opening.start_ms)),
            });
        }
        for (at, mark) in marks.iter().enumerate() {
            let next = marks.get(at + 1).map(|next| milliseconds(next.start_ms));
            let early = at == 0 && mark.start_ms <= LONGEST_SILENT_START;
            chapters.push(Chapter {
                title: mark.title.clone(),
                part: number,
                start_ms: if early { 0 } else { milliseconds(mark.start_ms) },
                end_ms: next.or(part.length_ms).or(mark.end_ms.map(milliseconds)),
            });
        }
    }
    chapters
}

fn cover(files: &[Heard], alone: bool, pictures: &[String]) -> Option<String> {
    let folder = names::shelf(&files.first()?.path).0;
    let beside = pictures
        .iter()
        .find(|picture| alone && !folder.is_empty() && names::shelf(picture).0 == folder);
    let inside = files
        .iter()
        .find(|file| file.told.as_ref().is_some_and(|told| told.cover));
    beside.cloned().or_else(|| inside.map(|file| file.path.clone()))
}

fn series_number(files: &[Heard]) -> Option<f64> {
    let mut told = files.iter().filter_map(|file| file.told.as_ref()?.series_number);
    let number = told.next()?;
    told.all(|other| other.total_cmp(&number).is_eq()).then_some(number)
}

fn book(mut files: Vec<Heard>, alone: bool, pictures: &[String]) -> Book {
    order(&mut files);
    let (title, authors) = (title(&files), authors(&files));
    let text = |of| first(&files, of).map(str::to_owned);
    let mut book = Book {
        title,
        authors,
        narrator: text(|told| &told.narrator),
        series: text(|told| &told.series),
        series_number: series_number(&files),
        language: text(|told| &told.language),
        about: text(|told| &told.about),
        year: files.iter().find_map(|file| file.told.as_ref()?.year),
        isbn: text(|told| &told.isbn),
        cover: cover(&files, alone, pictures),
        state: State::Ready,
        left_out: 0,
        files: files.iter().map(|file| file.path.clone()).collect(),
        parts: Vec::new(),
        chapters: Vec::new(),
    };
    if files.iter().any(Heard::locked) {
        book.state = State::Protected;
        return book;
    }
    let all = files.len();
    let parts = files.into_iter().filter(Heard::plays).filter_map(|file| {
        let told = file.told.as_ref()?;
        Some(Part {
            format: format(told.format?),
            length_ms: told.length_ms.map(milliseconds),
            file,
        })
    });
    book.parts = parts.collect();
    if book.parts.is_empty() {
        book.state = State::Unreadable;
        return book;
    }
    book.left_out = u32::try_from(all - book.parts.len()).unwrap_or(u32::MAX);
    book.chapters = chapters(&book.parts);
    book
}

pub(crate) fn books(files: Vec<Heard>, pictures: &[String]) -> Vec<Book> {
    let groups = grouped(files);
    let mut in_folder: BTreeMap<String, usize> = BTreeMap::new();
    for files in groups.values() {
        if let Some(file) = files.first() {
            *in_folder.entry(names::shelf(&file.path).0.to_owned()).or_default() += 1;
        }
    }
    groups
        .into_values()
        .map(|files| {
            let folder = files.first().map(|file| names::shelf(&file.path).0);
            let alone = folder.and_then(|folder| in_folder.get(folder)) == Some(&1);
            book(files, alone, pictures)
        })
        .collect()
}

#[cfg(test)]
mod tests;
