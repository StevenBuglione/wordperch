use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wordperch_content::audiobook::recordings;
use wordperch_content::helper::{Helper, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

type Tags = &'static [(&'static str, &'static str)];

const CASES: [(&str, Tags, Option<f64>); 16] = [
    ("series-part", &[("SERIES", "Perch"), ("SERIES-PART", "3")], Some(3.0)),
    ("a half", &[("series", "Perch"), ("series-part", "2.5")], Some(2.5)),
    ("a prequel", &[("series", "Perch"), ("series-part", "0")], Some(0.0)),
    ("a hash", &[("series", "Perch"), ("series-part", "#04")], Some(4.0)),
    ("an index", &[("series", "Perch"), ("series_index", "7")], Some(7.0)),
    ("a movement", &[("MVNM", "Perch"), ("MVIN", "10")], Some(10.0)),
    ("a movement of a few", &[("MVNM", "Perch"), ("MVIN", "2/5")], Some(2.0)),
    ("no movement", &[("MVNM", "Perch"), ("MVIN", "0")], None),
    ("a part", &[("series", "Perch"), ("part", "6")], Some(6.0)),
    (
        "its place before its part",
        &[("series", "Perch"), ("part", "6"), ("series-part", "1")],
        Some(1.0),
    ),
    (
        "a grouping",
        &[("series", "Perch"), ("GRP1", "Shore #8; Perch #9")],
        Some(9.0),
    ),
    ("another grouping", &[("series", "Perch"), ("GRP1", "Shore #8")], None),
    ("a range", &[("series", "Perch"), ("series-part", "1-3")], None),
    ("words", &[("series", "Perch"), ("series-part", "inf")], None),
    ("no number", &[("series", "Perch 5")], None),
    ("no series", &[("series-part", "3")], None),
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

fn tale(suffix: &str) -> Outcome<Vec<u8>> {
    let made = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/audiobooks");
    Ok(fs::read(made.join(format!("tale.{suffix}")))?)
}

fn seven_bits(size: usize) -> Outcome<[u8; 4]> {
    let size = u32::try_from(size)?;
    let mut bytes = [0; 4];
    for (byte, shift) in bytes.iter_mut().zip([21, 14, 7, 0]) {
        *byte = u8::try_from((size >> shift) & 0x7f)?;
    }
    Ok(bytes)
}

fn with_frames(tags: &[(&str, &str)]) -> Outcome<Vec<u8>> {
    let old = tale("mp3")?;
    let head = old.get(6..10).ok_or("a tag")?;
    let sound = head.iter().fold(0, |size, byte| size << 7 | usize::from(*byte)) + 10;
    let mut frames = Vec::new();
    for (name, value) in tags {
        let own = name.len() == 4 && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        let (name, body) = if own {
            (*name, format!("\u{3}{value}"))
        } else {
            ("TXXX", format!("\u{3}{name}\0{value}"))
        };
        frames.extend_from_slice(name.as_bytes());
        frames.extend_from_slice(&seven_bits(body.len())?);
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(body.as_bytes());
    }
    let mut file = b"ID3\x04\0\0".to_vec();
    file.extend_from_slice(&seven_bits(frames.len())?);
    file.extend(frames);
    file.extend_from_slice(old.get(sound..).ok_or("sound")?);
    Ok(file)
}

fn boxed(name: [u8; 4], body: &[u8]) -> Outcome<Vec<u8>> {
    let mut made = u32::try_from(body.len() + 8)?.to_be_bytes().to_vec();
    made.extend_from_slice(&name);
    made.extend_from_slice(body);
    Ok(made)
}

fn data(kind: u8, value: &[u8]) -> Outcome<Vec<u8>> {
    boxed(*b"data", &[&[0, 0, 0, kind, 0, 0, 0, 0], value].concat())
}

fn freeform(name: &str, value: &str) -> Outcome<Vec<u8>> {
    let body = [
        boxed(*b"mean", b"\0\0\0\0com.apple.iTunes")?,
        boxed(*b"name", &[b"\0\0\0\0", name.as_bytes()].concat())?,
        data(1, value.as_bytes())?,
    ];
    boxed(*b"----", &body.concat())
}

fn with_boxes(items: &[Vec<u8>]) -> Outcome<Vec<u8>> {
    let mut file = tale("m4b")?;
    let at = file.windows(4).rposition(|name| name == b"moov").ok_or("an index")? - 4;
    let index = file.split_off(at);
    let mut handler = vec![0; 8];
    handler.extend_from_slice(b"mdirappl");
    handler.extend_from_slice(&[0; 9]);
    let mut meta = vec![0; 4];
    meta.extend(boxed(*b"hdlr", &handler)?);
    meta.extend(boxed(*b"ilst", &items.concat())?);
    let told = boxed(*b"udta", &boxed(*b"meta", &meta)?)?;
    let mut inside = index.get(8..).ok_or("an index")?;
    let mut kept = Vec::new();
    while let Some((size, _)) = inside.split_first_chunk() {
        let size = usize::try_from(u32::from_be_bytes(*size))?;
        let (one, rest) = inside.split_at_checked(size).ok_or("a box")?;
        if one.get(4..8) != Some(b"udta".as_slice()) {
            kept.extend_from_slice(one);
        }
        inside = rest;
    }
    kept.extend(told);
    file.extend(boxed(*b"moov", &kept)?);
    Ok(file)
}

fn told(folder: &Path, files: Vec<(&str, Vec<u8>)>) -> Outcome<Vec<(Option<String>, Option<f64>)>> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for (at, (suffix, bytes)) in files.into_iter().enumerate() {
        let path = folder.join(format!("{at}.{suffix}"));
        fs::write(&path, bytes)?;
        paths.push(path);
    }
    let read = recordings(&helper(), paths)?.into_iter();
    let told = read.map(|book| book.map(|book| (book.series, book.series_number)));
    Ok(told.collect::<Option<_>>().ok_or("readable tales")?)
}

#[test]
fn the_number_in_a_series_is_read_where_audiobook_tools_write_it() -> Outcome<()> {
    let folder = tempfile::tempdir()?;
    let files = CASES.iter().map(|(_, tags, _)| Ok(("mp3", with_frames(tags)?)));
    let read = told(folder.path(), files.collect::<Outcome<_>>()?)?;
    for ((name, _, number), (_, found)) in CASES.iter().zip(read) {
        assert_eq!(found, *number, "{name}");
    }
    Ok(())
}

#[test]
fn an_m4b_tells_its_number_as_a_movement_or_in_a_field_of_its_own() -> Outcome<()> {
    let folder = tempfile::tempdir()?;
    let named = boxed(*b"\xa9mvn", &data(1, b"Perch")?)?;
    let movement = boxed(*b"\xa9mvi", &data(21, &[0, 3])?)?;
    let own = [freeform("SERIES", "Perch")?, freeform("SERIES-PART", "1.5")?];
    let files = vec![
        ("m4b", with_boxes(&[named.clone(), movement])?),
        ("m4b", with_boxes(&own)?),
        ("m4b", with_boxes(&[named])?),
    ];
    let perch = || Some("Perch".to_owned());
    let expected = [(perch(), Some(3.0)), (perch(), Some(1.5)), (perch(), None)];
    assert_eq!(told(folder.path(), files)?, expected);
    Ok(())
}
