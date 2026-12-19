use super::{at, units};
use crate::utf16;

pub fn valid_offsets(text: &[u16], start: i32, end: i32) -> bool {
    let (Ok(from), Ok(to)) = (usize::try_from(start), usize::try_from(end)) else {
        return false;
    };
    from <= to && to <= text.len() && boundary(text, from) && boundary(text, to)
}

fn boundary(text: &[u16], at: usize) -> bool {
    at == 0 || at == text.len() || !((0xD800..=0xDBFF).contains(&text[at - 1]) && (0xDC00..=0xDFFF).contains(&text[at]))
}

#[expect(clippy::cast_possible_truncation, reason = "the conversion saturates as `as` does")]
fn to_int(value: f64) -> i32 {
    value as i32
}

pub fn anchor_quote(text: &str, start: f64, end: f64) -> Option<String> {
    #[expect(
        clippy::float_cmp,
        reason = "an offset is whole only when the Double equals its integer exactly"
    )]
    let whole = |value: f64| f64::from(to_int(value)) == value;
    if !whole(start) || !whole(end) {
        return None;
    }
    let text = units(text);
    let (from, to) = (to_int(start), to_int(end));
    valid_offsets(&text, from, to).then(|| utf16::from_units(&text[at(from)..at(to)]))
}
