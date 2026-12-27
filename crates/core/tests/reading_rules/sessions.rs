use serde_json::{Value, json};
use wordperch_core::reading::checkpoint::{self, Checkpoint, CheckpointRequest, Receipt, Save};
use wordperch_core::reading::evidence::{self};
use wordperch_core::reading::shared;
use wordperch_core::reading::{ConfirmedRange, Failure};

use crate::support::{failure, fixture, int, items, long, ranges, ranges_json, save_range, sections, text};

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
        let Some(at) = self.sections.iter().position(|(h, _, end)| h == href && end.is_some()) else {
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
            reading: checkpoint::Reading::default(),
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
fn shared_reading_commands_match_the_vectors() {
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
