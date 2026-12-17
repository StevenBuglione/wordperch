//! `wp-comic-1` (#266): every comic Kotlin read, as `wordperch_content::comic` reads it, and the size `ImageIO` reads
//! from every picture's header (`formats/images.json`). CBR comics and the drawn pages need the helper and are
//! checked by its tests.

use std::fs;

use serde_json::{Value, json};
use wordperch_content::blocks::reading_blocks;
use wordperch_content::comic::{self, ComicBook, Kind};
use wordperch_content::zip::ZipFile;

use super::{book_input, book_vectors, first_difference, fixture, root, sha256_hex, str_of};

/// A picture's bytes: a loose corpus file (`corpus/images/x`), or an entry of a ZIP comic (`comics/x.cbz!entry`).
/// Kotlin lists each picture once by its SHA-256, so of the entries with one name this is the first whose bytes
/// were not listed yet.
fn picture(input: &str, seen: &mut std::collections::HashSet<String>) -> Vec<u8> {
    let Some((archive, entry)) = input.split_once('!') else {
        let bytes = fs::read(root().join(input)).unwrap();
        seen.insert(sha256_hex(&bytes));
        return bytes;
    };
    let path = if archive.starts_with("corpus/") {
        root().join(archive)
    } else {
        root().join("..").join(archive)
    };
    let zip = ZipFile::open(&path).unwrap();
    zip.entries()
        .iter()
        .filter(|e| e.name == entry)
        .map(|e| zip.read(e, usize::MAX).unwrap())
        .find(|bytes| !bytes.is_empty() && seen.insert(sha256_hex(bytes)))
        .unwrap()
}

#[test]
fn every_pictures_size_reads_as_imageio_reads_it() {
    let vectors = fixture("images.json");
    let mut differences = Vec::new();
    let mut checked = 0;
    let (mut seen, mut original) = (std::collections::HashSet::new(), Vec::new());
    for v in vectors["images"].as_array().unwrap() {
        let input = str_of(&v["input"]);
        if v["damage"].as_array().unwrap().is_empty() {
            original = picture(input, &mut seen);
        }
        let mut bytes = original.clone();
        for d in v["damage"].as_array().unwrap() {
            let (at, value) = (d[0].as_i64().unwrap(), d[1].as_u64().unwrap());
            match usize::try_from(at) {
                Ok(at) => bytes[at] = value as u8,
                Err(_) => bytes.truncate(value as usize),
            }
        }
        let got = comic::size::size(&bytes).map(|(w, h)| format!("{}x{}", w as i32, h as i32));
        if Value::from(got.clone()) != v["size"] {
            differences.push(format!("{input} {}: rust {got:?}, kotlin {}", v["damage"], v["size"]));
        }
        checked += 1;
    }
    assert!(
        differences.is_empty(),
        "{} of {checked} pictures differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert!(checked >= 1000, "only {checked} picture vectors");
}

/// What `wordperch_content::comic` answers for one ZIP or 7z comic, in the vector's shape.
fn comic_answer(book: &Value) -> Value {
    let path = book_input(book);
    let kind = comic::kind(&path);
    let mut answer = serde_json::Map::new();
    answer.insert("comic".into(), kind.map(Kind::name).into());
    let read = kind
        .ok_or_else(comic::ComicError::invalid)
        .and_then(|kind| comic::read_archive(comic::open(&path, kind)?.as_mut(), None));
    match read {
        Err(failure) => {
            answer.insert("error".into(), failure.code().into());
        }
        Ok(book) => answer.extend(book_fields(&book)),
    }
    Value::Object(answer)
}

/// The fields a read comic's vector has.
pub(super) fn book_fields(book: &ComicBook) -> serde_json::Map<String, Value> {
    let resources = book.resources();
    let texts = resources.iter().map(|r| (r.href.as_str(), r.text.as_str()));
    let blocks: Vec<Value> = reading_blocks(texts)
        .into_iter()
        .map(|b| {
            json!({"id": b.id, "href": b.href, "spineIndex": b.spine_index, "start": b.start, "end": b.end,
                "sha256": b.sha256})
        })
        .collect();
    let mut markup = serde_json::Map::new();
    for r in &resources {
        markup.insert(r.href.clone(), ComicBook::markup_json(&r.href).into());
    }
    markup.insert("missing.xhtml".into(), ComicBook::markup_json("missing.xhtml").into());
    let resources: Vec<Value> = resources
        .iter()
        .map(|r| json!({"href": r.href, "text": r.text, "utf16Length": 0, "textSha256": sha256_hex(b"")}))
        .collect();
    let mut fields = serde_json::Map::new();
    fields.insert("textVersion".into(), comic::TEXT_VERSION.into());
    fields.insert("resources".into(), resources.into());
    fields.insert("blocks".into(), blocks.into());
    fields.insert("metadata".into(), book.metadata().to_json().into());
    fields.insert("markup".into(), markup.into());
    fields.insert("layout".into(), book.layout_json().into());
    fields
}

/// The vector's own fields, less the drawn pages.
pub(super) fn kotlin_fields(book: &Value) -> Value {
    let mut kotlin = serde_json::Map::new();
    for key in [
        "comic",
        "error",
        "textVersion",
        "resources",
        "blocks",
        "metadata",
        "markup",
        "layout",
    ] {
        if let Some(value) = book.get(key).filter(|v| !v.is_null()) {
            kotlin.insert(key.into(), value.clone());
        }
    }
    Value::Object(kotlin)
}

#[test]
fn every_zip_and_7z_comic_reads_as_kotlin_reads_it() {
    let mut checked = 0;
    let mut differences = Vec::new();
    for (name, book) in book_vectors() {
        if !matches!(book["comic"].as_str(), Some("ZIP" | "SEVEN_ZIP")) {
            continue;
        }
        if let Some(difference) = first_difference("", &comic_answer(&book), &kotlin_fields(&book)) {
            differences.push(format!("{name}: {difference}"));
        }
        checked += 1;
    }
    assert!(
        differences.is_empty(),
        "{} of {checked} comics differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert!(
        checked >= 17,
        "expected every ZIP and 7z comic vector, checked {checked}"
    );
}

/// What `images.json` leaves out because it depends on the JDK's libjpeg (`LIBJPEG_DEPENDENT` in
/// `FormatVectorsTest`): Rust reads these as Nix's JDK 17 does, with libjpeg-turbo 3.1, as the household server's
/// Kotlin did. Recorded from that JDK.
#[test]
fn jpegs_only_libjpeg_turbo_reads_read_as_it_reads_them() {
    type Case = (&'static str, &'static [(usize, u8)], Option<(f32, f32)>);
    let cases: [Case; 9] = [
        ("jpeg-12-bit.jpg", &[], Some((24.0, 28.0))),
        ("jpeg-lossless.jpg", &[], Some((25.0, 29.0))),
        ("jpeg-cmyk.jpg", &[(3, 16), (28, 228), (56, 74), (51, 250)], None),
        ("jpeg-cmyk.jpg", &[(30, 136), (13, 47), (33, 195), (3, 80)], None),
        ("jpeg-colour.jpg", &[(31, 220), (3, 103), (8, 45)], None),
        ("jpeg-grey.jpg", &[(3, 166)], None),
        ("jpeg-icc.jpg", &[(53, 79), (27, 98), (41, 140), (12, 53)], None),
        (
            "jpeg-progressive.jpg",
            &[(38, 170), (4, 195), (45, 225), (3, 190)],
            None,
        ),
        ("jpeg-progressive.jpg", &[(3, 252), (51, 141), (46, 34)], None),
    ];
    for (name, damage, size) in cases {
        let mut bytes = fs::read(root().join("corpus/images").join(name)).unwrap();
        for &(at, value) in damage {
            bytes[at] = value;
        }
        assert_eq!(comic::size::size(&bytes), size, "{name} {damage:?}");
    }
}
