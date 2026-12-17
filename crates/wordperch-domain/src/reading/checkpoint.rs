//! A reader's place in an edition (`reading/Checkpoint.kt`): the device label, a progress save's preconditions, what a
//! save does, and the place a device opens at. Pinned by `tests/fixtures/reading-rules/checkpoint.json` and
//! `kavita-place.json` `opening`.

use super::anchor::valid_offsets;
use super::kavita::{ReadPlace, latest_place, our_place};
use super::{Failure, units};
use crate::kotlin;

/// A reader's place in an edition (`Checkpoint`). `saved_by` names the device that saved it, as it called itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub href: String,
    pub offset: i32,
    pub revision: i32,
    pub saved_by: Option<String>,
    pub saved_at: Option<i64>,
}

/// A save's body (`CheckpointRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRequest {
    pub href: String,
    pub offset: i32,
    pub device: Option<String>,
}

/// The `reading_checkpoint_receipt` row of an operation saved before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub edition: String,
    pub href: String,
    pub offset: i32,
    pub expected_revision: i32,
    pub revision: i32,
}

/// `deviceLabel`: a device name fit to show: trimmed, one line, at most 60 UTF-16 units; anything else is dropped.
pub fn device_label(name: Option<&str>) -> Option<String> {
    let name = kotlin::trim(name?);
    let fits = !name.is_empty() && kotlin::utf16_len(name) <= 60 && !name.chars().any(kotlin::is_iso_control);
    fits.then(|| name.to_owned())
}

fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(b),
        })
}

/// `checkpointPreconditions`: the revision a progress save expects, from its headers: `If-None-Match: *` alone for a
/// first save (0), or `If-Match: "<revision>"` alone. `None`, answered 428 `checkpoint_preconditions`, when they are
/// missing or malformed, or when the `Idempotency-Key` (16 to 100 of `A-Za-z0-9_-`) or the `WordPerch-Reader` (a
/// lowercase UUID) is.
pub fn preconditions(
    if_match: Option<&str>,
    if_none_match: Option<&str>,
    idempotency_key: Option<&str>,
    reader: Option<&str>,
) -> Option<i32> {
    let expected = match (if_match, if_none_match) {
        (None, Some("*")) => 0,
        (Some(tag), None) => {
            let revision = tag.strip_prefix('"')?.strip_suffix('"')?;
            let well_formed = (1..=10).contains(&revision.len())
                && revision.bytes().all(|b| b.is_ascii_digit())
                && !revision.starts_with('0');
            if !well_formed {
                return None;
            }
            revision.parse().ok()?
        }
        _ => return None,
    };
    let key = idempotency_key?;
    let key_ok =
        (16..=100).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (key_ok && is_uuid(reader?)).then_some(expected)
}

/// What a save does (`CheckpointWrite`), before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Save {
    /// The operation was saved before with the same place: answer that save again and write nothing.
    Replayed(Checkpoint),
    /// Write the place at its new revision (with `saved_by`), and the receipt (`expected` → `revision`).
    Write(Checkpoint),
    /// The device's revision is not the current one: 412 `checkpoint_changed` with the current place.
    Stale,
    /// The operation was used for another save, or the revision can't go higher: 409 `operation_reused`.
    Conflict,
}

/// `saveCheckpoint`'s decision. `receipt` is the receipt of this operation, if any; `current_revision` the reader's
/// current place's; `text` the text of the requested section, `None` when the edition hasn't it. A place inside a
/// surrogate pair or outside the text is refused `invalid_anchor`.
pub fn decide_save(
    receipt: Option<&Receipt>,
    current_revision: Option<i32>,
    text: Option<&str>,
    edition: &str,
    expected: i32,
    request: &CheckpointRequest,
) -> Result<Save, Failure> {
    if let Some(receipt) = receipt {
        let same = receipt.edition == edition
            && receipt.href == request.href
            && receipt.offset == request.offset
            && receipt.expected_revision == expected;
        return Ok(if same {
            Save::Replayed(Checkpoint {
                href: request.href.clone(),
                offset: request.offset,
                revision: receipt.revision,
                saved_by: None,
                saved_at: None,
            })
        } else {
            Save::Conflict
        });
    }
    if current_revision.unwrap_or(0) != expected {
        return Ok(Save::Stale);
    }
    let text = text.ok_or(Failure("invalid_anchor"))?;
    if !valid_offsets(&units(text), request.offset, request.offset) {
        return Err(Failure("invalid_anchor"));
    }
    if expected == i32::MAX {
        return Ok(Save::Conflict);
    }
    Ok(Save::Write(Checkpoint {
        href: request.href.clone(),
        offset: request.offset,
        revision: expected + 1,
        saved_by: device_label(request.device.as_deref()),
        saved_at: None,
    }))
}

/// `openedCheckpoint`: the place a device opens at. `ours` when `place`, the place saved most recently here or in
/// Kavita's reader, is ours or there is none; otherwise that place with this device's revision, so the next save
/// still checks it.
pub fn opened_checkpoint(ours: Option<Checkpoint>, place: Option<&ReadPlace>) -> Option<Checkpoint> {
    match (ours, place) {
        (ours, None) => ours,
        (Some(ours), Some(place)) if ours.href == place.href && ours.offset == place.offset => Some(ours),
        (ours, Some(place)) => Some(Checkpoint {
            href: place.href.clone(),
            offset: place.offset,
            revision: ours.map_or(0, |c| c.revision),
            saved_by: None,
            saved_at: None,
        }),
    }
}

/// `readCheckpoint`'s answer: the reader's own place `ours`, or Kavita's (`theirs`, from
/// [`super::kavita::kavita_place_from`]) when Kavita saved later in another section.
pub fn opening_checkpoint(ours: Option<Checkpoint>, theirs: Option<ReadPlace>) -> Option<Checkpoint> {
    let mine = ours
        .as_ref()
        .map(|c| our_place(&c.href, c.offset, c.saved_at.unwrap_or(0)));
    let place = latest_place(mine, theirs);
    opened_checkpoint(ours, place.as_ref())
}
