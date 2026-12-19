use std::collections::HashMap;
use std::convert::Infallible;

use serde_json::{Value, json};
use wordperch_core::reading::chapters::{self, ChapterSection, CompletedChapter, EditionKind};
use wordperch_core::reading::checkpoint::{self};
use wordperch_core::reading::kavita::{self, KavitaProgress, ProgressLocator};

use crate::support::{
    checkpoint_json, checkpoint_of, failure, fixture, int, items, long, place_json, place_of, ranges, sections, text,
};

fn progress_of(value: &Value) -> Option<KavitaProgress> {
    value.as_object().map(|_| KavitaProgress {
        pages_read: int(value, "pagesRead"),
        pages: int(value, "pages"),
        last_read_at: value["lastReadAt"].as_str().map(Into::into),
    })
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    items(value, key)
        .iter()
        .map(|h| h.as_str().unwrap().to_owned())
        .collect()
}

fn opening(case: &Value) -> Value {
    let sections = sections(case);
    let hrefs: Vec<String> = sections.iter().map(|(h, _, _)| h.clone()).collect();
    let texts: HashMap<&str, &str> = sections.iter().map(|(h, t, _)| (h.as_str(), t.as_str())).collect();
    let live = case["live"].as_object().map(|_| ProgressLocator {
        section: case["live"]["section"].as_i64().map(|s| i32::try_from(s).unwrap()),
        anchor: case["live"]["anchor"].as_str().map(Into::into),
        updated_at: case["live"]["updatedAt"].as_str().map(Into::into),
    });
    let stored = progress_of(&case["stored"]);
    let theirs = kavita::kavita_place_from(&hrefs, stored.as_ref(), live.as_ref(), |href| {
        Ok::<_, Infallible>(texts.get(href).map(|t| (*t).to_owned()))
    })
    .unwrap();
    let opened = checkpoint::opening_checkpoint(checkpoint_of(&case["ours"]), theirs.clone());
    json!({ "kavita": place_json(theirs.as_ref()), "checkpoint": checkpoint_json(opened.as_ref()) })
}

#[test]
fn kavitas_place_matches_the_vectors() {
    let vectors = fixture("reading-rules/kavita-place.json");
    for case in items(&vectors, "kavitaTime") {
        assert_eq!(
            kavita::kavita_time(case["value"].as_str()),
            long(case, "expect"),
            "{case}"
        );
    }
    for case in items(&vectors, "kavitaPlace") {
        let place = kavita::kavita_place(&strings(case, "hrefs"), progress_of(&case["progress"]).as_ref());
        assert_eq!(place_json(place.as_ref()), case["expect"], "{case}");
    }
    for case in items(&vectors, "places") {
        let (ours, theirs) = (place_of(&case["ours"]), place_of(&case["theirs"]));
        let latest = kavita::latest_place(ours.clone(), theirs.clone());
        let furthest = kavita::furthest_place(&strings(case, "hrefs"), ours, theirs);
        assert_eq!(place_json(latest.as_ref()), case["latest"], "{case}");
        assert_eq!(place_json(furthest.as_ref()), case["furthest"], "{case}");
    }
    for case in items(&vectors, "anchorOffset") {
        let offset = kavita::anchor_offset(text(case, "text"), case["scrollId"].as_str());
        assert_eq!(offset, int(case, "expect"), "{case}");
    }
    for case in items(&vectors, "opening") {
        assert_eq!(opening(case), case["expect"], "{}", case["why"]);
    }
}

fn chapter_json(chapters: &[CompletedChapter]) -> Value {
    chapters
        .iter()
        .map(|c| json!({ "href": c.href, "at": c.at, "mode": c.mode }))
        .collect()
}

#[test]
fn chapter_completion_matches_the_vectors() {
    for case in items(&fixture("reading-rules/chapters.json"), "cases") {
        let sections: Vec<ChapterSection> = sections(case)
            .into_iter()
            .map(|(href, text, end)| ChapterSection { href, text, end })
            .collect();
        let saved = ranges(case);
        let recorded: Vec<CompletedChapter> = items(case, "recorded")
            .iter()
            .map(|c| CompletedChapter {
                href: text(c, "href").into(),
                at: long(c, "at"),
                mode: text(c, "mode").into(),
            })
            .collect();
        let mut read_through = serde_json::Map::new();
        for href in sections.iter().map(|s| s.href.as_str()).chain(["missing.xhtml"]) {
            let section = sections.iter().find(|s| s.href == href);
            read_through.insert(
                href.into(),
                section.is_some_and(|s| chapters::read_through(s, &saved)).into(),
            );
        }
        let mut answer = json!({
            "readThrough": read_through,
            "completed": chapter_json(&chapters::completed_chapters(&sections, &saved, &recorded)),
        });
        if let Some(complete) = case["complete"].as_object().map(|_| &case["complete"]) {
            let kind = if case["comic"].as_bool().unwrap() {
                EditionKind::Comic {
                    place: case["checkpoint"].as_str(),
                }
            } else {
                EditionKind::Text
            };
            let progress = chapters::ChapterProgress {
                sections: &sections,
                ranges: &saved,
                recorded: &recorded,
            };
            let done = chapters::complete_chapter(
                progress,
                kind,
                text(complete, "href"),
                text(complete, "mode"),
                long(complete, "now"),
            );
            answer["completion"] = done.map_or_else(failure, |c| json!({ "chapters": chapter_json(&c.chapters) }));
        }
        assert_eq!(answer, case["expect"], "{}", case["why"]);
    }
}
