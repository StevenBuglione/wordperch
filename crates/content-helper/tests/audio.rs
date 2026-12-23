use std::fs::{self, File};
use std::os::fd::AsRawFd as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wordperch_content::audio::{AudioFormat, CoverIn, MOST_FILES, Tags, cover, tags};
use wordperch_content::helper::{Helper, HelperError, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

const FORMATS: [(&str, AudioFormat); 6] = [
    ("mp3", AudioFormat::Mp3),
    ("m4a", AudioFormat::M4a),
    ("flac", AudioFormat::Flac),
    ("wav", AudioFormat::Wav),
    ("ogg", AudioFormat::Ogg),
    ("opus", AudioFormat::Opus),
];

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

fn tone(suffix: &str) -> PathBuf {
    let music = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/music");
    music.join(format!("tide.{suffix}"))
}

#[test]
fn every_format_tells_its_tags_and_length() -> Outcome<()> {
    let read = tags(&helper(), FORMATS.iter().map(|(suffix, _)| tone(suffix)).collect())?;
    for ((suffix, format), tags) in FORMATS.iter().zip(read) {
        let found = tags.ok_or("a readable tone")?;
        let expected = Tags {
            format: *format,
            seconds: Some(2),
            title: Some("Tide".to_owned()),
            artist: Some("The Tones".to_owned()),
            album: Some("Harbour".to_owned()),
            album_artist: found.album_artist.clone(),
            disc: found.disc,
            number: Some(2),
            year: Some(2024),
            genre: Some("Ambient".to_owned()),
        };
        assert_eq!(found, expected, "{suffix}");
        if *suffix != "wav" {
            assert_eq!(found.album_artist.as_deref(), Some("The Tones"), "{suffix}");
            assert_eq!(found.disc, Some(1), "{suffix}");
        }
    }
    Ok(())
}

fn with_frames(frames: &[(&str, &str)]) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    for (name, text) in frames {
        body.extend(name.as_bytes());
        body.extend(u32::try_from(text.len() + 1).unwrap_or_default().to_be_bytes());
        body.extend([0, 0, 0]);
        body.extend(text.as_bytes());
    }
    let size = body.len();
    let mut song = b"ID3\x03\x00\x00".to_vec();
    song.extend([21, 14, 7, 0].map(|shift| u8::try_from((size >> shift) & 0x7f).unwrap_or_default()));
    song.extend(body);
    let plain = fs::read(tone("mp3"))?;
    let size = plain.iter().skip(6).take(4);
    let size = size.fold(0, |size, byte| (size << 7) | usize::from(*byte));
    song.extend(plain.iter().skip(10 + size));
    Ok(song)
}

#[test]
fn the_year_is_when_it_was_recorded_and_never_a_day_and_month() -> Outcome<()> {
    let dir = tempfile::tempdir()?;
    let mut songs = Vec::new();
    for (name, frames) in [
        (
            "both",
            &[("TYER", "1999"), ("TDRL", "2011-02-03"), ("TDAT", "0506")][..],
        ),
        ("released", &[("TDRL", "2011-02-03")]),
        ("day", &[("TDAT", "0506"), ("TRCK", "0"), ("TIT2", "  ")]),
    ] {
        let path = dir.path().join(format!("{name}.mp3"));
        fs::write(&path, with_frames(frames)?)?;
        songs.push(path);
    }
    let read = tags(&helper(), songs)?;
    let years: Vec<_> = read.iter().flatten().map(|tags| tags.year).collect();
    assert_eq!(years, [Some(1999), Some(2011), None]);
    let last = read[2].as_ref().ok_or("a readable song")?;
    assert_eq!((last.number, last.title.as_deref()), (None, None));
    Ok(())
}

#[test]
fn a_song_is_known_by_its_bytes_and_read_from_an_open_file() -> Outcome<()> {
    let dir = tempfile::tempdir()?;
    let disguised = dir.path().join("really-flac.mp3");
    fs::copy(tone("flac"), &disguised)?;
    let open = File::open(&disguised)?;
    let shared = PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), open.as_raw_fd()));
    let read = tags(&helper(), vec![shared])?;
    assert_eq!(read[0].as_ref().map(|tags| tags.format), Some(AudioFormat::Flac));
    Ok(())
}

#[test]
fn damaged_files_are_refused_one_by_one() -> Outcome<()> {
    let dir = tempfile::tempdir()?;
    let mut songs = Vec::new();
    let mut put = |name: String, bytes: &[u8]| -> std::io::Result<()> {
        let path = dir.path().join(name);
        fs::write(&path, bytes)?;
        songs.push(path);
        Ok(())
    };
    put("empty.mp3".into(), b"")?;
    put("words.flac".into(), b"these are only words, not a song at all")?;
    put("page.m4a".into(), &fs::read(tone("mp3"))?[..3])?;
    for (suffix, _) in FORMATS {
        let whole = fs::read(tone(suffix))?;
        for part in 1..8 {
            put(format!("cut-{part}.{suffix}"), &whole[..whole.len() * part / 8])?;
            let mut noisy = whole.clone();
            let mut seed = u32::try_from(part)? * 7919;
            for _ in 0..200 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let at = usize::try_from(seed >> 8)? % noisy.len().min(4096);
                noisy[at] = seed.to_le_bytes()[3];
            }
            put(format!("noisy-{part}.{suffix}"), &noisy)?;
        }
    }
    let good = tone("ogg");
    for some in songs.chunks(MOST_FILES - 1) {
        let mut asked = some.to_vec();
        asked.push(good.clone());
        let read = tags(&helper(), asked)?;
        assert!(
            read.last().is_some_and(Option::is_some),
            "a good song beside damaged ones"
        );
    }
    let first = tags(&helper(), songs[..3].to_vec())?;
    assert_eq!(first, [None, None, None]);
    Ok(())
}

#[test]
fn a_tag_that_claims_to_be_huge_is_refused() -> Outcome<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("huge.flac");
    let mut bytes = b"fLaC".to_vec();
    bytes.extend([0x84, 0xff, 0xff, 0xff]);
    bytes.extend(u32::MAX.to_le_bytes());
    fs::write(&path, bytes)?;
    let mp3 = dir.path().join("huge.mp3");
    fs::write(&mp3, b"ID3\x04\x00\x00\x7f\x7f\x7f\x7fTIT2\x7f\x7f\x7f\x7f\x00\x00")?;
    assert_eq!(tags(&helper(), vec![path, mp3])?, [None, None]);
    Ok(())
}

fn wave(chunks: &[(&[u8; 4], u32, &[u8])]) -> Vec<u8> {
    let mut bytes = b"RIFF\xff\xff\xff\xffWAVE".to_vec();
    for (name, claimed, body) in chunks {
        bytes.extend(*name);
        bytes.extend(claimed.to_le_bytes());
        bytes.extend(*body);
    }
    bytes
}

#[test]
fn a_wave_file_is_read_for_its_info_wherever_it_stands() -> Outcome<()> {
    let dir = tempfile::tempdir()?;
    let form = b"\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00";
    let sound = vec![0; 32_000];
    let info = b"INFOINAM\x05\x00\x00\x00Dusk\0\0ITRK\x03\x00\x00\x007/9\0ICRD\x04\x00\x00\x001987";
    let torn = [info.as_slice(), b"IART\xff\xff\xff\x7fNo"].concat();
    let size = u32::try_from(info.len())?;
    let form = (b"fmt ", 16, form.as_slice());
    let data = (b"data", 32_000, sound.as_slice());
    let mut songs = Vec::new();
    for (name, chunks) in [
        ("after", vec![form, data, (b"LIST", size, info)]),
        ("before", vec![form, (b"LIST", size, info), data]),
        ("torn", vec![form, data, (b"LIST", size + 10, &torn)]),
        ("broken", vec![form, (b"LIST", size + 10, &torn), data]),
        ("huge", vec![form, data, (b"LIST", 0xffff_fff0, info)]),
        ("other", vec![form, (b"LIST", 12, b"adtlINAM\0\0\0\0"), data]),
        ("alone", vec![form, (b"LIST", 0xffff_fff0, b"INFOINAM\xf0\xff\xff\xef")]),
    ] {
        let path = dir.path().join(format!("{name}.wav"));
        fs::write(&path, wave(&chunks))?;
        songs.push(path);
    }
    let mut read = Vec::new();
    for song in songs {
        read.extend(tags(&helper(), vec![song])?);
    }
    let told: Vec<_> = read
        .iter()
        .map(|tags| {
            tags.as_ref()
                .map(|tags| (tags.title.as_deref(), tags.number, tags.year, tags.seconds))
        })
        .collect();
    let dusk = Some((Some("Dusk"), Some(7), Some(1987), Some(2)));
    let untold = Some((None, None, None, Some(2)));
    assert_eq!(told, [dusk, dusk, dusk, None, dusk, untold, None]);
    Ok(())
}

#[test]
fn a_cover_is_drawn_again_at_the_size_asked_for() -> Outcome<()> {
    let output = tempfile::NamedTempFile::new()?;
    let draw = |from: CoverIn, size: u32| -> Result<Option<Vec<u8>>, HelperError> {
        let found = cover(&helper(), from, size, output.path())?;
        Ok(found.then(|| fs::read(output.path())).transpose()?)
    };
    let beside = tone("wav").with_file_name("cover.png");
    for from in [
        CoverIn::Song(tone("mp3")),
        CoverIn::Song(tone("m4a")),
        CoverIn::Song(tone("flac")),
        CoverIn::Picture(beside.clone()),
    ] {
        let whole = draw(from.clone(), 1024)?.ok_or("a cover")?;
        assert_eq!(wordperch_content::comic::size::dimensions(&whole), Some((120, 80)));
        let small = draw(from, 64)?.ok_or("a cover")?;
        assert_eq!(wordperch_content::comic::size::dimensions(&small), Some((64, 43)));
        assert!(small.starts_with(b"\xff\xd8\xff"));
    }
    assert_eq!(draw(CoverIn::Song(tone("wav")), 300)?, None);
    assert_eq!(draw(CoverIn::Picture(tone("wav")), 300)?, None);
    assert_eq!(draw(CoverIn::Picture("/nowhere/cover.png".into()), 300)?, None);
    let mut wide = fs::read(&beside)?;
    wide.splice(16..24, [0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
    let bomb = tempfile::NamedTempFile::new()?;
    fs::write(bomb.path(), wide)?;
    assert_eq!(draw(CoverIn::Picture(bomb.path().into()), 300)?, None);
    Ok(())
}
