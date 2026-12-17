//! Resource-local UTF-16 offsets (`shared/core` `Anchor.kt`): a seek or an annotation may start and end only between
//! two characters, never inside a surrogate pair. Pinned by `tests/fixtures/reading.json` `anchors` and `invalidOffsets`.

use super::{at, units};
use crate::kotlin;

/// `validOffsets`: `start..end` is a half-open range in `text` whose ends both fall between characters.
pub fn valid_offsets(text: &[u16], start: i32, end: i32) -> bool {
    let (Ok(from), Ok(to)) = (usize::try_from(start), usize::try_from(end)) else {
        return false;
    };
    from <= to && to <= text.len() && boundary(text, from) && boundary(text, to)
}

fn boundary(text: &[u16], at: usize) -> bool {
    at == 0 || at == text.len() || !((0xD800..=0xDBFF).contains(&text[at - 1]) && (0xDC00..=0xDFFF).contains(&text[at]))
}

/// Kotlin's `Double.toInt()`: towards zero, saturating, NaN as 0. Rust's `as` does the same.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin's toInt() saturates as `as` does")]
fn to_int(value: f64) -> i32 {
    value as i32
}

/// `anchorQuote`: the exact text between two offsets, or `None` when either is not a whole number or not a valid
/// boundary. The caller resolves the edition and section first.
pub fn anchor_quote(text: &str, start: f64, end: f64) -> Option<String> {
    #[expect(clippy::float_cmp, reason = "Kotlin compares the Double with its Int exactly")]
    let whole = |value: f64| f64::from(to_int(value)) == value;
    if !whole(start) || !whole(end) {
        return None;
    }
    let text = units(text);
    let (from, to) = (to_int(start), to_int(end));
    valid_offsets(&text, from, to).then(|| kotlin::from_units(&text[at(from)..at(to)]))
}
