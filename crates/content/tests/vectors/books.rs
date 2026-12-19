use std::path::Path;

use serde_json::Value;
use wordperch_content::blocks::reading_blocks;
use wordperch_content::epub::{self, ChapterMarkup};

use super::{book_input, book_vectors, first_difference, sha256_hex, str_of};

#[test]
fn every_books_blocks_are_cut_as_recorded() {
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
                u64::try_from(text.encode_utf16().count()).unwrap(),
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
pub(super) fn epub_answer(book: &Value, path: &Path) -> Value {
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

const RESIDUALS: &[(&str, &str)] = &[
    ("residual-depth.epub.json", ".resources[0].text"),
    ("residual-mixed-breaks.epub.json", ".markup.c.xhtml"),
    ("residual-opf-big5-hkscs.epub.json", ".textVersion"),
];

#[test]
fn every_epub_reads_as_recorded() {
    let mut checked = 0;
    let mut differences = Vec::new();
    for (name, book) in book_vectors() {
        if book["pdf"] != Value::Bool(false) || !book["comic"].is_null() || book.get("ebook") != Some(&Value::Null) {
            continue;
        }
        let answer = epub_answer(&book, &book_input(&book));
        let mut recorded = serde_json::Map::new();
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
                recorded.insert(key.into(), value.clone());
            }
        }
        let short = name.rsplit("books/").next().unwrap_or_default();
        let difference = first_difference("", &answer, &Value::Object(recorded));
        let expected = RESIDUALS
            .iter()
            .find(|(file, _)| short.ends_with(file))
            .map(|(_, at)| *at);
        match (difference, expected) {
            (None, None) => {}
            (Some(difference), Some(at)) if difference.starts_with(at) => {}
            (Some(difference), _) => differences.push(format!("{short}: {difference}")),
            (None, Some(at)) => differences.push(format!("{short}: reads as recorded, not differing at {at}")),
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
