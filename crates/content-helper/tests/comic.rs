use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use wordperch_content::comic::{self, ComicError};
use wordperch_content::helper::{Helper, HelperError, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn helper(limits: Limits) -> Helper {
    Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), limits)
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn comic_vectors() -> Outcome<Vec<(String, Value)>> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, out)?;
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut paths = Vec::new();
    walk(&fixtures().join("formats/books"), &mut paths)?;
    paths.sort();
    let mut vectors = Vec::new();
    for p in paths {
        let vector: Value = serde_json::from_slice(&fs::read(&p)?)?;
        if vector.get("comic").is_some_and(Value::is_string) {
            vectors.push((p.display().to_string(), vector));
        }
    }
    Ok(vectors)
}

fn input(book: &Value) -> Outcome<PathBuf> {
    let input = book["input"].as_str().ok_or("a vector names its input")?;
    Ok(match input.strip_prefix("corpus/") {
        Some(_) => fixtures().join("formats").join(input),
        None => fixtures().join(input),
    })
}

fn answer(path: &Path) -> Outcome<Value> {
    let helper = helper(Limits::default());
    let extracted = tempfile::tempdir()?;
    let mut answer = serde_json::Map::new();
    match comic::read(&helper, path, Some(extracted.path())) {
        Err(error) => {
            answer.insert("error".into(), error.code().into());
        }
        Ok(book) => {
            answer.insert("layout".into(), book.layout_json().into());
            answer.insert("metadata".into(), book.metadata().to_json().into());
            let drawn: Vec<Value> = (0..book.pages.len())
                .map(|page| {
                    let out = extracted.path().join(format!("drawn-{page}.jpg"));
                    match comic::render(&helper, path, page, 480, Some(extracted.path()), out) {
                        Ok(drawn) => format!("{}x{}", drawn.width, drawn.height).into(),
                        Err(error) => error.code().into(),
                    }
                })
                .collect();
            answer.insert("drawn".into(), drawn.into());
        }
    }
    Ok(Value::Object(answer))
}

const DRAWN_WHERE_THE_VECTORS_FAIL: [&str; 9] = [
    "images.cbz/jpeg-progressive.jpg",
    "images.cbz/png-cut.png",
    "images.cbz/png-interlaced.png",
    "images.cbz/tiff-big-endian.png",
    "images.cbz/webp-extended.webp",
    "images.cbz/webp-icc-missing.webp",
    "images.cbz/webp-lossy-cut.webp",
    "images.cbz/webp-lossy-scaled.webp",
    "images.cbz/webp-lossy.webp",
];

fn drawn_as_expected(book: &Value, pages: &[String]) -> Outcome<Value> {
    let comic = input(book)?
        .file_name()
        .ok_or("a comic has a name")?
        .to_string_lossy()
        .into_owned();
    let layout: Value = serde_json::from_str(book["layout"].as_str().ok_or("a vector has a layout")?)?;
    let drawn = book["drawn"]
        .as_array()
        .ok_or("a vector lists its drawn pages")?
        .iter()
        .enumerate()
        .map(|(i, recorded)| -> Outcome<Value> {
            let name = pages.get(i).ok_or("every drawn page is a page")?;
            if !DRAWN_WHERE_THE_VECTORS_FAIL.contains(&format!("{comic}/{name}").as_str()) {
                return Ok(recorded.clone());
            }
            assert_eq!(recorded, "invalid_comic", "{comic} page {i} is recorded as drawn now");
            let page = layout
                .get("pages")
                .and_then(|pages| pages.get(i))
                .ok_or("every drawn page is laid out")?;
            let side = |key: &str| page[key].as_str().map_or_else(|| page[key].to_string(), str::to_owned);
            let pixels = |key: &str| side(key).trim_end_matches(".0").parse::<i32>();
            let (w, h) = comic::drawn_size(pixels("width")?, pixels("height")?, 480)?;
            Ok(Value::from(format!("{w}x{h}")))
        });
    drawn.collect::<Outcome<Vec<Value>>>().map(Value::Array)
}

#[test]
fn every_comic_reads_and_draws_as_its_vector_says() {
    let vectors = comic_vectors().unwrap();
    assert!(
        vectors.len() >= 24,
        "expected every comic vector, found {}",
        vectors.len()
    );
    let mut differences = Vec::new();
    for (name, book) in &vectors {
        let mut expected: serde_json::Map<String, Value> = ["error", "layout", "metadata", "drawn"]
            .into_iter()
            .filter_map(|k| book.get(k).filter(|v| !v.is_null()).map(|v| (k.to_owned(), v.clone())))
            .collect();
        if book["drawn"].is_array() {
            let read =
                comic::read(&helper(Limits::default()), &input(book).unwrap(), None).expect("a comic the vectors read");
            let pages: Vec<String> = read.pages.into_iter().map(|p| p.name).collect();
            expected.insert("drawn".into(), drawn_as_expected(book, &pages).unwrap());
        }
        let got = answer(&input(book).unwrap()).unwrap();
        if got != Value::Object(expected.clone()) {
            differences.push(format!(
                "{name}:\n  got      {got}\n  expected {}",
                Value::Object(expected)
            ));
        }
    }
    assert!(
        differences.is_empty(),
        "{} comics differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn rar4(files: &[(&str, &[u8], u32)]) -> Outcome<Vec<u8>> {
    fn block(kind: u8, flags: u16, body: &[u8], data: &[u8]) -> Outcome<Vec<u8>> {
        let mut head = vec![kind];
        head.extend(flags.to_le_bytes());
        head.extend(u16::try_from(7 + body.len())?.to_le_bytes());
        head.extend(body);
        let mut out = u16::try_from(crc32(&head) & 0xFFFF)?.to_le_bytes().to_vec();
        out.extend(head);
        out.extend(data);
        Ok(out)
    }
    let mut out = b"Rar!\x1a\x07\x00".to_vec();
    out.extend(block(0x73, 0, &[0; 6], &[])?);
    for (name, data, unpacked) in files {
        let mut body = Vec::new();
        body.extend(u32::try_from(data.len())?.to_le_bytes());
        body.extend(unpacked.to_le_bytes());
        body.push(0);
        body.extend(crc32(data).to_le_bytes());
        body.extend(0x0021_0000u32.to_le_bytes());
        body.extend([20, 0x30]);
        body.extend(u16::try_from(name.len())?.to_le_bytes());
        body.extend(0x20u32.to_le_bytes());
        body.extend(name.as_bytes());
        out.extend(block(0x74, 0x8000, &body, data)?);
    }
    out.extend(block(0x7B, 0x4000, &[], &[])?);
    Ok(out)
}

fn refusal(path: &Path, limits: Limits) -> String {
    match comic::read(&helper(limits), path, None) {
        Err(ComicError::Refused(code)) => code,
        other => format!("expected a refusal, got {other:?}"),
    }
}

fn written(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let path = dir.join(name);
    fs::write(&path, bytes)?;
    Ok(path)
}

#[test]
fn a_cbr_page_over_64_mib_is_over_the_limit_before_it_is_unpacked() {
    let dir = tempfile::tempdir().unwrap();
    let path = written(dir.path(), "huge.cbr", &rar4(&[("huge.png", b"", 65 << 20)]).unwrap()).unwrap();
    assert_eq!(refusal(&path, Limits::default()), "comic_page_limit");
}

#[test]
fn a_damaged_cbr_is_invalid() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = rar4(&[("a.png", b"\x89PNG\r\n\x1a\nnot really", 18)]).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0xFF;
    let path = written(dir.path(), "damaged.cbr", &bytes).unwrap();
    assert_eq!(refusal(&path, Limits::default()), "invalid_comic");
    let path = written(
        dir.path(),
        "garbage.cbr",
        b"Rar!\x1a\x07\x00 and then nothing like a RAR at all",
    )
    .unwrap();
    assert_eq!(refusal(&path, Limits::default()), "invalid_comic");
}

#[test]
fn an_encrypted_cbr_is_unsupported() {
    for name in ["encrypted-entry.cbr", "encrypted-headers.cbr", "rar5.cbr"] {
        let path = fixtures().join("formats/corpus/comics").join(name);
        assert_eq!(refusal(&path, Limits::default()), "unsupported_comic_archive", "{name}");
    }
}

#[test]
fn a_cbr_past_its_time_is_stopped() {
    let limits = Limits {
        timeout: Duration::from_millis(1),
        ..Limits::default()
    };
    let path = fixtures().join("comics/lantern-alley-1.cbr");
    match comic::read(&helper(limits), &path, None) {
        Err(ComicError::Helper(HelperError::TimedOut(_))) => {}
        other => panic!("expected a timeout, got {other:?}"),
    }
}

#[test]
fn a_cbr_too_big_for_the_memory_limit_gives_no_comic() {
    let dir = tempfile::tempdir().unwrap();
    let page = vec![0u8; 48 << 20];
    let path = written(dir.path(), "big.cbr", &rar4(&[("big.png", &page, 48 << 20)]).unwrap()).unwrap();
    let limits = Limits {
        memory_bytes: 40 << 20,
        ..Limits::default()
    };
    match comic::read(&helper(limits), &path, None) {
        Err(error) => assert_eq!(error.code(), "invalid_comic"),
        Ok(book) => panic!("expected no comic, got {book:?}"),
    }
}
