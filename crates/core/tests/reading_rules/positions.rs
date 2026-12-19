use std::collections::HashMap;
use std::convert::Infallible;

use serde_json::{Value, json};
use wordperch_core::reading::anchor::{anchor_quote, valid_offsets};
use wordperch_core::reading::coverage::confirmed_prefix_end;
use wordperch_core::reading::edition_map::{self, Texts};
use wordperch_core::reading::reach::{self, ConfirmedReach, EvidenceSection};
use wordperch_core::reading::{ConfirmedRange, Failure, units};

use crate::support::{failure, fixture, int, items, place_json, ranges, ranges_json, save_range, sections, text};

#[test]
fn anchors_and_coverage_match_the_shared_vectors() {
    let fixture = fixture("reading.json");
    let resources: HashMap<&str, &str> = items(&fixture, "resources")
        .iter()
        .map(|r| (text(r, "file"), text(r, "canonicalText")))
        .collect();
    for anchor in items(&fixture, "anchors") {
        let resource = resources[text(anchor, "file")];
        let quote = anchor_quote(
            resource,
            f64::from(int(anchor, "startUtf16")),
            f64::from(int(anchor, "endUtf16")),
        );
        assert_eq!(quote.as_deref(), Some(text(anchor, "quote")), "{anchor}");
    }
    for offset in items(&fixture, "invalidOffsets") {
        let at = int(offset, "at");
        assert!(
            !valid_offsets(&units(resources[text(offset, "file")]), at, at),
            "{offset}"
        );
    }
    for vector in items(&fixture["coverage"], "vectors") {
        let pairs: Vec<i32> = items(vector, "pairs")
            .iter()
            .map(|p| i32::try_from(p.as_i64().unwrap()).unwrap())
            .collect();
        let prefix = confirmed_prefix_end(&units(resources[text(vector, "file")]), &pairs);
        assert_eq!(prefix, int(vector, "prefix"), "{vector}");
    }
    assert_eq!(anchor_quote("abc", 0.0, 1.5), None);
    assert_eq!(anchor_quote("abc", f64::NAN, 1.0), None);
    assert_eq!(anchor_quote("abc", -0.0, 1.0).as_deref(), Some("a"));
}

#[test]
fn the_edition_map_matches_the_shared_vectors() {
    let editions = &fixture("reading.json")["editions"];
    let texts = |key: &str| -> Vec<(String, String)> {
        items(editions, key)
            .iter()
            .map(|s| (text(s, "file").into(), text(s, "canonicalText").into()))
            .collect()
    };
    let old: HashMap<String, String> = texts("old").into_iter().collect();
    let new = Texts::new(texts("new"));
    let found = |expect: &Value| {
        expect
            .as_object()
            .map(|_| (text(expect, "file").to_owned(), int(expect, "at")))
    };
    for c in items(editions, "notes") {
        let located = edition_map::locate(&new, text(c, "file"), int(c, "start"), text(c, "quote"));
        assert_eq!(located, found(&c["expect"]), "{c}");
    }
    for c in items(editions, "places") {
        let placed = edition_map::place(&old[text(c, "file")], &new, text(c, "file"), int(c, "at"));
        assert_eq!(placed, found(&c["expect"]), "{c}");
    }
    for c in items(editions, "ranges") {
        let expect = c["expect"].as_object().map(|_| {
            (
                text(&c["expect"], "file").to_owned(),
                int(&c["expect"], "start"),
                int(&c["expect"], "end"),
            )
        });
        let file = text(c, "file");
        assert_eq!(
            edition_map::range(&old[file], &new, file, int(c, "start"), int(c, "end")),
            expect,
            "{c}"
        );
    }
    for c in items(editions, "sections") {
        assert_eq!(
            edition_map::section(&old[text(c, "file")], &new).as_deref(),
            c["expect"].as_str(),
            "{c}"
        );
    }
}

fn reach_of(sections: &[(String, String, Option<i32>)], saved: &[ConfirmedRange]) -> ConfirmedReach {
    let evidence = sections
        .iter()
        .filter_map(|(href, _, end)| {
            end.map(|end| EvidenceSection {
                href: href.clone(),
                end,
            })
        })
        .collect();
    let texts: HashMap<&str, &str> = sections.iter().map(|(h, t, _)| (h.as_str(), t.as_str())).collect();
    ConfirmedReach::of(evidence, saved, |href| Ok::<_, Infallible>(texts[href].to_owned())).unwrap()
}

fn reach_json(reach: &reach::ReadingReach) -> Value {
    json!({ "href": reach.href, "offset": reach.offset, "done": reach.done })
}

fn read_to_place(case: &Value, sections: &[(String, String, Option<i32>)], place: Option<(&str, i32)>) -> Value {
    let texts: HashMap<&str, &str> = sections.iter().map(|(h, t, _)| (h.as_str(), t.as_str())).collect();
    let hrefs: Vec<String> = sections.iter().map(|(h, _, _)| h.clone()).collect();
    match reach::read_to_place(&hrefs, place, |href| Ok::<_, Failure>(texts[href].to_owned())) {
        Err(refused) => failure(refused),
        Ok(counted) => {
            let mut saved = ranges(case);
            for range in &counted {
                save_range(&mut saved, texts[range.href.as_str()], range);
            }
            json!({ "view": reach_json(&reach_of(sections, &saved).view()), "ranges": ranges_json(&saved) })
        }
    }
}

#[test]
fn the_reach_and_its_spoiler_fence_match_the_vectors() {
    for case in items(&fixture("reading-rules/reach.json"), "cases") {
        let sections = sections(case);
        let reach = reach_of(&sections, &ranges(case));
        let place = case["checkpoint"]
            .as_object()
            .map(|_| (text(&case["checkpoint"], "href"), int(&case["checkpoint"], "offset")));
        let hrefs: Vec<String> = sections.iter().map(|(h, _, _)| h.clone()).collect();
        let mut prefix = serde_json::Map::new();
        for href in hrefs.iter().map(String::as_str).chain(["missing.xhtml"]) {
            prefix.insert(href.into(), reach.prefix(href).into());
        }
        let answer = json!({
            "index": reach.index, "offset": reach.offset, "done": reach.done(),
            "place": place_json(reach.place().as_ref()), "view": reach_json(&reach.view()), "prefix": prefix,
            "placeAhead": reach::place_ahead(&hrefs, place, &reach),
            "readToPlace": read_to_place(case, &sections, place),
        });
        assert_eq!(answer, case["expect"], "{}", case["why"]);
    }
}
