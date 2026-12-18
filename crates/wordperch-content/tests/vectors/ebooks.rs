//! KEPUB and FB2 (#266, slice 3) against their recorded vectors: format sniffing for every book, each converted EPUB
//! file for file and then read as an EPUB, and the Java rules underneath (MIME Base64, a regex `\b`, KEPUB span
//! removal, and the multi-byte charsets Xerces decodes).

use std::collections::BTreeMap;

use serde_json::Value;
use wordperch_content::ebooks::{self, Format};
use wordperch_content::java::base64::mime_decode;
use wordperch_content::java::chars::{is_letter_or_digit, is_non_spacing_mark};
use wordperch_content::xml;
use wordperch_content::zip::ZipFile;

use super::{
    SplitMix, book_input, book_vectors, check_sweep, epub_answer, every_code_point, first_difference, fixture, ranges,
    sha256_hex, str_of, unhex,
};

fn units(text: &str) -> String {
    use std::fmt::Write as _;
    text.encode_utf16().fold(String::new(), |mut out, u| {
        let _ = write!(out, "{u:04x}");
        out
    })
}

fn mime(text: &str) -> String {
    mime_decode(text).map_or_else(|_| "error".to_owned(), |b| super::hex(&b))
}

#[test]
fn mime_base64_decodes_as_the_jdk_does() {
    let vectors = fixture("java-base64.json");
    for case in vectors["cases"].as_array().unwrap() {
        assert_eq!(mime(str_of(&case[0])), str_of(&case[1]), "{:?}", case[0]);
    }
    let palette: Vec<char> = "ABCDZabyz0189+/=== \r\n\t*-_.!\u{e9}\u{ff}\u{20ac}\u{0}"
        .chars()
        .collect();
    let mut random = SplitMix(266);
    let lines = (0..100_000).map(|_| {
        let text: String = (0..random.below(15))
            .map(|_| palette[random.below(palette.len() as u64)])
            .collect();
        mime(&text)
    });
    check_sweep(&vectors["sweep"], lines.collect::<Vec<_>>().into_iter());
}

const KEPUB_TOKENS: &[&str] = &[
    "<span>",
    "<span class=\"koboSpan\" id=\"kobo.1.1\">",
    "<SPAN CLASS='KOBOSPAN'>",
    "</span>",
    "</ span >",
    "</SPAN\n>",
    "</span x>",
    "<div id=\"book-columns\">",
    "<div id='book-inner'>",
    "<DIV ID = \"BOOK-INNER\">",
    "<div class=\"note\">",
    "</div>",
    "</div >",
    "<span/>",
    "<span class=\"koboSpan\"/>",
    "<!-- c -->",
    "<!--",
    "-->",
    "<!-->",
    "<![CDATA[",
    "]]>",
    "<![CDATA[<span>]]>",
    "<p>",
    "</p>",
    "text",
    " ",
    "\n",
    "<",
    ">",
    "\u{e9}",
    "\u{301}",
    "_",
    "<spanx>",
    "<span\u{301} class='koboSpan'>",
    "<span\u{e9}>",
    "<span_>",
    "<span\t>",
    "<span class=\"xkoboSpan\">",
    "<span class=\"koboSpan_\">",
    "<span class=\"koboSpan\u{301}\">",
    "<span class=\"a\u{301}koboSpan\">",
    "<span class=\"a koboSpan b\">",
    "<span class=koboSpan>",
    "<div data-id='book-inner'>",
    "<span\tclass = 'koboSpan'>",
    "<span title=\"x\" class=\"koboSpan\">",
    "<div id=\"book-inner\" >",
    "<div id=\"book-inner-x\">",
    "<span class='kobo'Span'>",
    "<span xclass='koboSpan'>",
    "<span class=\"koboSpans\">",
    "<span class=\"\u{e9}koboSpan\">",
    "<span class=\"\u{10300}koboSpan\">",
    "<span class=\"_koboSpan\">",
    "<divider>",
    "<div>",
    "</divx>",
    "</span\t>",
    "\u{1f600}",
    "<span class=\"koboSpan\" >",
    "<span class=\"koboSpan\"",
    "<span class=\"koboSpan\" /",
];

#[test]
fn kepub_spans_come_out_as_recorded() {
    let vectors = fixture("kepub.json");
    every_code_point(
        "Character.isLetterOrDigit",
        &ranges(&vectors["javaLetterOrDigit"]),
        is_letter_or_digit,
    );
    every_code_point(
        "NON_SPACING_MARK",
        &ranges(&vectors["javaNonSpacingMark"]),
        is_non_spacing_mark,
    );
    for case in vectors["unwrap"].as_array().unwrap() {
        assert_eq!(ebooks::unwrap(str_of(&case[0])), str_of(&case[1]), "{:?}", case[0]);
    }
    let mut random = SplitMix(127);
    let lines: Vec<String> = (0..50_000)
        .map(|_| {
            let html: String = (0..=random.below(14))
                .map(|_| KEPUB_TOKENS[random.below(KEPUB_TOKENS.len() as u64)])
                .collect();
            units(&ebooks::unwrap(&html))
        })
        .collect();
    check_sweep(&vectors["sweep"], lines.into_iter());
}

const PALETTE: [u8; 50] = [
    0x00, 0x0A, 0x0E, 0x0F, 0x1B, 0x20, 0x21, 0x24, 0x28, 0x29, 0x2A, 0x2B, 0x30, 0x39, 0x3A, 0x40, 0x41, 0x42, 0x43,
    0x44, 0x47, 0x48, 0x49, 0x4A, 0x4E, 0x4F, 0x5C, 0x5F, 0x60, 0x7E, 0x7F, 0x80, 0x81, 0x8E, 0x8F, 0xA0, 0xA1, 0xA4,
    0xB0, 0xC6, 0xC8, 0xDF, 0xE0, 0xEF, 0xF0, 0xF9, 0xFC, 0xFD, 0xFE, 0xFF,
];

fn decode(charset: &str, bytes: &[u8]) -> String {
    units(&xml::java_decode(charset, bytes).unwrap_or_else(|| panic!("no decoder for {charset}")))
}

fn charset_sweep(charset: &str, name: &str) -> Vec<String> {
    match name {
        "pairs" => (0..0x1_0000u32)
            .map(|n| decode(charset, &[(n >> 8) as u8, n as u8]))
            .collect(),
        "triples" => (0..0x1_0000u32)
            .map(|n| decode(charset, &[0x8F, (n >> 8) as u8, n as u8]))
            .collect(),
        "quads" => {
            let mut lines = Vec::new();
            for b1 in 0x81..=0xFEu8 {
                for b2 in 0x30..=0x39u8 {
                    let bytes: Vec<u8> = (0x81..=0xFEu8)
                        .flat_map(|b3| (0x30..=0x39u8).flat_map(move |b4| [b1, b2, b3, b4]))
                        .collect();
                    lines.push(decode(charset, &bytes));
                }
            }
            lines
        }
        _ => {
            let mut random = SplitMix(2022);
            (0..100_000)
                .map(|_| {
                    let bytes: Vec<u8> = (0..=random.below(16))
                        .map(|_| {
                            if random.below(5) == 0 {
                                random.below(256) as u8
                            } else {
                                PALETTE[random.below(PALETTE.len() as u64)]
                            }
                        })
                        .collect();
                    decode(charset, &bytes)
                })
                .collect()
        }
    }
}

/// The Java charsets with no decoder here, which a document may still name (the JDK reads it; this server refuses it).
const UNDECODED: &[&str] = &[
    "Big5-HKSCS",
    "CESU-8",
    "ISO-2022-JP-2",
    "UTF-32",
    "UTF-32BE",
    "UTF-32LE",
    "x-Big5-HKSCS-2001",
    "x-Big5-Solaris",
    "x-euc-jp-linux",
    "x-EUC-TW",
    "x-eucJP-Open",
    "x-IBM1364",
    "x-IBM1381",
    "x-IBM1383",
    "x-IBM29626C",
    "x-IBM300",
    "x-IBM33722",
    "x-IBM834",
    "x-IBM930",
    "x-IBM933",
    "x-IBM935",
    "x-IBM937",
    "x-IBM939",
    "x-IBM942",
    "x-IBM942C",
    "x-IBM943",
    "x-IBM943C",
    "x-IBM948",
    "x-IBM949",
    "x-IBM949C",
    "x-IBM950",
    "x-IBM964",
    "x-IBM970",
    "x-ISCII91",
    "x-ISO-2022-CN-CNS",
    "x-ISO-2022-CN-GB",
    "x-JISAutoDetect",
    "x-Johab",
    "x-MS932_0213",
    "x-MS950-HKSCS",
    "x-MS950-HKSCS-XP",
    "x-mswin-936",
    "x-PCK",
    "x-SJIS_0213",
    "X-UTF-32BE-BOM",
    "X-UTF-32LE-BOM",
    "x-windows-50220",
    "x-windows-50221",
    "x-windows-949",
    "x-windows-950",
    "x-windows-iso2022jp",
];

#[test]
fn multi_byte_charsets_decode_as_java_decodes_them() {
    let vectors = fixture("java-charsets.json");
    for decoder in vectors["decoders"].as_array().unwrap() {
        let charset = str_of(&decoder["charset"]);
        for sweep in decoder["sweeps"].as_array().unwrap() {
            check_sweep(sweep, charset_sweep(charset, str_of(&sweep["name"])).into_iter());
        }
    }
}

#[test]
fn java_charset_names_and_single_byte_charsets_are_java_s() {
    let vectors = fixture("java-charsets.json");
    let mut undecoded = Vec::new();
    for names in vectors["aliases"].as_array().unwrap() {
        let canonical = str_of(&names[0]);
        for name in names.as_array().unwrap() {
            assert_eq!(xml::java_charset(str_of(name)), Some(canonical), "{name}");
        }
        if xml::java_decode(canonical, b"").is_none() {
            undecoded.push(canonical);
        }
    }
    assert_eq!(undecoded, UNDECODED);
    let all: Vec<u8> = (0..=255).collect();
    for charset in vectors["singleByte"].as_array().unwrap() {
        if UNDECODED.contains(&str_of(&charset[0])) {
            continue;
        }
        assert_eq!(decode(str_of(&charset[0]), &all), str_of(&charset[1]), "{}", charset[0]);
    }
}

#[test]
fn documents_in_any_charset_read_as_xerces_reads_them() {
    let vectors = fixture("java-charsets.json");
    let mut refused = Vec::new();
    for doc in vectors["documents"].as_array().unwrap() {
        let (name, hex) = (str_of(&doc["encoding"]), str_of(&doc["hex"]));
        let bytes = unhex(hex);
        let text = xml::with_document(&bytes, |x| x.text_content(x.document.root_element())).ok();
        let undecoded = xml::java_charset(name).is_some_and(|c| UNDECODED.contains(&c));
        if text.is_none() && doc["text"].is_string() && undecoded {
            refused.push(name);
            continue;
        }
        assert_eq!(text.as_deref(), doc["text"].as_str(), "{name} {hex}");
    }
    refused.dedup();
    let expected = [
        "Big5-HKSCS",
        "EUC-TW",
        "ISO-2022-JP-2",
        "x-windows-949",
        "CP949",
        "x-mswin-936",
        "CESU-8",
        "x-JISAutoDetect",
        "x-SJIS_0213",
    ];
    assert_eq!(refused, expected);
}

/// Every book's format as [`ebooks::format`] sniffs it, past PDFs and comics.
#[test]
fn every_book_is_sniffed_as_recorded() {
    let mut checked = 0;
    for (name, book) in book_vectors() {
        if book["pdf"] != Value::Bool(false) || !book["comic"].is_null() {
            continue;
        }
        let got = match ebooks::format(&book_input(&book)) {
            Ok(format) => format.map_or(Value::Null, |f| f.name().into()),
            Err(failure) => serde_json::json!({ "error": failure.code() }),
        };
        let expected = book
            .get("ebook")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({ "error": book["error"] }));
        assert_eq!(got, expected, "{name}");
        checked += 1;
    }
    assert!(checked > 100, "only {checked} books sniffed");
}

fn format_of(book: &Value) -> Option<Format> {
    match book.get("ebook")?.as_str()? {
        "KEPUB" => Some(Format::Kepub),
        "FB2" => Some(Format::Fb2),
        "FB2_ZIP" => Some(Format::Fb2Zip),
        other => panic!("unknown format {other}"),
    }
}

/// The converted EPUB's files, then what reading it gives, as recorded.
#[test]
fn every_kepub_and_fb2_converts_as_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let mut checked = 0;
    let mut differences = Vec::new();
    for (name, book) in book_vectors() {
        let Some(format) = format_of(&book) else {
            continue;
        };
        checked += 1;
        let short = name.rsplit("books/").next().unwrap_or_default().to_owned();
        let bytes = match ebooks::converted(&book_input(&book), format) {
            Err(failure) => {
                if book.get("converted").is_some() || book["error"].as_str() != Some(failure.code()) {
                    differences.push(format!("{short}: {failure}, but the vector records {}", book["error"]));
                }
                continue;
            }
            Ok(bytes) => bytes,
        };
        let path = dir.path().join(format!("{checked}.epub"));
        std::fs::write(&path, &bytes).unwrap();
        let zip = ZipFile::open(&path).unwrap();
        let files: BTreeMap<String, Value> = zip
            .entries()
            .iter()
            .map(|e| (e.name.clone(), sha256_hex(&zip.read(e, usize::MAX).unwrap()).into()))
            .collect();
        let expected: BTreeMap<String, Value> = book["converted"]
            .as_object()
            .map_or_else(BTreeMap::new, |m| m.clone().into_iter().collect());
        if files != expected {
            differences.push(format!("{short}: converted files {files:?}, recorded {expected:?}"));
            continue;
        }
        let mut recorded = serde_json::Map::new();
        for key in ["error", "resources", "blocks", "metadata", "markup", "images"] {
            if let Some(value) = book.get(key).filter(|v| !v.is_null()) {
                recorded.insert(key.into(), value.clone());
            }
        }
        let mut answer = epub_answer(&book, &path);
        if let Some(map) = answer.as_object_mut() {
            map.remove("textVersion");
        }
        assert_eq!(book["textVersion"].as_str(), Some(format.text_version()), "{short}");
        if let Some(difference) = first_difference("", &answer, &Value::Object(recorded)) {
            differences.push(format!("{short}: {difference}"));
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {checked} ebooks differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert!(checked >= 6, "expected every KEPUB and FB2 vector, checked {checked}");
}
