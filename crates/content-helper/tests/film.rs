use std::path::{Path, PathBuf};
use std::time::Duration;

use wordperch_content::film::{Film, MOST_FILMS, Subtitles, read, subtitles};
use wordperch_content::helper::{Helper, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn helper() -> Helper {
    Helper::new(
        env!("CARGO_BIN_EXE_wordperch-content-helper"),
        Limits {
            timeout: Duration::from_secs(30),
            memory_bytes: 512 << 20,
            cpu_seconds: 30,
            ..Limits::default()
        },
    )
}

fn drawn(suffix: &str) -> PathBuf {
    let films = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/films");
    films.join(format!("tide.{suffix}"))
}

fn marks(film: &Film) -> Vec<(u64, Option<&str>)> {
    let told = film.marks.iter();
    told.map(|mark| (mark.start_ms, mark.title.as_deref())).collect()
}

fn without(what: &[u8]) -> Outcome<Film> {
    let mut bytes = std::fs::read(drawn("mp4"))?;
    while let Some(place) = bytes.windows(what.len()).position(|some| some == what) {
        bytes
            .get_mut(place..place + 4)
            .ok_or("the part")?
            .copy_from_slice(b"free");
    }
    let changed = tempfile::NamedTempFile::new()?;
    std::fs::write(changed.path(), bytes)?;
    let film = read(&helper(), vec![changed.path().to_owned()])?.pop();
    Ok(film.flatten().ok_or("a readable film")?)
}

const CHAPTERS: [(u64, Option<&str>); 3] = [(0, Some("The Crossing")), (2000, Some("Somebody’s Lamp")), (4500, None)];

#[test]
fn every_kind_of_film_tells_its_length_codecs_and_chapters() -> Outcome<()> {
    let kinds = [("mp4", "h264", "aac"), ("mkv", "h264", "opus"), ("webm", "vp9", "opus")];
    let found = read(&helper(), kinds.iter().map(|(suffix, _, _)| drawn(suffix)).collect())?;
    for ((suffix, picture, sound), film) in kinds.into_iter().zip(found) {
        let film = film.ok_or("a readable film")?;
        assert_eq!(film.picture.as_deref(), Some(picture), "{suffix}");
        assert_eq!(film.sounds, [sound], "{suffix}");
        assert_eq!((film.width, film.height), (96, 54), "{suffix}");
        let length = film.duration_ms.ok_or("a length")?;
        assert!((5_990..=6_150).contains(&length), "{suffix} {length}");
        assert_eq!(marks(&film), CHAPTERS, "{suffix}");
    }
    Ok(())
}

#[test]
fn either_list_of_chapters_an_mp4_can_have_is_enough() -> Outcome<()> {
    assert_eq!(marks(&without(b"tref")?), CHAPTERS);
    assert_eq!(marks(&without(b"chpl")?), CHAPTERS.get(..2).ok_or("the named ones")?);
    Ok(())
}

fn rows(track: &Subtitles) -> Vec<(u64, u64, &str)> {
    let lines = track.lines.iter();
    lines
        .map(|line| (line.start_ms, line.end_ms, line.text.as_str()))
        .collect()
}

#[test]
fn the_subtitles_inside_an_mp4_are_read_and_its_chapters_are_none() -> Outcome<()> {
    let films = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/films");
    let found = subtitles(&helper(), films.join("tide-lines.mp4"))?;
    let named: Vec<_> = found
        .iter()
        .map(|track| (track.language.as_deref(), track.name.as_deref()))
        .collect();
    assert_eq!(named, [(Some("eng"), None), (Some("spa"), Some("Para el mar"))]);
    let english = found.first().ok_or("the first track")?;
    assert_eq!(
        rows(english),
        [(1000, 2500, "Is that the ferry?"), (3000, 4000, "No.\nIt’s a lamp.")]
    );
    for suffix in ["mp4", "mkv", "webm"] {
        assert_eq!(subtitles(&helper(), drawn(suffix))?, [], "{suffix}");
    }
    Ok(())
}

#[test]
fn damaged_subtitles_still_get_an_answer() -> Outcome<()> {
    let films = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/films");
    let whole = std::fs::read(films.join("tide-lines.mp4"))?;
    let changed = tempfile::NamedTempFile::new()?;
    let start = whole
        .windows(4)
        .position(|some| some == b"sbtl")
        .ok_or("the subtitles")?;
    for place in (start..(start + 1_200).min(whole.len())).step_by(61) {
        let mut bytes = whole.clone();
        for byte in bytes.iter_mut().skip(place).take(4) {
            *byte = 0xFF;
        }
        std::fs::write(changed.path(), bytes)?;
        assert!(subtitles(&helper(), changed.path().to_owned())?.len() <= 2);
    }
    Ok(())
}

#[test]
fn what_is_no_film_or_is_cut_short_is_told_apart_and_never_stops_the_others() -> Outcome<()> {
    let nothing = tempfile::NamedTempFile::new()?;
    let short = tempfile::NamedTempFile::new()?;
    let whole = std::fs::read(drawn("mkv"))?;
    std::fs::write(short.path(), whole.get(..200).ok_or("a start")?)?;
    let sound = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/music/tide.m4a");
    let files = vec![nothing.path().to_owned(), short.path().to_owned(), sound, drawn("mp4")];
    let found: Vec<bool> = read(&helper(), files)?.iter().map(Option::is_some).collect();
    assert_eq!(found, [false, false, false, true]);
    Ok(())
}

#[test]
fn every_damaged_byte_of_the_index_still_gets_an_answer() -> Outcome<()> {
    for suffix in ["mp4", "mkv"] {
        let whole = std::fs::read(drawn(suffix))?;
        let folder = tempfile::tempdir()?;
        let mut files = Vec::new();
        for (index, place) in (0..whole.len().min(6_000)).step_by(97).take(MOST_FILMS).enumerate() {
            let mut bytes = whole.clone();
            for byte in bytes.iter_mut().skip(place).take(4) {
                *byte = 0xFF;
            }
            let path = folder.path().join(index.to_string());
            std::fs::write(&path, bytes)?;
            files.push(path);
        }
        assert_eq!(read(&helper(), files.clone())?.len(), files.len());
    }
    Ok(())
}

#[test]
fn only_so_many_are_read_at_once() {
    let files = vec![drawn("mp4"); MOST_FILMS + 1];
    assert!(read(&helper(), files).is_err());
}
