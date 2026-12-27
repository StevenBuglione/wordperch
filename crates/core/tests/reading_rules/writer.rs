use serde_json::{Value, json};
use wordperch_core::reading::checkpoint::{self, CheckpointRequest, Receipt, Save};
use wordperch_core::reading::evidence::{self, Acknowledgement, LEASE_MILLIS, ReadingBatch, WriterRow};
use wordperch_core::reading::{ConfirmedRange, units};

use crate::support::{
    checkpoint_json, checkpoint_of, failure, fixture, int, items, long, ranges, ranges_json, save_range, sections, text,
};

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
    let claim = evidence::WriterClaim {
        boot: text(case, "boot"),
        session,
        edition: text(case, "edition"),
    };
    let decided = evidence::acknowledge(row.as_ref(), claim, &batch, revision, Some(page), now);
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
fn dwell_and_the_evidence_writer_match_the_vectors() {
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
        reading: checkpoint::Reading::default(),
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
fn checkpoint_saves_and_preconditions_match_the_vectors() {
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
