use super::anchor::valid_offsets;
use super::kavita::{ReadPlace, latest_place, our_place};
use super::{Failure, units};
use crate::utf16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub href: String,
    pub offset: i32,
    pub revision: i32,
    pub saved_by: Option<String>,
    pub saved_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRequest {
    pub href: String,
    pub offset: i32,
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub edition: String,
    pub href: String,
    pub offset: i32,
    pub expected_revision: i32,
    pub revision: i32,
}

pub fn device_label(name: Option<&str>) -> Option<String> {
    let name = utf16::trim(name?);
    let fits = !name.is_empty() && utf16::utf16_len(name) <= 60 && !name.chars().any(utf16::is_iso_control);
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Save {
    Replayed(Checkpoint),
    Write(Checkpoint),
    Stale,
    Conflict,
}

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

pub fn opening_checkpoint(ours: Option<Checkpoint>, theirs: Option<ReadPlace>) -> Option<Checkpoint> {
    let mine = ours
        .as_ref()
        .map(|c| our_place(&c.href, c.offset, c.saved_at.unwrap_or(0)));
    let place = latest_place(mine, theirs);
    opened_checkpoint(ours, place.as_ref())
}
