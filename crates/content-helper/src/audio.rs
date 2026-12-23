use std::fs::File;
use std::io::{BufReader, Read as _};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{ImageReader, Limits};
use lofty::config::{GlobalOptions, ParseOptions, apply_global_options};
use lofty::file::{AudioFile as _, FileType, TaggedFile, TaggedFileExt as _};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor as _, ItemKey, Tag};
use wordperch_content::audio::{Answer, AudioFormat, CoverIn, LONGEST_TEXT, MOST_FILES, Tags};
use wordperch_content::helper::{JobResult, Reply};

const LARGEST_TAG: usize = 64 << 20;
const LARGEST_COVER: u64 = 32 << 20;
const LARGEST_SIDE: u32 = 16_384;
const LONGEST_SECONDS: u64 = 7 * 24 * 3600;

fn text(value: Option<&str>) -> Option<String> {
    let clean: String = value?
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(LONGEST_TEXT)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

const FORMATS: [(FileType, AudioFormat); 6] = [
    (FileType::Mpeg, AudioFormat::Mp3),
    (FileType::Mp4, AudioFormat::M4a),
    (FileType::Flac, AudioFormat::Flac),
    (FileType::Wav, AudioFormat::Wav),
    (FileType::Vorbis, AudioFormat::Ogg),
    (FileType::Opus, AudioFormat::Opus),
];

fn format(kind: FileType) -> Option<AudioFormat> {
    FORMATS
        .iter()
        .find(|(known, _)| *known == kind)
        .map(|(_, format)| *format)
}

fn open(path: &Path, covers: bool) -> Option<TaggedFile> {
    apply_global_options(GlobalOptions::new().allocation_limit(LARGEST_TAG));
    let probe = Probe::new(BufReader::new(File::open(path).ok()?));
    let probe = probe.guess_file_type().ok()?;
    format(probe.file_type()?)?;
    probe.options(ParseOptions::new().read_cover_art(covers)).read().ok()
}

fn positive(number: Option<u32>) -> Option<u32> {
    number.filter(|number| (1..=9999).contains(number))
}

fn number(tag: &Tag) -> Option<u32> {
    let written = tag.get_string(ItemKey::TrackNumber)?;
    written.split('/').next()?.trim().parse().ok()
}

fn year(tag: &Tag) -> Option<u32> {
    let written = tag.get_string(ItemKey::RecordingDate);
    let written = written.or_else(|| tag.get_string(ItemKey::Year))?;
    positive(written.trim().get(..4)?.parse().ok())
}

fn read(path: &Path) -> Option<Tags> {
    let file = open(path, false)?;
    let length = file.properties().duration().as_secs_f64().round();
    let seconds = std::time::Duration::try_from_secs_f64(length).ok()?.as_secs();
    let seconds = (1..=LONGEST_SECONDS).contains(&seconds).then_some(seconds);
    if file.properties().is_empty() || file.properties().sample_rate() == Some(0) {
        return None;
    }
    let tag = file.primary_tag().or_else(|| file.first_tag());
    Some(Tags {
        format: format(file.file_type())?,
        seconds: seconds.and_then(|seconds| u32::try_from(seconds).ok()),
        title: text(tag.and_then(Tag::title).as_deref()),
        artist: text(tag.and_then(Tag::artist).as_deref()),
        album: text(tag.and_then(Tag::album).as_deref()),
        album_artist: text(tag.and_then(|tag| tag.get_string(ItemKey::AlbumArtist))),
        disc: positive(tag.and_then(Tag::disk)),
        number: positive(tag.and_then(|tag| tag.track().or_else(|| number(tag)))),
        year: tag.and_then(year),
        genre: text(tag.and_then(Tag::genre).as_deref()),
    })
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
    let file = open(path, true)?;
    let pictures = || file.tags().iter().flat_map(Tag::pictures);
    let front = pictures().find(|picture| picture.pic_type() == PictureType::CoverFront);
    Some(front.or_else(|| pictures().next())?.data().to_vec())
}

fn whole(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = File::open(path).ok()?.take(LARGEST_COVER + 1).read_to_end(&mut bytes);
    (u64::try_from(read.ok()?).ok()? <= LARGEST_COVER).then_some(bytes)
}

fn draw(from: &CoverIn, size: u32, output: &Path) -> Option<()> {
    let bytes = match from {
        CoverIn::Song(path) => embedded(path),
        CoverIn::Picture(path) => whole(path),
    }?;
    let reader = ImageReader::new(std::io::Cursor::new(bytes));
    let mut reader = reader.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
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
