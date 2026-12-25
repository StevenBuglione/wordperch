mod wave;

use std::fs::File;
use std::io::Read as _;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::imageops::FilterType;
use image::{ImageReader, Limits};
use symphonia::core::codecs::audio::well_known::{CODEC_ID_OPUS, CODEC_ID_VORBIS};
use symphonia::core::common::Limit;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::{
    FORMAT_ID_FLAC, FORMAT_ID_ISOMP4, FORMAT_ID_MP3, FORMAT_ID_OGG, FORMAT_ID_WAVE,
};
use symphonia::core::formats::{FormatId, FormatOptions, FormatReader, Track, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, StandardTag, StandardVisualKey, Tag, Visual};
use wordperch_content::audio::{Answer, AudioFormat, CoverIn, LONGEST_TEXT, MOST_FILES, Tags};
use wordperch_content::helper::{JobResult, Reply};

const DAY_AND_MONTH: &str = "TDAT";
const LARGEST_TEXT: usize = 64 << 10;
pub(crate) const LARGEST_COVER: u64 = 32 << 20;
const LARGEST_SIDE: u32 = 16_384;
pub(crate) const LONGEST_SECONDS: u64 = 7 * 24 * 3600;

pub(crate) fn text(value: &str) -> Option<String> {
    clean(value, LONGEST_TEXT)
}

pub(crate) fn clean(value: &str, longest: usize) -> Option<String> {
    let clean: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(longest)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

const FORMATS: [(FormatId, AudioFormat); 4] = [
    (FORMAT_ID_MP3, AudioFormat::Mp3),
    (FORMAT_ID_ISOMP4, AudioFormat::M4a),
    (FORMAT_ID_FLAC, AudioFormat::Flac),
    (FORMAT_ID_WAVE, AudioFormat::Wav),
];

pub(crate) fn open(path: &Path, largest_cover: usize) -> Option<Box<dyn FormatReader>> {
    let file = File::open(path).ok()?;
    let stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let limits = MetadataOptions::default()
        .limit_tag_bytes(Limit::Maximum(LARGEST_TEXT))
        .limit_visual_bytes(Limit::Maximum(largest_cover));
    let probe = symphonia::default::get_probe();
    probe.probe(&Hint::new(), stream, FormatOptions::default(), limits).ok()
}

pub(crate) fn format(container: FormatId, song: &Track) -> Option<AudioFormat> {
    if container != FORMAT_ID_OGG {
        let known = FORMATS.iter().find(|(known, _)| *known == container);
        return known.map(|(_, format)| *format);
    }
    match song.codec_params.as_ref()?.audio()?.codec {
        CODEC_ID_VORBIS => Some(AudioFormat::Ogg),
        CODEC_ID_OPUS => Some(AudioFormat::Opus),
        _ => None,
    }
}

fn seconds(song: &Track) -> Option<u32> {
    let length = song.time_base?.calc_duration(song.duration?)?;
    let length = Duration::try_from_secs_f64(length.as_secs_f64().round())
        .ok()?
        .as_secs();
    let length = (1..=LONGEST_SECONDS).contains(&length).then_some(length)?;
    u32::try_from(length).ok()
}

pub(crate) fn positive(number: u64) -> Option<u32> {
    u32::try_from(number).ok().filter(|number| (1..=9999).contains(number))
}

pub(crate) fn year(written: &str) -> Option<u32> {
    positive(written.trim().get(..4)?.parse().ok()?)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a song has a few of the hundreds of tags there are"
)]
fn note(tags: &mut Tags, tag: &StandardTag) {
    match tag {
        StandardTag::TrackTitle(title) => tags.title = text(title).or(tags.title.take()),
        StandardTag::Artist(artist) => tags.artist = text(artist).or(tags.artist.take()),
        StandardTag::Album(album) => tags.album = text(album).or(tags.album.take()),
        StandardTag::AlbumArtist(artist) => tags.album_artist = text(artist).or(tags.album_artist.take()),
        StandardTag::Genre(genre) => tags.genre = text(genre).or(tags.genre.take()),
        StandardTag::DiscNumber(disc) => tags.disc = positive(*disc).or(tags.disc),
        StandardTag::TrackNumber(number) => tags.number = positive(*number).or(tags.number),
        StandardTag::RecordingDate(date) => tags.year = year(date).or(tags.year),
        StandardTag::RecordingYear(date) => tags.year = positive(u64::from(*date)).or(tags.year),
        StandardTag::ReleaseDate(date) | StandardTag::ReleaseTime(date) => tags.year = tags.year.or(year(date)),
        StandardTag::ReleaseYear(date) => tags.year = tags.year.or(positive(u64::from(*date))),
        _ => {}
    }
}

pub(crate) fn each_revision(file: &mut dyn FormatReader, mut found: impl FnMut(Vec<Tag>, Vec<Visual>)) {
    let mut log = file.metadata();
    loop {
        let last = log.is_latest();
        let revision = if last { log.current().cloned() } else { log.pop() };
        if let Some(revision) = revision {
            let mut tags = revision.media.tags;
            tags.retain(|tag| tag.raw.key != DAY_AND_MONTH);
            found(tags, revision.media.visuals);
        }
        if last {
            return;
        }
    }
}

fn read(path: &Path) -> Option<Tags> {
    let mut file = open(path, 0)?;
    let container = file.format_info().format;
    let song = file.default_track(TrackType::Audio)?;
    let mut tags = Tags {
        format: format(container, song)?,
        seconds: seconds(song),
        title: None,
        artist: None,
        album: None,
        album_artist: None,
        disc: None,
        number: None,
        year: None,
        genre: None,
    };
    each_revision(file.as_mut(), |found, _| {
        for tag in found.into_iter().filter_map(|tag| tag.std) {
            note(&mut tags, &tag);
        }
    });
    if container == FORMAT_ID_WAVE {
        wave::note(path, &mut tags);
    }
    Some(tags)
}

pub(crate) fn tags(files: &[PathBuf]) -> Reply {
    let files = files.iter().take(MOST_FILES);
    let files = files
        .map(|path| std::panic::catch_unwind(AssertUnwindSafe(|| read(path))).unwrap_or(None))
        .collect();
    Reply::Done {
        result: JobResult::Audio(Answer::Tags(files)),
    }
}

fn embedded(path: &Path) -> Option<Vec<u8>> {
    let mut file = open(path, usize::try_from(LARGEST_COVER).ok()?)?;
    let mut best: Option<Visual> = None;
    let front = |picture: &Visual| picture.usage == Some(StandardVisualKey::FrontCover);
    each_revision(file.as_mut(), |_, pictures| {
        for picture in pictures {
            if best.is_none() || (front(&picture) && !best.as_ref().is_some_and(front)) {
                best = Some(picture);
            }
        }
    });
    best.map(|picture| picture.data.into_vec())
}

pub(crate) fn whole(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = File::open(path).ok()?.take(LARGEST_COVER + 1).read_to_end(&mut bytes);
    (u64::try_from(read.ok()?).ok()? <= LARGEST_COVER).then_some(bytes)
}

pub(crate) fn opened(bytes: Vec<u8>) -> Option<image::DynamicImage> {
    let reader = ImageReader::new(std::io::Cursor::new(bytes));
    let mut reader = reader.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    reader.decode().ok()
}

fn draw(from: &CoverIn, size: u32, output: &Path) -> Option<()> {
    let picture = opened(match from {
        CoverIn::Song(path) => embedded(path),
        CoverIn::Picture(path) => whole(path),
    }?)?;
    let picture = if picture.width() > size || picture.height() > size {
        picture.resize(size, size, FilterType::Triangle)
    } else {
        picture
    };
    let drawn = crate::comic::on_white(&picture);
    std::fs::write(output, crate::comic::encode(&drawn).ok()?).ok()
}

pub(crate) fn cover(from: &CoverIn, size: u32, output: &Path) -> Reply {
    Reply::Done {
        result: JobResult::Audio(Answer::Cover(draw(from, size, output).is_some())),
    }
}
