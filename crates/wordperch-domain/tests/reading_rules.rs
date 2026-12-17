//! The reading rules against the vectors Kotlin answers: `tests/fixtures/reading.json` (anchors, coverage and the
//! edition map, shared with `shared/core`) and `tests/fixtures/reading-rules/*.json` (made by the server's
//! `ReadingRuleVectorsTest`). Every case must come out exactly as Kotlin's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::convert::Infallible;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use wordperch_domain::reading::anchor::{anchor_quote, valid_offsets};
use wordperch_domain::reading::chapters::{self, ChapterSection, CompletedChapter, EditionKind};
use wordperch_domain::reading::checkpoint::{self, Checkpoint, CheckpointRequest, Receipt, Save};
use wordperch_domain::reading::coverage::{ReadRange, confirmed_prefix_end};
use wordperch_domain::reading::edition_map::{self, Texts};
use wordperch_domain::reading::evidence::{self, Acknowledgement, LEASE_MILLIS, ReadingBatch, WriterRow};
use wordperch_domain::reading::kavita::{self, KavitaProgress, ProgressLocator, ReadPlace};
use wordperch_domain::reading::reach::{self, ConfirmedReach, EvidenceSection};
use wordperch_domain::reading::shared;
use wordperch_domain::reading::{ConfirmedRange, Failure, units};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not text in {value}"))
}

fn int(value: &Value, key: &str) -> i32 {
    i32::try_from(
        value[key]
            .as_i64()
            .unwrap_or_else(|| panic!("`{key}` is not a number in {value}")),
    )
    .unwrap()
}

fn long(value: &Value, key: &str) -> i64 {
    value[key]
        .as_i64()
        .unwrap_or_else(|| panic!("`{key}` is not a number in {value}"))
}

fn items<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("`{key}` is not a list in {value}"))
}

fn failure(refused: Failure) -> Value {
    json!({ "failure": refused.0 })
}

fn ranges(value: &Value) -> Vec<ConfirmedRange> {
    items(value, "ranges")
        .iter()
        .map(|r| ConfirmedRange {
            href: text(r, "href").into(),
            start: int(r, "start"),
            end: int(r, "end"),
        })
        .collect()
}

fn ranges_json(ranges: &[ConfirmedRange]) -> Value {
    let mut sorted = ranges.to_vec();
    sorted.sort_by(|a, b| (&a.href, a.start).cmp(&(&b.href, b.start)));
    sorted
        .iter()
        .map(|r| json!({ "href": r.href, "start": r.start, "end": r.end }))
        .collect()
}

/// The `sections` of a case: href, text and where its blocks end, in reading order.
fn sections(value: &Value) -> Vec<(String, String, Option<i32>)> {
    items(value, "sections")
        .iter()
        .map(|s| {
            (
                text(s, "href").into(),
                text(s, "text").into(),
                s["end"].as_i64().map(|e| i32::try_from(e).unwrap()),
            )
        })
        .collect()
}

fn place_json(place: Option<&ReadPlace>) -> Value {
    place.map_or(
        Value::Null,
        |p| json!({ "href": p.href, "offset": p.offset, "at": p.at, "whole": p.whole }),
    )
}

fn place_of(value: &Value) -> Option<ReadPlace> {
    value.as_object().map(|_| ReadPlace {
        href: text(value, "href").into(),
        offset: int(value, "offset"),
        at: long(value, "at"),
        whole: value["whole"].as_bool().unwrap(),
    })
}

fn checkpoint_json(checkpoint: Option<&Checkpoint>) -> Value {
    checkpoint.map_or(Value::Null, |c| {
        json!({ "href": c.href, "offset": c.offset, "revision": c.revision, "savedBy": c.saved_by, "savedAt": c.saved_at })
    })
}

fn checkpoint_of(value: &Value) -> Option<Checkpoint> {
    value.as_object().map(|_| Checkpoint {
        href: text(value, "href").into(),
        offset: int(value, "offset"),
        revision: int(value, "revision"),
        saved_by: value["savedBy"].as_str().map(Into::into),
        saved_at: value["savedAt"].as_i64(),
    })
}

/// `saveRange`: `incoming` merged with the overlapping ranges of its section, which it replaces.
fn save_range(saved: &mut Vec<ConfirmedRange>, text: &str, incoming: &ConfirmedRange) {
    let overlaps = |r: &ConfirmedRange| r.href == incoming.href && r.end >= incoming.start && r.start <= incoming.end;
    let overlapping: Vec<ReadRange> = saved
        .iter()
        .filter(|r| overlaps(r))
        .map(|r| ReadRange {
            start: r.start,
            end: r.end,
        })
        .collect();
    let merged = evidence::merged_range(
        &units(text),
        &overlapping,
        ReadRange {
            start: incoming.start,
            end: incoming.end,
        },
    )
    .unwrap();
    saved.retain(|r| !overlaps(r));
    saved.push(ConfirmedRange {
        href: incoming.href.clone(),
        start: merged.start,
        end: merged.end,
    });
}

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
fn the_reach_and_its_spoiler_fence_match_kotlin() {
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

fn writer_of(row: &Value) -> Option<WriterRow> {
    row.as_object().map(|_| WriterRow {
        edition: text(row, "edition").into(),
        href: text(row, "href").into(),
        epoch: text(row, "epoch").into(),
        server_epoch: text(row, "serverEpoch").into(),
        session: text(row, "session").as_bytes().to_vec(),
        revision: int(row, "revision"),
        next: int(row, "next"),
        sequence: int(row, "sequence"),
        last_end: int(row, "lastEnd"),
        last_batch: row["lastBatch"].as_str().map(Into::into),
        recorded: long(row, "recorded"),
        expires: long(row, "expires"),
    })
}

fn acknowledged(case: &Value) -> Value {
    let page = text(case, "text");
    let batch = &case["batch"];
    let batch = ReadingBatch {
        epoch: text(batch, "epoch").into(),
        sequence: int(batch, "sequence"),
        end: int(batch, "end"),
        operation_id: text(batch, "operationId").into(),
    };
    // The vectors' sessions: the writer's own ("phone"), or another one ("other", whose verifier is "gone").
    let session: &[u8] = if text(case, "session") == "phone" {
        b"phone"
    } else {
        b"gone"
    };
    let revision = case["checkpointRevision"]
        .as_i64()
        .map_or(0, |r| i32::try_from(r).unwrap());
    let row = writer_of(&case["writer"]);
    let now = long(case, "now");
    let decided = evidence::acknowledge(
        row.as_ref(),
        text(case, "boot"),
        session,
        text(case, "edition"),
        &batch,
        revision,
        Some(page),
        now,
    );
    let mut saved = ranges(case);
    let (ack, time) = match decided {
        Err(refused) => return failure(refused),
        Ok(Acknowledgement::Replayed(ack)) => (ack, None),
        Ok(Acknowledgement::Recorded { range, elapsed, ack }) => {
            let incoming = ConfirmedRange {
                href: "c.xhtml".into(),
                start: range.start,
                end: range.end,
            };
            save_range(&mut saved, page, &incoming);
            (ack, evidence::reading_time(page, range.start, range.end, elapsed, now))
        }
    };
    json!({
        "ack": { "sequence": ack.sequence, "end": ack.end, "expiresAt": ack.expires_at },
        "ranges": ranges_json(&saved),
        "time": time.map(|t| json!({ "hour": t.hour, "millis": t.millis, "words": t.words })),
    })
}

#[test]
fn dwell_and_the_evidence_writer_match_kotlin() {
    let vectors = fixture("reading-rules/evidence.json");
    for case in items(&vectors, "dwell") {
        let dwell = evidence::reading_dwell(
            &units(text(case, "text")),
            int(case, "start"),
            int(case, "end"),
            int(case, "millisPerWord"),
            int(case, "millisPer32Units"),
        );
        assert_eq!(dwell.map_or_else(failure, Value::from), case["expect"], "{case}");
    }
    for case in items(&vectors, "readingTime") {
        let time = evidence::reading_time(
            text(case, "text"),
            int(case, "start"),
            int(case, "end"),
            long(case, "elapsedMillis"),
            long(case, "now"),
        );
        let answer = time.map(|t| json!({ "hour": t.hour, "millis": t.millis, "words": t.words }));
        assert_eq!(answer.unwrap_or(Value::Null), case["expect"], "{case}");
    }
    for case in items(&vectors, "start") {
        let now = long(case, "now");
        let busy = case["previous"].as_object().is_some_and(|_| {
            let previous = &case["previous"];
            let row = WriterRow {
                server_epoch: text(previous, "serverEpoch").into(),
                expires: long(previous, "expires"),
                ..writer_of(
                    &json!({"edition": "", "href": "", "epoch": "", "serverEpoch": "", "session": "", "revision": 0,
                    "next": 0, "sequence": 0, "lastEnd": 0, "lastBatch": null, "recorded": 0, "expires": 0}),
                )
                .unwrap()
            };
            row.is_current("boot", now, previous["sessionCurrent"].as_bool().unwrap())
        });
        let revision = case["checkpointRevision"]
            .as_i64()
            .map_or(0, |r| i32::try_from(r).unwrap());
        let started = evidence::writer_start(
            Some(text(case, "text")),
            int(case, "offset"),
            int(case, "baseRevision"),
            revision,
            busy,
        );
        let answer = started.map_or_else(
            failure,
            |offset| json!({ "offset": offset, "expiresAt": now + LEASE_MILLIS }),
        );
        assert_eq!(answer, case["expect"], "{}", case["why"]);
    }
    for case in items(&vectors, "acknowledge") {
        assert_eq!(acknowledged(case), case["expect"], "{}", case["why"]);
    }
}

fn saved(case: &Value) -> Value {
    let sections = sections(case);
    let request = &case["request"];
    let request = CheckpointRequest {
        href: text(request, "href").into(),
        offset: int(request, "offset"),
        device: request["device"].as_str().map(Into::into),
    };
    let page = sections
        .iter()
        .find(|(h, _, _)| *h == request.href)
        .map(|(_, t, _)| t.as_str());
    let receipt = case["receipt"].as_object().map(|_| {
        let r = &case["receipt"];
        Receipt {
            edition: text(r, "edition").into(),
            href: text(r, "href").into(),
            offset: int(r, "offset"),
            expected_revision: int(r, "expectedRevision"),
            revision: int(r, "revision"),
        }
    });
    let current = checkpoint_of(&case["current"]);
    match checkpoint::decide_save(
        receipt.as_ref(),
        current.as_ref().map(|c| c.revision),
        page,
        "edition",
        int(case, "expected"),
        &request,
    ) {
        Err(refused) => failure(refused),
        Ok(Save::Replayed(c)) => json!({ "saved": checkpoint_json(Some(&c)), "written": false }),
        Ok(Save::Write(c)) => json!({ "saved": checkpoint_json(Some(&c)), "written": true }),
        Ok(Save::Stale) => json!({ "stale": checkpoint_json(current.as_ref()) }),
        Ok(Save::Conflict) => json!({ "conflict": true }),
    }
}

#[test]
fn checkpoint_saves_and_preconditions_match_kotlin() {
    let vectors = fixture("reading-rules/checkpoint.json");
    for case in items(&vectors, "deviceLabel") {
        assert_eq!(
            checkpoint::device_label(case["name"].as_str()).as_deref(),
            case["expect"].as_str(),
            "{case}"
        );
    }
    for case in items(&vectors, "preconditions") {
        let expected = checkpoint::preconditions(
            case["ifMatch"].as_str(),
            case["ifNoneMatch"].as_str(),
            case["idempotencyKey"].as_str(),
            case["reader"].as_str(),
        );
        assert_eq!(expected.map(i64::from), case["expect"].as_i64(), "{case}");
    }
    for case in items(&vectors, "save") {
        assert_eq!(saved(case), case["expect"], "{}", case["why"]);
    }
}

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
fn kavitas_place_matches_kotlin() {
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
fn chapter_completion_matches_kotlin() {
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
            let done = chapters::complete_chapter(
                &sections,
                &saved,
                &recorded,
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

fn optional_int(value: &Value, key: &str) -> Option<i32> {
    value[key].as_i64().map(|v| i32::try_from(v).unwrap())
}

fn shared_session(value: &Value) -> shared::Session {
    shared::Session {
        device: "tv".into(),
        edition: "edition".into(),
        session_id: "session".into(),
        title: "The Lantern".into(),
        href: text(value, "href").into(),
        offset: int(value, "offset"),
        wpm: int(value, "wpm"),
        playing: value["playing"].as_bool().unwrap(),
        started_at: long(value, "startedAt"),
        writer: text(value, "writer").into(),
        epoch: text(value, "epoch").into(),
        revision: int(value, "revision"),
        pending: value["pending"].as_str().map(Into::into),
        pending_until: value["pendingUntil"].as_i64().unwrap_or(0),
        lease_until: long(value, "leaseUntil"),
        boot: text(value, "boot").into(),
        checkpoint_revision: int(value, "checkpointRevision"),
        resume_offset: int(value, "resumeOffset"),
        evidence_offset: optional_int(value, "evidenceOffset"),
        evidence_at: value["evidenceAt"].as_i64(),
    }
}

fn shared_command(value: &Value) -> shared::Command {
    shared::Command {
        epoch: text(value, "epoch").into(),
        revision: int(value, "revision"),
        operation_id: text(value, "operationId").into(),
        action: text(value, "action").into(),
        offset: optional_int(value, "offset"),
        wpm: optional_int(value, "wpm"),
        observed_end: optional_int(value, "observedEnd"),
    }
}

/// The edition, place and leases a command reads, from a vector.
struct SharedFake<'a> {
    case: &'a Value,
    sections: Vec<(String, String, Option<i32>)>,
    checkpoint: Option<Checkpoint>,
}

impl shared::SharedBook for SharedFake<'_> {
    type Error = Failure;

    fn writer_busy(&mut self) -> Result<bool, Failure> {
        Ok(self.case["writerBusy"].as_bool().unwrap())
    }

    fn next_section(&mut self, href: &str) -> Result<Option<String>, Failure> {
        // `nextResource`: the first later section in spine order whose blocks end past 0.
        let Some(at) = self
            .sections
            .iter()
            .position(|(h, _, end)| h == href && end.is_some())
        else {
            return Ok(None);
        };
        Ok(self.sections[at + 1..]
            .iter()
            .find(|(_, _, end)| end.is_some_and(|e| e > 0))
            .map(|(h, _, _)| h.clone()))
    }

    fn text(&mut self, href: &str) -> Result<Option<String>, Failure> {
        Ok(self
            .sections
            .iter()
            .find(|(h, _, _)| h == href)
            .map(|(_, t, _)| t.clone()))
    }

    fn save_place(&mut self, href: &str, offset: i32, base: i32) -> Result<Option<i32>, Failure> {
        let receipt = self.case["checkpointReceipt"].as_object().map(|_| {
            let r = &self.case["checkpointReceipt"];
            Receipt {
                edition: text(r, "edition").into(),
                href: text(r, "href").into(),
                offset: int(r, "offset"),
                expected_revision: int(r, "expected"),
                revision: int(r, "revision"),
            }
        });
        let request = CheckpointRequest {
            href: href.into(),
            offset,
            device: None,
        };
        let text = self.text(href)?;
        let current = self.checkpoint.as_ref().map(|c| c.revision);
        Ok(
            match checkpoint::decide_save(receipt.as_ref(), current, text.as_deref(), "edition", base, &request)? {
                Save::Replayed(saved) => Some(saved.revision),
                Save::Write(saved) => {
                    let revision = saved.revision;
                    self.checkpoint = Some(saved);
                    Some(revision)
                }
                Save::Stale | Save::Conflict => None,
            },
        )
    }

    fn place_revision(&mut self) -> Result<i32, Failure> {
        Ok(self.checkpoint.as_ref().map_or(0, |c| c.revision))
    }
}

/// The row `sharedSnapshot`'s reset leaves.
fn reset(state: &mut shared::Session, boot: &str, now: i64) -> bool {
    if !state.stale(boot, now) {
        return false;
    }
    state.playing = false;
    state.pending = None;
    state.pending_until = 0;
    state.offset = state.resume_offset;
    state.started_at = now;
    state.boot = boot.into();
    state.revision += 1;
    state.lease_until = 0;
    state.evidence_offset = None;
    state.evidence_at = None;
    true
}

fn shared_row(state: &shared::Session, epoch_changed: bool) -> Value {
    json!({
        "href": state.href, "offset": state.offset, "wpm": state.wpm, "playing": state.playing,
        "startedAt": state.started_at, "writer": state.writer, "epochChanged": epoch_changed,
        "revision": state.revision, "pending": state.pending,
        "pendingUntil": state.pending.as_ref().map(|_| state.pending_until), "leaseUntil": state.lease_until,
        "boot": state.boot, "checkpointRevision": state.checkpoint_revision, "resumeOffset": state.resume_offset,
        "evidenceOffset": state.evidence_offset, "evidenceAt": state.evidence_at,
    })
}

fn commanded(case: &Value) -> Value {
    let (boot, now, actor) = (text(case, "boot"), long(case, "now"), text(case, "actor"));
    let mut state = shared_session(&case["session"]);
    let command = shared_command(&case["command"]);
    let mut epoch_changed = reset(&mut state, boot, now);
    let receipt = case["receipt"].as_object().map(|_| shared::Receipt {
        actor: text(&case["receipt"], "actor").into(),
        request: text(&case["receipt"], "request").into(),
        revision: int(&case["receipt"], "revision"),
    });
    let checkpoint = case["checkpoint"].as_object().map(|_| Checkpoint {
        href: text(&case["checkpoint"], "href").into(),
        offset: int(&case["checkpoint"], "offset"),
        revision: int(&case["checkpoint"], "revision"),
        saved_by: None,
        saved_at: None,
    });
    let mut fake = SharedFake {
        case,
        sections: sections(case),
        checkpoint,
    };
    let mut saved = ranges(case);
    let (accepted, time, written) = match shared::change(&state, receipt.as_ref(), actor, &command, now, &mut fake) {
        Err(refused) => return failure(refused),
        Ok(shared::Outcome::Replayed(revision)) => (revision, None, receipt.clone()),
        Ok(shared::Outcome::Changed { update, read }) => {
            let time = read.map(|read| {
                let incoming = ConfirmedRange {
                    href: read.href.clone(),
                    start: read.range.start,
                    end: read.range.end,
                };
                save_range(&mut saved, &read.text, &incoming);
                evidence::reading_time(&read.text, read.range.start, read.range.end, read.elapsed, now)
            });
            epoch_changed |= update.new_epoch;
            let revision = update.revision;
            state = shared::Session {
                href: update.href,
                offset: update.offset,
                wpm: update.wpm,
                playing: update.playing,
                started_at: update.started_at,
                writer: update.writer,
                revision,
                lease_until: update.lease_until,
                pending: update.pending,
                pending_until: update.pending_until.unwrap_or(0),
                checkpoint_revision: update.checkpoint_revision,
                resume_offset: update.resume_offset,
                evidence_offset: update.evidence_offset,
                evidence_at: update.evidence_at,
                ..state
            };
            let receipt = shared::Receipt {
                actor: actor.into(),
                request: command.payload(),
                revision,
            };
            (revision, time.flatten(), Some(receipt))
        }
    };
    json!({
        "acceptedRevision": accepted,
        "row": shared_row(&state, epoch_changed),
        "checkpoint": fake.checkpoint.map(|c| json!({ "href": c.href, "offset": c.offset, "revision": c.revision })),
        "ranges": ranges_json(&saved),
        "time": time.map(|t| json!({ "hour": t.hour, "millis": t.millis, "words": t.words })),
        "receipt": written.map(|r| json!({ "actor": r.actor, "request": r.request, "revision": r.revision })),
    })
}

#[test]
fn shared_reading_commands_match_kotlin() {
    let vectors = fixture("reading-rules/shared.json");
    for case in items(&vectors, "payloads") {
        assert_eq!(
            shared_command(&case["command"]).payload(),
            text(case, "payload"),
            "{case}"
        );
    }
    for case in items(&vectors, "cases") {
        assert_eq!(commanded(case), case["expect"], "{}", case["why"]);
    }
}
