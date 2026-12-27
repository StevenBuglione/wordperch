mod about;
mod flac;
mod mp4;
mod numbering;

use std::io::Read;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use symphonia::core::formats::well_known::{FORMAT_ID_FLAC, FORMAT_ID_ISOMP4};
use symphonia::core::formats::{FormatReader, Track, TrackType};
use symphonia::core::meta::{Chapter, ChapterGroup, ChapterGroupItem, RawValue, StandardTag, Tag};
use wordperch_content::audio::MOST_FILES;
use wordperch_content::audiobook::{MOST_MARKS, Mark, Recording};
use wordperch_content::helper::{JobResult, Reply};

use self::numbering::Numbering;
use crate::audio;

const LONGEST_MS: u64 = audio::LONGEST_SECONDS * 1000;
const MOST_NAMES: usize = 8;

fn four(from: &mut impl Read) -> Option<[u8; 4]> {
    let mut bytes = [0; 4];
    from.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn milliseconds(track: &Track) -> Option<u64> {
    let length = track.time_base?.calc_duration(track.duration?)?.as_millis();
    u64::try_from(length)
        .ok()
        .filter(|length| (1..=LONGEST_MS).contains(length))
}

#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn add(&mut self, name: &str) {
        if let Some(name) = audio::text(name)
            && self.0.len() < MOST_NAMES
            && !self.0.contains(&name)
        {
            self.0.push(name);
        }
    }

    fn joined(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.join("; "))
    }
}

#[derive(Default)]
struct People {
    artist: Names,
    album_artist: Names,
    author: Names,
    composer: Names,
    narrator: Names,
}

fn labelled<'a>(tag: &'a Tag, label: &str) -> Option<&'a str> {
    let RawValue::String(value) = &tag.raw.value else {
        return None;
    };
    let ends = |name: &str| {
        name.rsplit(':')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(label))
    };
    let mut fields = tag.raw.sub_fields.iter().flatten();
    let described = fields.any(|field| matches!(&field.value, RawValue::String(name) if ends(name)));
    (ends(&tag.raw.key) || described).then_some(value.as_str())
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "an audiobook has a few of the hundreds of tags there are"
)]
fn note(book: &mut Recording, people: &mut People, numbering: &mut Numbering, tag: &Tag) {
    numbering.note(tag);
    if let Some(name) = labelled(tag, "narrator") {
        people.narrator.add(name);
    }
    if let Some(name) = labelled(tag, "series") {
        book.series = audio::text(name).or(book.series.take());
    }
    if let Some(name) = labelled(tag, "movementname") {
        book.series = book.series.take().or(audio::text(name));
    }
    if let Some(isbn) = labelled(tag, "isbn") {
        book.isbn = audio::text(isbn).or(book.isbn.take());
    }
    let Some(known) = &tag.std else {
        return;
    };
    match known {
        StandardTag::TrackTitle(title) => book.title = audio::text(title).or(book.title.take()),
        StandardTag::Album(album) => book.album = audio::text(album).or(book.album.take()),
        StandardTag::Artist(name) => people.artist.add(name),
        StandardTag::AlbumArtist(name) => people.album_artist.add(name),
        StandardTag::Author(name) => people.author.add(name),
        StandardTag::Composer(name) | StandardTag::Writer(name) => people.composer.add(name),
        StandardTag::Narrator(name) => people.narrator.add(name),
        StandardTag::MovementName(name) => book.series = book.series.take().or(audio::text(name)),
        StandardTag::Language(name) => book.language = audio::text(name).or(book.language.take()),
        StandardTag::Description(about) | StandardTag::Comment(about) => {
            let about = about::plain(about);
            if about.as_ref().map_or(0, String::len) > book.about.as_ref().map_or(0, String::len) {
                book.about = about;
            }
        }
        StandardTag::DiscNumber(disc) => book.disc = audio::positive(*disc).or(book.disc),
        StandardTag::TrackNumber(number) => book.number = audio::positive(*number).or(book.number),
        StandardTag::RecordingDate(date) | StandardTag::ReleaseDate(date) => {
            book.year = audio::year(date).or(book.year);
        }
        StandardTag::RecordingYear(date) | StandardTag::ReleaseYear(date) => {
            book.year = audio::positive(u64::from(*date)).or(book.year);
        }
        _ => {}
    }
}

fn title(tags: &[Tag]) -> Option<String> {
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "only two of the tags are a chapter's name"
    )]
    tags.iter()
        .filter_map(|tag| tag.std.as_ref())
        .find_map(|tag| match tag {
            StandardTag::ChapterTitle(name) | StandardTag::TrackTitle(name) => audio::text(name),
            _ => None,
        })
}

fn mark(chapter: &Chapter) -> Option<Mark> {
    let at = |time: i128| u64::try_from(time).ok().filter(|time| *time <= LONGEST_MS);
    Some(Mark {
        title: title(&chapter.tags),
        start_ms: at(chapter.start_time.as_millis())?,
        end_ms: chapter.end_time.and_then(|time| at(time.as_millis())),
    })
}

fn flattened(group: &ChapterGroup, deep: usize, marks: &mut Vec<Mark>) {
    for item in &group.items {
        match item {
            ChapterGroupItem::Chapter(chapter) if marks.len() < MOST_MARKS => marks.extend(mark(chapter)),
            ChapterGroupItem::Group(group) if deep > 0 => flattened(group, deep - 1, marks),
            ChapterGroupItem::Chapter(_) | ChapterGroupItem::Group(_) => {}
        }
    }
}

fn ordered(mut marks: Vec<Mark>, length: Option<u64>) -> Vec<Mark> {
    marks.retain(|mark| length.is_none_or(|length| mark.start_ms < length));
    marks.sort_by_key(|mark| mark.start_ms);
    marks.dedup_by_key(|mark| mark.start_ms);
    for mark in &mut marks {
        let end = mark.end_ms.filter(|end| *end > mark.start_ms);
        mark.end_ms = end.map(|end| length.map_or(end, |length| end.min(length)));
    }
    marks.truncate(MOST_MARKS);
    marks
}

fn read(path: &Path) -> Option<Recording> {
    let known = mp4::read(path);
    let locked = known.as_ref().is_some_and(|known| known.locked);
    let mut book = Recording {
        locked,
        ..Recording::default()
    };
    let covers = usize::try_from(audio::LARGEST_COVER).ok()?;
    let Some(mut file) = audio::open(path, covers) else {
        return locked.then_some(book);
    };
    describe(&mut book, file.as_mut());
    let container = file.format_info().format;
    let Some(track) = file.default_track(TrackType::Audio) else {
        return locked.then_some(book);
    };
    if !locked {
        book.format = Some(audio::format(container, track)?);
    }
    book.length_ms = milliseconds(track);
    let mut marks = Vec::new();
    if let Some(group) = file.chapters() {
        flattened(group, 4, &mut marks);
    }
    if marks.is_empty() && container == FORMAT_ID_ISOMP4 {
        marks = known.map_or_else(Vec::new, |known| known.marks);
    }
    if container == FORMAT_ID_FLAC {
        let named = flac::marks(path);
        if !named.is_empty() {
            marks = named;
        }
    }
    book.marks = ordered(marks, book.length_ms);
    Some(book)
}

fn describe(book: &mut Recording, file: &mut dyn FormatReader) {
    let mut people = People::default();
    let mut numbering = Numbering::default();
    audio::each_revision(file, |tags, pictures| {
        book.cover |= !pictures.is_empty();
        for tag in &tags {
            note(book, &mut people, &mut numbering, tag);
        }
    });
    book.series_number = book.series.as_deref().and_then(|series| numbering.within(series));
    let named = [&people.author, &people.album_artist, &people.artist];
    book.author = named.iter().find_map(|names| names.joined());
    let reader = people
        .composer
        .joined()
        .filter(|name| Some(name) != book.author.as_ref());
    book.narrator = people.narrator.joined().or(reader);
}

pub(crate) fn recordings(files: &[PathBuf]) -> Reply {
    let files = files.iter().take(MOST_FILES);
    let recordings = files
        .map(|path| std::panic::catch_unwind(AssertUnwindSafe(|| read(path))).unwrap_or(None))
        .collect();
    Reply::Done {
        result: JobResult::Audiobook { recordings },
    }
}
