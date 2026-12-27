use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::{Mark, Recording, recordings};
use wordperch_content::helper::{Helper, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

const FORMATS: [(&str, AudioFormat); 6] = [
    ("m4b", AudioFormat::M4a),
    ("m4a", AudioFormat::M4a),
    ("mp3", AudioFormat::Mp3),
    ("flac", AudioFormat::Flac),
    ("opus", AudioFormat::Opus),
    ("ogg", AudioFormat::Ogg),
];
const CHAPTERS: [(&str, u64); 3] = [("One", 0), ("Two — Überfahrt", 4000), ("Three", 9500)];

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

fn tale(suffix: &str) -> PathBuf {
    let made = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/audiobooks");
    made.join(format!("tale.{suffix}"))
}

fn read(path: PathBuf) -> Outcome<Option<Recording>> {
    Ok(recordings(&helper(), vec![path])?.pop().ok_or("one answer")?)
}

fn changed(folder: &Path, changes: &[(&[u8; 4], &[u8; 4])]) -> Outcome<PathBuf> {
    let mut bytes = fs::read(tale("m4b"))?;
    for (from, to) in changes {
        let places: Vec<usize> = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, found)| found == from)
            .map(|(at, _)| at)
            .collect();
        assert!(!places.is_empty(), "the file has this mark");
        for at in places {
            bytes.get_mut(at..at + 4).ok_or("inside")?.copy_from_slice(*to);
        }
    }
    let path = folder.join("changed.m4b");
    fs::write(&path, bytes)?;
    Ok(path)
}

fn told(marks: &[Mark]) -> Vec<(&str, u64)> {
    marks
        .iter()
        .map(|mark| (mark.title.as_deref().unwrap_or_default(), mark.start_ms))
        .collect()
}

#[test]
fn every_format_tells_its_chapters_and_people() -> Outcome<()> {
    let read = recordings(&helper(), FORMATS.iter().map(|(suffix, _)| tale(suffix)).collect())?;
    for ((suffix, format), book) in FORMATS.iter().zip(read) {
        let book = book.ok_or("a readable tale")?;
        assert_eq!(book.format, Some(*format), "{suffix}");
        assert!(book.plays(), "{suffix}");
        assert_eq!(book.album.as_deref(), Some("The Tide Book"), "{suffix}");
        assert_eq!(book.author.as_deref(), Some("A. Writer"), "{suffix}");
        assert_eq!(book.narrator.as_deref(), Some("N. Reader"), "{suffix}");
        assert_eq!(book.year, Some(2024), "{suffix}");
        assert_eq!(book.cover, matches!(*suffix, "m4b" | "m4a" | "mp3"), "{suffix}");
        assert_eq!(told(&book.marks), CHAPTERS, "{suffix}");
        let length = book.length_ms.ok_or("a length")?;
        assert!((11_900..=12_300).contains(&length), "{suffix} lasts {length}");
    }
    Ok(())
}

#[test]
fn either_kind_of_chapter_mark_is_enough() -> Outcome<()> {
    let folder = tempfile::tempdir()?;
    let track = read(changed(folder.path(), &[(b"chpl", b"free")])?)?.ok_or("a tale")?;
    assert_eq!(told(&track.marks), CHAPTERS);
    assert_eq!(track.marks.first().and_then(|mark| mark.end_ms), Some(4000));
    let list = read(changed(folder.path(), &[(b"chap", b"free")])?)?.ok_or("a tale")?;
    assert_eq!(told(&list.marks), CHAPTERS);
    let neither = read(changed(folder.path(), &[(b"chap", b"free"), (b"chpl", b"free")])?)?.ok_or("a tale")?;
    assert_eq!(neither.marks, []);
    assert!(neither.plays());
    Ok(())
}

#[test]
fn a_protected_file_is_named_and_never_playable() -> Outcome<()> {
    let folder = tempfile::tempdir()?;
    for kind in [b"enca", b"drms", b"aavd"] {
        let book = read(changed(folder.path(), &[(b"mp4a", kind)])?)?.ok_or("a protected file")?;
        assert!(book.locked);
        assert!(!book.plays());
        assert_eq!(book.format, None);
        assert_eq!(book.album.as_deref(), Some("The Tide Book"));
    }
    Ok(())
}

#[test]
fn a_cut_or_mangled_file_never_stops_the_others() -> Outcome<()> {
    let folder = tempfile::tempdir()?;
    let whole = fs::read(tale("m4b"))?;
    let mut files = vec![tale("mp3")];
    for (number, keep) in (0..whole.len()).step_by(whole.len() / 24).enumerate() {
        let path = folder.path().join(format!("{number}.m4b"));
        let mut bytes = whole.clone();
        for byte in bytes.iter_mut().skip(keep).step_by(7).take(64) {
            *byte = 0xff;
        }
        fs::write(&path, &bytes)?;
        files.push(path);
        let cut = folder.path().join(format!("{number}-cut.m4b"));
        fs::write(&cut, whole.get(..keep).unwrap_or_default())?;
        files.push(cut);
    }
    let asked = files.len();
    let read = recordings(&helper(), files)?;
    assert_eq!(read.len(), asked);
    assert!(read.first().is_some_and(Option::is_some));
    for book in read.into_iter().flatten() {
        for mark in &book.marks {
            assert!(book.length_ms.is_none_or(|length| mark.start_ms < length));
            assert!(mark.end_ms.is_none_or(|end| end > mark.start_ms));
        }
    }
    Ok(())
}
