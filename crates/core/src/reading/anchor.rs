use super::{at, units};
use crate::numeric::Saturate;
use crate::utf16;

pub fn valid_offsets(text: &[u16], start: i32, end: i32) -> bool {
    let (Ok(from), Ok(to)) = (usize::try_from(start), usize::try_from(end)) else {
        return false;
    };
    from <= to && to <= text.len() && boundary(text, from) && boundary(text, to)
}

fn boundary(text: &[u16], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|i| text.get(i));
    let (Some(before), Some(after)) = (before, text.get(at)) else {
        return true;
    };
    !((0xD800..=0xDBFF).contains(before) && (0xDC00..=0xDFFF).contains(after))
}

fn to_int(value: f64) -> i32 {
    Saturate::<i32>::saturate(value)
}

pub fn anchor_quote(text: &str, start: f64, end: f64) -> Option<String> {
    let whole = |value: f64| value.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value);
    if !whole(start) || !whole(end) {
        return None;
    }
    let text = units(text);
    let (from, to) = (to_int(start), to_int(end));
    if !valid_offsets(&text, from, to) {
        return None;
    }
    text.get(at(from)..at(to)).map(utf16::from_units)
}
