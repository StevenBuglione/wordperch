//! `wordperch-content` against what the Kotlin server answers on JDK 17: `tests/fixtures/formats/*.json`, written by
//! the server's `FormatVectorsTest`. Every value must come out exactly as Kotlin's. The format slices add their
//! checks of `books/*.json` and `fonts.json` here as they port each format; the reading blocks are checked already.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::print_stderr
)]

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_content::blocks::{hex, reading_blocks};
use wordperch_content::epub::{self, ChapterMarkup};
use wordperch_content::fonts;
use wordperch_content::java::chars::{compare_to_ignore_case, hex_digit, is_digit_unit, to_lower, to_upper};
use wordperch_content::java::collections::hash_map_order;
use wordperch_content::java::float::{double_to_string, float_to_string};
use wordperch_content::java::text::{collapse_whitespace, decode_utf8, is_regex_space, is_regex_z_or_space};
use wordperch_content::java::uri::{Uri, url_decode};
use wordperch_content::order::{natural_order, sort_pages};
use wordperch_content::zip::ZipFile;

#[path = "vectors/comic.rs"]
mod comic;
#[path = "vectors/ebooks.rs"]
mod ebooks;
#[path = "vectors/pdf.rs"]
mod pdf;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/formats")
}

fn fixture(name: &str) -> Value {
    let path = root().join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}"))
}

fn opt_str(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

/// splitmix64, as `JavaRuleVectors.SplitMix` enumerates it.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> usize {
        ((self.next() >> 1) % n) as usize
    }
}

/// The SHA-256 of every line followed by a newline, as `JavaRuleVectors.digest` writes it.
fn digest(lines: impl Iterator<Item = String>) -> (usize, String) {
    let mut sha = Sha256::new();
    let mut count = 0;
    for line in lines {
        sha.update(line.as_bytes());
        sha.update(b"\n");
        count += 1;
    }
    (count, hex(&sha.finalize()))
}

fn check_sweep(sweep: &Value, lines: impl Iterator<Item = String>) {
    let (count, sha) = digest(lines);
    let name = str_of(&sweep["name"]);
    assert_eq!(count as u64, sweep["count"].as_u64().unwrap(), "{name}");
    assert_eq!(
        sha,
        str_of(&sweep["sha256"]),
        "{name}: the Rust output differs from JDK 17's"
    );
}

fn random_floats(seed: u64, count: usize) -> impl Iterator<Item = f32> {
    let mut random = SplitMix(seed);
    std::iter::from_fn(move || {
        loop {
            let value = f32::from_bits(random.next() as u32);
            if !value.is_nan() {
                return Some(value);
            }
        }
    })
    .take(count)
}

fn random_doubles(seed: u64, count: usize) -> impl Iterator<Item = f64> {
    let mut random = SplitMix(seed);
    std::iter::from_fn(move || {
        loop {
            let value = f64::from_bits(random.next());
            if !value.is_nan() {
                return Some(value);
            }
        }
    })
    .take(count)
}

#[test]
fn floats_and_doubles_print_as_jdk_17_prints_them() {
    let vectors = fixture("java-float.json");
    for case in vectors["floats"].as_array().unwrap() {
        let value = f32::from_bits(case[0].as_u64().unwrap() as u32);
        assert_eq!(float_to_string(value), str_of(&case[1]), "bits {}", case[0]);
    }
    for case in vectors["doubles"].as_array().unwrap() {
        let value = f64::from_bits(str_of(&case[0]).parse().unwrap());
        assert_eq!(double_to_string(value), str_of(&case[1]), "bits {}", case[0]);
    }
    let sweeps = vectors["sweeps"].as_array().unwrap();
    check_sweep(&sweeps[0], (0..=10_000).map(|k| float_to_string(k as f32 / 10000.0)));
    check_sweep(&sweeps[1], (0..=1_440_000).map(|n| float_to_string(n as f32 / 100.0)));
    check_sweep(&sweeps[2], (0..=100_000).map(|n| float_to_string(n as f32)));
    check_sweep(&sweeps[3], random_floats(3, 300_000).map(float_to_string));
    check_sweep(
        &sweeps[4],
        (0..=100_000).map(|n| double_to_string(f64::from(n) / 1000.0)),
    );
    check_sweep(&sweeps[5], random_doubles(4, 200_000).map(double_to_string));
}

const UTF8_PALETTE: [u8; 28] = [
    0x00, 0x41, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC0, 0xC1, 0xC2, 0xC3, 0xDF, 0xE0, 0xE1, 0xE3, 0xED, 0xEE,
    0xEF, 0xF0, 0xF1, 0xF3, 0xF4, 0xF5, 0xF8, 0xFE, 0xFF,
];

fn random_bytes(random: &mut SplitMix) -> Vec<u8> {
    let len = 1 + random.below(10);
    (0..len)
        .map(|_| {
            if random.below(5) == 0 {
                random.below(256) as u8
            } else {
                UTF8_PALETTE[random.below(28)]
            }
        })
        .collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn utf8_decodes_with_the_jdks_replacements() {
    let vectors = fixture("java-text.json");
    for case in vectors["utf8"].as_array().unwrap() {
        let bytes = unhex(str_of(&case["hex"]));
        assert_eq!(decode_utf8(&bytes), str_of(&case["string"]), "{}", case["hex"]);
        assert_eq!(decode_utf8(&bytes), str_of(&case["decoder"]), "{}", case["hex"]);
        assert_eq!(
            std::str::from_utf8(&bytes).is_ok(),
            case["strict"].as_bool().unwrap(),
            "{}",
            case["hex"]
        );
    }
    for sweep in vectors["sweeps"].as_array().unwrap() {
        let mut random = SplitMix(6);
        check_sweep(sweep, (0..200_000).map(|_| decode_utf8(&random_bytes(&mut random))));
    }
}

fn ranges(value: &Value) -> BTreeSet<u32> {
    value
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r[0].as_u64().unwrap() as u32..=r[1].as_u64().unwrap() as u32)
        .collect()
}

fn every_code_point(name: &str, expected: &BTreeSet<u32>, test: impl Fn(u32) -> bool) {
    let wrong: Vec<String> = (0..=0x10_FFFF)
        .filter(|&cp| test(cp) != expected.contains(&cp))
        .map(|cp| format!("U+{cp:04X}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{name} differs from JDK 17 at {} code points: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
}

#[test]
fn character_classes_are_unicode_13s() {
    let vectors = fixture("java-text.json");
    let char_test = |f: fn(char) -> bool| move |cp: u32| char::from_u32(cp).is_some_and(f);
    every_code_point("\\s", &ranges(&vectors["javaRegexSpace"]), char_test(is_regex_space));
    every_code_point(
        "[\\p{Z}\\s]",
        &ranges(&vectors["javaRegexZOrSpace"]),
        char_test(is_regex_z_or_space),
    );
    every_code_point(
        "Char.isWhitespace",
        &ranges(&vectors["kotlinIsWhitespace"]),
        char_test(wordperch_domain::kotlin::is_whitespace),
    );
    every_code_point("Char.isDigit", &ranges(&vectors["kotlinIsDigit"]), |cp| {
        cp <= 0xFFFF && is_digit_unit(cp as u16)
    });
    let mut digits = std::collections::BTreeMap::new();
    for run in vectors["javaHexDigit"].as_array().unwrap() {
        let (first, last, value) = (
            run[0].as_u64().unwrap() as u32,
            run[1].as_u64().unwrap() as u32,
            run[2].as_u64().unwrap() as u32,
        );
        for cp in first..=last {
            digits.insert(cp, value + cp - first);
        }
    }
    let wrong: Vec<u32> = (0..=0x10_FFFF)
        .filter(|cp| hex_digit(*cp) != digits.get(cp).copied())
        .collect();
    assert!(wrong.is_empty(), "Character.digit(cp, 16) differs at {wrong:X?}");
    let mut case = std::collections::BTreeMap::new();
    for row in vectors["javaCase"].as_array().unwrap() {
        case.insert(
            row[0].as_u64().unwrap() as u32,
            (row[1].as_u64().unwrap() as u32, row[2].as_u64().unwrap() as u32),
        );
    }
    let wrong: Vec<String> = (0..=0x10_FFFF)
        .filter(|cp| (to_upper(*cp), to_lower(*cp)) != case.get(cp).copied().unwrap_or((*cp, *cp)))
        .map(|cp| {
            format!(
                "({cp:#X}, {:#X}, {:#X})",
                case.get(&cp).map_or(cp, |c| c.0),
                case.get(&cp).map_or(cp, |c| c.1)
            )
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "case mapping differs at {} code points: {}",
        wrong.len(),
        wrong.join(", ")
    );
    for row in vectors["collapse"].as_array().unwrap() {
        assert_eq!(collapse_whitespace(str_of(&row[0])), str_of(&row[1]), "{:?}", row[0]);
    }
}

#[test]
fn uris_parse_as_java_net_uri_does() {
    let vectors = fixture("java-uri.json");
    for case in vectors["uri"].as_array().unwrap() {
        let (input, expected) = (str_of(&case[0]), &case[1]);
        match Uri::parse(input) {
            Err(e) => assert_eq!(
                expected["error"],
                Value::Bool(true),
                "{input:?} refused ({e}) but Java parses it: {expected}"
            ),
            Ok(uri) => {
                assert!(
                    expected.get("error").is_none(),
                    "{input:?} parsed as {uri:?} but Java refuses it"
                );
                assert_eq!(uri.scheme, opt_str(&expected["scheme"]), "{input:?} scheme");
                assert_eq!(
                    uri.raw_authority,
                    opt_str(&expected["authority"]),
                    "{input:?} authority"
                );
                assert_eq!(uri.path(), opt_str(&expected["path"]), "{input:?} path");
                assert_eq!(uri.raw_query, opt_str(&expected["query"]), "{input:?} query");
                assert_eq!(uri.raw_fragment, opt_str(&expected["fragment"]), "{input:?} fragment");
            }
        }
    }
    for case in vectors["urlDecoder"].as_array().unwrap() {
        let (input, expected) = (str_of(&case[0]), &case[1]);
        match url_decode(input) {
            Ok(value) => assert_eq!(Some(value.as_str()), expected["value"].as_str(), "{input:?}"),
            Err(e) => assert!(
                expected.get("error").is_some(),
                "{input:?} refused ({e}) but Java decodes it: {expected}"
            ),
        }
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn comic_pages_sort_in_kotlins_natural_order() {
    let vectors = fixture("java-natural-order.json");
    for case in vectors["ignoreCase"].as_array().unwrap() {
        let (a, b) = (str_of(&case[0]), str_of(&case[1]));
        let expected = case[2].as_i64().unwrap();
        assert_eq!(
            i64::from(compare_to_ignore_case(&units(a), &units(b))).signum(),
            expected.signum(),
            "{a:?} vs {b:?}"
        );
    }
    for case in vectors["compare"].as_array().unwrap() {
        let (a, b) = (str_of(&case[0]), str_of(&case[1]));
        let expected = case[2].as_i64().unwrap().cmp(&0);
        assert_eq!(natural_order(a, b), expected, "{a:?} vs {b:?}");
    }
    let mut refused = 0;
    for case in vectors["sorted"]
        .as_array()
        .unwrap()
        .iter()
        .chain(vectors["sortedLarge"].as_array().unwrap())
    {
        let names: Vec<&str> = case[0].as_array().unwrap().iter().map(str_of).collect();
        match (sort_pages(&names), case[1].as_array()) {
            (Ok(order), Some(expected)) => {
                let sorted: Vec<&str> = order.iter().map(|&i| names[i]).collect();
                assert_eq!(sorted, expected.iter().map(str_of).collect::<Vec<_>>());
            }
            (Err(e), None) => {
                assert_eq!(format!("error: {e}"), str_of(&case[1]));
                refused += 1;
            }
            (result, _) => panic!("{names:?}: {result:?}, but Kotlin gives {}", case[1]),
        }
    }
    eprintln!("{refused} lists Kotlin's sort refused");
    for case in vectors["hashOrder"].as_array().unwrap() {
        let names: Vec<&str> = case[0].as_array().unwrap().iter().map(str_of).collect();
        let expected: Vec<usize> = case[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_u64().unwrap() as usize)
            .collect();
        assert_eq!(hash_map_order(&names), expected, "{names:?}");
    }
    assert_eq!(natural_order("page2", "page10"), Ordering::Less);
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// JDK 17.0.21 refuses an END header that counts more entries than the directory holds; 17.0.20, which both shipped
/// Kotlin servers run, opens the archive and lists what is there. `zip.json` leaves it out because the two disagree,
/// so this pins the 17.0.20 answer.
#[test]
fn an_end_header_that_counts_too_many_entries_opens_as_on_jdk_17_0_20() {
    let zip = ZipFile::open(&root().join("corpus/zip/count-high.zip")).expect("17.0.20 opens it");
    let names: Vec<&str> = zip.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["a.txt"]);
    let entry = zip.entry("a.txt").expect("a.txt");
    assert_eq!(zip.read(&entry, 1 << 20).expect("readable"), b"1");
}

#[test]
fn archives_read_as_java_util_zip_reads_them() {
    let vectors = fixture("zip.json");
    for (name, expected) in vectors.as_object().unwrap() {
        let opened = ZipFile::open(&root().join("corpus").join(name));
        if let Some(error) = expected.get("error") {
            assert!(opened.is_err(), "{name} opens, but Java refuses it: {error}");
            continue;
        }
        let zip = opened.unwrap_or_else(|e| panic!("{name} refused ({e}), but Java opens it"));
        let entries: Vec<Value> = zip
            .entries()
            .iter()
            .map(|e| {
                serde_json::json!({"name": e.name, "size": e.size, "compressedSize": e.compressed_size,
                    "method": e.method, "directory": e.is_directory()})
            })
            .collect();
        assert_eq!(&Value::Array(entries), &expected["entries"], "{name} entries");
        for lookup in expected["lookups"].as_array().unwrap() {
            let (wanted, found) = (str_of(&lookup[0]), &lookup[1]);
            let entry = zip.entry(wanted);
            let Some(entry) = entry else {
                assert!(found.is_null(), "{name}: {wanted:?} not found, but Java finds {found}");
                continue;
            };
            assert_eq!(entry.name, str_of(&found["name"]), "{name}: {wanted:?}");
            assert_eq!(entry.size, found["size"].as_u64().unwrap(), "{name}: {wanted:?} size");
            match zip.read(&entry, 1 << 20) {
                Ok(bytes) => {
                    assert!(
                        found.get("readError").is_none(),
                        "{name}: {wanted:?} reads, but Java fails: {found}"
                    );
                    assert_eq!(
                        bytes.len() as u64,
                        found["length"].as_u64().unwrap(),
                        "{name}: {wanted:?} length"
                    );
                    assert_eq!(sha256_hex(&bytes), str_of(&found["sha256"]), "{name}: {wanted:?} bytes");
                }
                Err(e) => assert!(
                    found.get("readError").is_some(),
                    "{name}: {wanted:?} fails ({e}), but Java reads it"
                ),
            }
        }
    }
}

fn book_vectors() -> Vec<(String, Value)> {
    let mut found = Vec::new();
    let mut pending = vec![root().join("books")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push((
                    path.display().to_string(),
                    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap(),
                ));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(found.len() > 20, "expected a vector for every fixture book");
    found
}

#[test]
fn every_books_blocks_are_cut_as_kotlin_cuts_them() {
    for (name, book) in book_vectors() {
        let Some(resources) = book["resources"].as_array() else {
            continue;
        };
        let pairs: Vec<(&str, &str)> = resources
            .iter()
            .map(|r| (str_of(&r["href"]), str_of(&r["text"])))
            .collect();
        for (r, (_, text)) in resources.iter().zip(&pairs) {
            assert_eq!(
                text.encode_utf16().count() as u64,
                r["utf16Length"].as_u64().unwrap(),
                "{name}"
            );
            assert_eq!(sha256_hex(text.as_bytes()), str_of(&r["textSha256"]), "{name}");
        }
        let blocks: Vec<Value> = reading_blocks(pairs)
            .into_iter()
            .map(|b| {
                serde_json::json!({"id": b.id, "href": b.href, "spineIndex": b.spine_index, "start": b.start,
                    "end": b.end, "sha256": b.sha256})
            })
            .collect();
        assert_eq!(&Value::Array(blocks), &book["blocks"], "{name}");
    }
}

#[test]
fn fonts_are_checked_and_normalised_as_kotlin_does() {
    let vectors = fixture("fonts.json");
    let mut checked = 0;
    for v in vectors["fonts"].as_array().unwrap() {
        let input = str_of(&v["input"]);
        // Fixture fonts are named from tests/fixtures, the synthetic corpus from tests/fixtures/formats.
        let path = if input.starts_with("corpus/") {
            root().join(input)
        } else {
            root().join("..").join(input)
        };
        let mut bytes = fs::read(path).unwrap();
        for d in v["damage"].as_array().unwrap() {
            let (at, value) = (d[0].as_i64().unwrap(), d[1].as_u64().unwrap());
            match usize::try_from(at) {
                Ok(at) => bytes[at] = value as u8,
                Err(_) => bytes.truncate(value as usize),
            }
        }
        let label = format!("{input} {}", v["damage"]);
        let got = match fonts::check(&bytes) {
            Ok(f) => serde_json::json!({"font": {"format": f.format, "family": f.family, "style": f.style,
                "glyphs": f.glyphs, "variable": f.variable, "weight": f.weight, "italic": f.italic,
                "scripts": f.scripts, "sfntLength": f.sfnt.len(), "sfntSha256": sha256_hex(&f.sfnt)}}),
            Err(refusal) => serde_json::json!({"refused": refusal.code()}),
        };
        let expected = v.get("font").map_or_else(
            || serde_json::json!({"refused": v["refused"]}),
            |f| serde_json::json!({ "font": f }),
        );
        assert_eq!(got, expected, "{label}");
        checked += 1;
    }
    assert!(checked >= 120, "only {checked} font vectors");
}

/// Where a book vector's input is: `tests/fixtures/<input>`, or below `formats/` for the corpus.
fn book_input(book: &Value) -> PathBuf {
    let input = str_of(&book["input"]);
    match input.strip_prefix("corpus/") {
        Some(_) => root().join(input),
        None => root().join("..").join(input),
    }
}

/// What `wordperch_content::epub` answers for one book (read from `path`), in the vector's shape.
fn epub_answer(book: &Value, path: &Path) -> Value {
    let mut answer = serde_json::Map::new();
    match epub::extract(path) {
        Err(failure) => {
            answer.insert("error".into(), failure.code().into());
        }
        Ok(publication) => {
            let resources: Vec<Value> = publication
                .resources
                .iter()
                .map(|r| {
                    serde_json::json!({"href": r.href, "text": r.text, "utf16Length": r.utf16_length,
                        "textSha256": r.text_sha256})
                })
                .collect();
            let blocks: Vec<Value> = reading_blocks(publication.texts())
                .into_iter()
                .map(|b| {
                    serde_json::json!({"id": b.id, "href": b.href, "spineIndex": b.spine_index, "start": b.start,
                        "end": b.end, "sha256": b.sha256})
                })
                .collect();
            answer.insert("textVersion".into(), epub::TEXT_VERSION.into());
            answer.insert("resources".into(), resources.into());
            answer.insert("blocks".into(), blocks.into());
            answer.insert("metadata".into(), publication.metadata.to_json().into());
            let mut markup = serde_json::Map::new();
            for href in book["markup"].as_object().into_iter().flat_map(|m| m.keys()) {
                let marks = epub::markup(path, href);
                markup.insert(href.clone(), ChapterMarkup { href, marks: &marks }.to_json().into());
            }
            answer.insert("markup".into(), markup.into());
            let mut images = serde_json::Map::new();
            for entry in book["images"].as_object().into_iter().flat_map(|m| m.keys()) {
                let image = epub::image(path, entry).map_or(Value::Null, |(bytes, kind)| {
                    serde_json::json!({"type": kind, "length": bytes.len(), "sha256": sha256_hex(&bytes)})
                });
                images.insert(entry.clone(), image);
            }
            answer.insert("images".into(), images.into());
        }
    }
    Value::Object(answer)
}

/// Where two JSON values first differ, briefly.
fn first_difference(path: &str, rust: &Value, kotlin: &Value) -> Option<String> {
    match (rust, kotlin) {
        (Value::Object(a), Value::Object(b)) => b
            .keys()
            .chain(a.keys())
            .find_map(|k| first_difference(&format!("{path}.{k}"), a.get(k).unwrap_or(&Value::Null), &b[k])),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let all: Vec<String> = a
                .iter()
                .zip(b)
                .enumerate()
                .filter_map(|(i, (x, y))| first_difference(&format!("{path}[{i}]"), x, y))
                .take(10)
                .collect();
            (!all.is_empty()).then(|| all.join("\n"))
        }
        (Value::String(a), Value::String(b)) if a != b => {
            let at = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
            let around = |s: &str| s.chars().skip(at.saturating_sub(30)).take(80).collect::<String>();
            Some(format!(
                "{path} at char {at}:\n  rust:   {:?}\n  kotlin: {:?}",
                around(a),
                around(b)
            ))
        }
        _ if rust != kotlin => {
            let short = |v: &Value| v.to_string().chars().take(300).collect::<String>();
            Some(format!(
                "{path}:\n  rust:   {}\n  kotlin: {}",
                short(rust),
                short(kotlin)
            ))
        }
        _ => None,
    }
}

/// The EPUBs the Rust port reads differently from Kotlin, on purpose, and where the first difference is: the
/// residual classes of `docs/v2.0/platform/rust-server.md` (Book formats, EPUB).
const RESIDUALS: &[(&str, &str)] = &[
    ("residual-depth.epub.json", ".resources[0].text"),
    ("residual-mixed-breaks.epub.json", ".markup.c.xhtml"),
    ("residual-opf-big5-hkscs.epub.json", ".textVersion"),
];

#[test]
fn every_epub_reads_as_kotlin_reads_it() {
    let mut checked = 0;
    let mut differences = Vec::new();
    for (name, book) in book_vectors() {
        // EPUBs read as they are: no PDF, comic or other ebook format, and past format sniffing.
        if book["pdf"] != Value::Bool(false) || !book["comic"].is_null() || book.get("ebook") != Some(&Value::Null) {
            continue;
        }
        let answer = epub_answer(&book, &book_input(&book));
        let mut kotlin = serde_json::Map::new();
        for key in [
            "error",
            "textVersion",
            "resources",
            "blocks",
            "metadata",
            "markup",
            "images",
        ] {
            if let Some(value) = book.get(key).filter(|v| !v.is_null()) {
                kotlin.insert(key.into(), value.clone());
            }
        }
        let short = name.rsplit("books/").next().unwrap_or_default();
        let difference = first_difference("", &answer, &Value::Object(kotlin));
        let expected = RESIDUALS
            .iter()
            .find(|(file, _)| short.ends_with(file))
            .map(|(_, at)| *at);
        match (difference, expected) {
            (None, None) => {}
            (Some(difference), Some(at)) if difference.starts_with(at) => {}
            (Some(difference), _) => differences.push(format!("{short}: {difference}")),
            (None, Some(at)) => differences.push(format!("{short}: reads as Kotlin reads it, not differing at {at}")),
        }
        checked += 1;
    }
    assert!(
        differences.is_empty(),
        "{} of {checked} EPUBs differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert!(checked >= 19, "expected every EPUB vector, checked {checked}");
}
