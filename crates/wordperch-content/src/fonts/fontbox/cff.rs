//! `FontBox`'s `CFFParser.parse`, run on an OpenType font's `CFF ` table when it opens: the header, the name, top
//! DICT, string and global subroutine indexes, then for each font its charset, encoding or CID font dictionaries,
//! private dictionaries and subroutines. Charstrings are only indexed, never parsed. Only whether it throws counts.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the format's integer arithmetic: its narrowing casts wrap and truncate exactly as `as` does"
)]

use std::collections::HashMap;

use super::stream::{Fail, Read};

/// `DataInputByteArray`: every read past the end throws, and so does moving to or past it.
struct Input<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Input<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    const fn has_remaining(&self) -> bool {
        self.at < self.data.len()
    }

    fn set_position(&mut self, to: i32) -> Read<()> {
        let to = usize::try_from(to).map_err(|_| Fail)?;
        if to >= self.data.len() {
            return Err(Fail);
        }
        self.at = to;
        Ok(())
    }

    fn u8(&mut self) -> Read<i32> {
        let b = *self.data.get(self.at).ok_or(Fail)?;
        self.at += 1;
        Ok(i32::from(b))
    }

    fn u16(&mut self) -> Read<i32> {
        Ok((self.u8()? << 8) | self.u8()?)
    }

    fn int(&mut self) -> Read<i32> {
        let mut value = 0i32;
        for _ in 0..4 {
            value = (value << 8) | self.u8()?;
        }
        Ok(value)
    }

    /// `readLong` in the header search: two unsigned shorts as one `int`.
    fn long(&mut self) -> Read<i32> {
        Ok((self.u16()? << 16) | self.u16()?)
    }

    fn bytes(&mut self, n: i32) -> Read<&'a [u8]> {
        let n = usize::try_from(n).map_err(|_| Fail)?;
        if self.data.len() - self.at < n {
            return Err(Fail);
        }
        let bytes = &self.data[self.at..self.at + n];
        self.at += n;
        Ok(bytes)
    }

    fn off_size(&mut self) -> Read<i32> {
        let size = self.u8()?;
        if (1..=4).contains(&size) { Ok(size) } else { Err(Fail) }
    }
}

/// A DICT operand: `Integer` or `Double`.
#[derive(Debug, Clone, Copy)]
enum Number {
    Int(i32),
    Real(f64),
}

impl Number {
    /// `Number.intValue()`: a real is truncated toward zero and saturates, NaN is 0.
    fn int(self) -> i32 {
        match self {
            Self::Int(i) => i,
            Self::Real(r) => r as i32,
        }
    }
}

/// A DICT: the last entry of each operator `FontBox` knows by name.
#[derive(Default)]
struct Dict(HashMap<&'static str, Vec<Number>>);

impl Dict {
    fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// The entry's operands, when it has any.
    fn operands(&self, name: &str) -> Option<&[Number]> {
        self.0.get(name).map(Vec::as_slice).filter(|o| !o.is_empty())
    }

    fn first(&self, name: &str) -> Option<Number> {
        self.operands(name).map(|o| o[0])
    }
}

pub(crate) fn parse(bytes: &[u8]) -> Read<()> {
    let mut input = header(Input::new(bytes))?;
    let names = index(&mut input)?;
    if names.is_empty() {
        return Err(Fail);
    }
    let top = index(&mut input)?;
    if top.is_empty() {
        return Err(Fail);
    }
    index(&mut input)?;
    index(&mut input)?;
    for i in 0..names.len() {
        font(&mut input, top.get(i).ok_or(Fail)?)?;
    }
    Ok(())
}

/// `skipHeader`: a table that starts like an OpenType font is searched for its own `CFF ` table.
fn header(mut input: Input<'_>) -> Read<Input<'_>> {
    match input.bytes(4)? {
        b"OTTO" => {
            let tables = input.u16()? as i16;
            for _ in 0..3 {
                input.u16()?;
            }
            let mut found = None;
            for _ in 0..tables {
                let tag = input.bytes(4)?;
                let (_, offset, length) = (input.long()?, input.long()?, input.long()?);
                if tag == b"CFF " {
                    input.set_position(offset)?;
                    found = Some(Input::new(input.bytes(length)?));
                    break;
                }
            }
            input = found.ok_or(Fail)?;
        }
        b"ttcf" | b"\0\x01\0\0" => return Err(Fail),
        _ => input.set_position(0)?,
    }
    input.u8()?;
    input.u8()?;
    input.u8()?;
    input.off_size()?;
    Ok(input)
}

/// `readIndexData` (and `readStringIndexData`, which only names its negative-length error): the entries, read
/// one after another for the lengths their offsets give.
fn index<'a>(input: &mut Input<'a>) -> Read<Vec<&'a [u8]>> {
    let count = input.u16()?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let size = input.off_size()?;
    let mut offsets = Vec::with_capacity(count as usize + 1);
    for _ in 0..=count {
        let mut offset = 0i32;
        for _ in 0..size {
            offset = (offset << 8) | input.u8()?;
        }
        if offset > input.data.len() as i32 {
            return Err(Fail);
        }
        offsets.push(offset);
    }
    offsets
        .windows(2)
        .map(|w| input.bytes(w[1].wrapping_sub(w[0])))
        .collect()
}

fn dict(bytes: &[u8]) -> Read<Dict> {
    let mut input = Input::new(bytes);
    let mut dict = Dict::default();
    while input.has_remaining() {
        entry(&mut input, &mut dict)?;
    }
    Ok(dict)
}

/// `readDictData(input, offset, size)`: entries from `offset` while the position is before its (wrapping) end.
fn dict_at(input: &mut Input<'_>, offset: i32, size: i32) -> Read<Dict> {
    let mut dict = Dict::default();
    if size > 0 {
        input.set_position(offset)?;
        let end = offset.wrapping_add(size);
        while (input.at as i32) < end {
            entry(input, &mut dict)?;
        }
    }
    Ok(dict)
}

fn entry(input: &mut Input<'_>, dict: &mut Dict) -> Read<()> {
    let mut operands = Vec::new();
    loop {
        let b0 = input.u8()?;
        let operand = match b0 {
            0..=21 => {
                let b1 = if b0 == 12 { input.u8()? } else { 0 };
                if let Some(name) = operator(b0, b1) {
                    dict.0.insert(name, operands);
                }
                return Ok(());
            }
            28 => i32::from(input.u16()? as i16),
            29 => input.int()?,
            30 => {
                operands.push(Number::Real(real(input)?));
                continue;
            }
            32..=246 => b0 - 139,
            247..=250 => (b0 - 247) * 256 + input.u8()? + 108,
            251..=254 => -(b0 - 251) * 256 - input.u8()? - 108,
            _ => return Err(Fail),
        };
        operands.push(Number::Int(operand));
    }
}

/// The operators whose entries the parser looks up (the others it knows change nothing it checks).
fn operator(b0: i32, b1: i32) -> Option<&'static str> {
    Some(match (b0, b1) {
        (0, _) => "version",
        (1, _) => "Notice",
        (2, _) => "FullName",
        (3, _) => "FamilyName",
        (4, _) => "Weight",
        (12, 0) => "Copyright",
        (12, 7) => "FontMatrix",
        (12, 20) => "SyntheticBase",
        (12, 30) => "ROS",
        (12, 36) => "FDArray",
        (12, 37) => "FDSelect",
        (12, 38) => "FontName",
        (15, _) => "charset",
        (16, _) => "Encoding",
        (17, _) => "CharStrings",
        (18, _) => "Private",
        (19, _) => "Subrs",
        _ => return None,
    })
}

/// `readRealNumber`: nibbles into text (both nibbles of the last byte count), then `Double.valueOf`.
fn real(input: &mut Input<'_>) -> Read<f64> {
    let mut text = String::new();
    let (mut done, mut exponent_missing, mut has_exponent) = (false, false, false);
    while !done {
        let b = input.u8()?;
        for nibble in [b / 16, b % 16] {
            match nibble {
                0..=9 => {
                    text.push(char::from(b'0' + nibble as u8));
                    exponent_missing = false;
                }
                10 => text.push('.'),
                11 | 12 if !has_exponent => {
                    text.push_str(if nibble == 11 { "E" } else { "E-" });
                    exponent_missing = true;
                    has_exponent = true;
                }
                14 => text.push('-'),
                15 => done = true,
                _ => {}
            }
        }
    }
    if exponent_missing {
        text.push('0');
    }
    if text.is_empty() {
        return Ok(0.0);
    }
    java_double(&text).ok_or(Fail)
}

/// `Double.valueOf` on text of digits, `.`, `E` and `-`: a sign, digits with at most one point (at least one
/// digit), then an optional exponent with its own sign and at least one digit.
fn java_double(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    let digits = |i: &mut usize| {
        let start = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - start
    };
    let mut mantissa = digits(&mut i);
    if b.get(i) == Some(&b'.') {
        i += 1;
        mantissa += digits(&mut i);
    }
    if mantissa == 0 {
        return None;
    }
    if b.get(i) == Some(&b'E') {
        i += 1;
        if b.get(i) == Some(&b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return None;
        }
    }
    (i == b.len()).then(|| text.parse().ok()).flatten()
}

/// `readString(sid)`: only a negative SID throws.
fn string(sid: Number) -> Read<()> {
    if sid.int() < 0 { Err(Fail) } else { Ok(()) }
}

fn font(input: &mut Input<'_>, top: &[u8]) -> Read<()> {
    let top = dict(top)?;
    if top.has("SyntheticBase") {
        return Err(Fail);
    }
    let cid = top.has("ROS");
    if let Some(ros) = top.0.get("ROS") {
        if ros.len() < 3 {
            return Err(Fail);
        }
        string(ros[0])?;
        string(ros[1])?;
    }
    for name in ["version", "Notice", "Copyright", "FullName", "FamilyName", "Weight"] {
        if let Some(sid) = top.first(name) {
            string(sid)?;
        }
    }
    input.set_position(top.first("CharStrings").ok_or(Fail)?.int())?;
    let glyphs = index(input)?.len() as i32;
    if let Some(id) = top.first("charset").map(Number::int)
        && (cid || !(0..=2).contains(&id))
        && glyphs > 0
    {
        input.set_position(id)?;
        charset(input, glyphs)?;
    }
    if cid {
        let first_matrix = cid_dicts(input, &top, glyphs)?;
        if let (Some(matrix), Some(private)) = (top.operands("FontMatrix"), first_matrix)
            && (matrix.len() < 6 || private < 6)
        {
            return Err(Fail);
        }
        Ok(())
    } else {
        type1_dicts(input, &top)
    }
}

/// Formats 1 and 2 read the same for CID and named charsets: each range covers its count plus one glyph.
fn charset(input: &mut Input<'_>, glyphs: i32) -> Read<()> {
    let format = input.u8()?;
    let mut gid = 1;
    match format {
        0 => {
            for _ in 1..glyphs {
                input.u16()?;
            }
        }
        1 | 2 => {
            while gid < glyphs {
                input.u16()?;
                let left = if format == 1 { input.u8()? } else { input.u16()? };
                gid += left + 1;
            }
        }
        _ => return Err(Fail),
    }
    Ok(())
}

/// The CID font dictionaries and the FD select; answers the length of the first dictionary's `FontMatrix`.
fn cid_dicts(input: &mut Input<'_>, top: &Dict, glyphs: i32) -> Read<Option<usize>> {
    input.set_position(top.first("FDArray").ok_or(Fail)?.int())?;
    let dicts = index(input)?;
    if dicts.is_empty() {
        return Err(Fail);
    }
    let mut populated = false;
    let mut first_matrix = None;
    for (i, bytes) in dicts.into_iter().enumerate() {
        let font = dict(bytes)?;
        if let Some(sid) = font.first("FontName") {
            string(sid)?;
        }
        if i == 0 {
            first_matrix = font.operands("FontMatrix").map(<[Number]>::len);
        }
        populated |= private(input, &font)?;
    }
    if !populated {
        return Err(Fail);
    }
    input.set_position(top.first("FDSelect").ok_or(Fail)?.int())?;
    match input.u8()? {
        0 => {
            for _ in 0..glyphs {
                input.u8()?;
            }
        }
        3 => {
            for _ in 0..input.u16()? {
                input.u16()?;
                input.u8()?;
            }
            input.u16()?;
        }
        _ => return Err(Fail),
    }
    Ok(first_matrix)
}

/// A font's `Private` entry, its dictionary and local subroutines; false when there is none to read (fewer than
/// two operands).
fn private(input: &mut Input<'_>, font: &Dict) -> Read<bool> {
    let Some(entry) = font.0.get("Private").filter(|e| e.len() >= 2) else {
        return Ok(false);
    };
    let (size, offset) = (entry[0].int(), entry[1].int());
    let private = dict_at(input, offset, size)?;
    if let Some(Number::Int(subrs)) = private.first("Subrs")
        && subrs > 0
    {
        input.set_position(offset.wrapping_add(subrs))?;
        index(input)?;
    }
    Ok(true)
}

fn type1_dicts(input: &mut Input<'_>, top: &Dict) -> Read<()> {
    let encoding = top.first("Encoding").map_or(0, Number::int);
    if encoding != 0 && encoding != 1 {
        input.set_position(encoding)?;
        let format = input.u8()?;
        match format & 0x7F {
            0 => {
                for _ in 0..input.u8()? {
                    input.u8()?;
                }
            }
            1 => {
                for _ in 0..input.u8()? {
                    input.u8()?;
                    input.u8()?;
                }
            }
            _ => return Err(Fail),
        }
        if format & 0x80 != 0 {
            for _ in 0..input.u8()? {
                input.u8()?;
                input.u16()?;
            }
        }
    }
    if private(input, top)? { Ok(()) } else { Err(Fail) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_reals_as_double_value_of() {
        assert_eq!(java_double("1.5"), Some(1.5));
        assert_eq!(java_double("-.5E-0"), Some(-0.5));
        assert_eq!(java_double("5."), Some(5.0));
        assert_eq!(java_double("."), None);
        assert_eq!(java_double("-"), None);
        assert_eq!(java_double("1.2.3"), None);
        assert_eq!(java_double("E5"), None);
        assert_eq!(java_double("1-2"), None);
        assert_eq!(java_double("1E5-"), None);
        let mut input = Input::new(&[0x1F]);
        assert_eq!(real(&mut input), Ok(1.0));
        let mut input = Input::new(&[0xF5]);
        assert_eq!(real(&mut input), Ok(5.0));
        let mut input = Input::new(&[0xBB, 0x1F]);
        assert_eq!(real(&mut input), Err(Fail));
        let mut input = Input::new(&[0x1B, 0xFF]);
        assert_eq!(real(&mut input), Ok(1.0));
    }
}
