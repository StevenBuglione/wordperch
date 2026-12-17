//! `TIFFImageReader` (JDK 17) as far as `getWidth(0)` reads: the header, the first IFD's fields that the baseline
//! tag set knows (each checked for its type and count, and read where it lies), and the checks
//! `initializeFromMetadata` makes of them. A picture missing its width or length and holding an old-style JPEG
//! is sized from that JPEG by Java; here it is not sized (documented).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "Java's (int) casts of TIFF values"
)]

use std::collections::BTreeMap;

use super::{Failed, Input, Read};

/// Baseline tags: number, the types it takes (`1 << type`), and its fixed count (-1: any).
const TAGS: [(u16, u16, i32); 76] = [
    (254, 16, 1),
    (255, 8, 1),
    (256, 24, 1),
    (257, 24, 1),
    (258, 8, -1),
    (259, 8, 1),
    (262, 8, 1),
    (263, 8, 1),
    (264, 8, 1),
    (265, 8, 1),
    (266, 8, 1),
    (269, 4, -1),
    (270, 4, -1),
    (271, 4, -1),
    (272, 4, -1),
    (273, 24, -1),
    (274, 8, 1),
    (277, 8, 1),
    (278, 24, 1),
    (279, 24, -1),
    (280, 8, -1),
    (281, 8, -1),
    (282, 32, 1),
    (283, 32, 1),
    (284, 8, 1),
    (285, 4, -1),
    (286, 32, 1),
    (287, 32, 1),
    (288, 16, -1),
    (289, 16, -1),
    (290, 8, 1),
    (291, 8, -1),
    (292, 16, 1),
    (293, 16, 1),
    (296, 8, 1),
    (297, 8, -1),
    (301, 8, -1),
    (305, 4, -1),
    (306, 4, 20),
    (315, 4, -1),
    (316, 4, -1),
    (317, 8, 1),
    (318, 32, 2),
    (319, 32, 6),
    (320, 8, -1),
    (321, 8, 2),
    (322, 24, 1),
    (323, 24, 1),
    (324, 16, -1),
    (325, 24, -1),
    (332, 8, 1),
    (333, 4, -1),
    (334, 8, 1),
    (336, 10, -1),
    (337, 4, -1),
    (338, 8, -1),
    (339, 8, -1),
    (340, 8058, -1),
    (341, 8058, -1),
    (342, 8, 6),
    (347, 128, -1),
    (512, 8, 1),
    (513, 16, 1),
    (514, 16, 1),
    (515, 8, 1),
    (517, 8, -1),
    (518, 8, -1),
    (519, 16, -1),
    (520, 16, -1),
    (521, 16, -1),
    (529, 32, 3),
    (530, 8, 2),
    (531, 8, 1),
    (532, 32, -1),
    (33432, 4, -1),
    (34675, 128, -1),
];

/// `TIFFTag.getSizeOfType`, for types 1 to 13.
const SIZES: [u64; 14] = [0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4];
const ASCII: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;

/// A field as read: its type, its value count, and its first values (as `getAsInt` gives them, for SHORT and LONG).
#[derive(Debug, Clone)]
struct Field {
    count: u64,
    values: Vec<i32>,
}

impl Field {
    fn int(&self, index: usize) -> Read<i32> {
        self.values.get(index).copied().ok_or(Failed)
    }
}

/// `readFieldValue`: the values, which must all be there. Only SHORT and LONG values are kept.
fn values(input: &mut Input<'_>, kind: u16, count: u64) -> Read<Field> {
    let length = if kind == ASCII { count.min(0xFFFF) } else { count };
    let bytes = input.bytes(length * SIZES[usize::from(kind)])?;
    let mut field = Field {
        count,
        values: Vec::new(),
    };
    if kind == SHORT {
        let mut values = Input::new(bytes);
        values.set_big_endian(input.big_endian);
        field.values = (0..count.min(4096))
            .map(|_| values.u16().map(i32::from))
            .collect::<Read<_>>()?;
    } else if kind == LONG {
        let mut values = Input::new(bytes);
        values.set_big_endian(input.big_endian);
        field.values = (0..count.min(4096))
            .map(|_| values.u32().map(|v| v as i32))
            .collect::<Read<_>>()?;
    } else if matches!(kind, 5 | 10) && count == 0 {
        return Err(Failed);
    }
    Ok(field)
}

/// `TIFFIFD.initialize` for the first IFD, with no stream length: fields whose values don't fit in an entry are
/// read after the entries, at their offsets. The last field with a number is the one kept.
fn fields(input: &mut Input<'_>) -> Read<BTreeMap<u16, Field>> {
    let mut deferred = Vec::new();
    let mut found = Vec::new();
    for _ in 0..input.u16()? {
        let number = input.u16()?;
        let kind = input.u16()?;
        if !(1..=13).contains(&kind) {
            input.skip(4)?;
            continue;
        }
        let count = u64::from(input.u32()?);
        let tag = TAGS.iter().find(|t| t.0 == number);
        let Some(&(_, _, expected)) = tag.filter(|t| t.1 & (1 << kind) != 0 && i32::try_from(count).is_ok()) else {
            input.skip(4)?;
            continue;
        };
        if expected > 0 && Ok(count) != u64::try_from(expected) {
            return Err(Failed);
        }
        let length = if kind == ASCII { count.min(0xFFFF) } else { count } * SIZES[usize::from(kind)];
        if count * SIZES[usize::from(kind)] > i32::MAX as u64 {
            input.skip(4)?;
            continue;
        }
        if length > 4 {
            deferred.push((found.len(), u64::from(input.u32()?)));
            found.push((number, kind, count, None));
        } else {
            let field = values(input, kind, count)?;
            input.skip(4 - length as i64)?;
            found.push((number, kind, count, Some(field)));
        }
    }
    for (index, offset) in deferred {
        let (_, kind, count, _) = found[index];
        input.seek(offset as i64)?;
        found[index].3 = Some(values(input, kind, count)?);
    }
    Ok(found.into_iter().filter_map(|(n, _, _, f)| f.map(|f| (n, f))).collect())
}

/// `initializeFromMetadata`'s checks, then the width and length.
fn size_of(fields: &BTreeMap<u16, Field>) -> Read<(i32, i32)> {
    let width = fields.get(&256).map(|f| f.int(0)).transpose()?;
    let height = fields.get(&257).map(|f| f.int(0)).transpose()?;
    let samples = fields.get(&277).map(|f| f.int(0)).transpose()?;
    let missing = width.is_none() || height.is_none() || samples.is_none();
    if missing && fields.contains_key(&513) {
        return Err(Failed);
    }
    let samples = samples.unwrap_or(1);
    if !(1..=1024).contains(&samples) {
        return Err(Failed);
    }
    let samples = usize::try_from(samples).map_err(|_| Failed)?;
    let per_sample = |number: u16| -> Read<Vec<i32>> {
        let Some(field) = fields.get(&number) else {
            return Ok(Vec::new());
        };
        if field.count == samples as u64 {
            (0..samples).map(|i| field.int(i)).collect()
        } else {
            Ok(vec![field.int(0)?])
        }
    };
    per_sample(339)?;
    if per_sample(258)?.iter().any(|bits| *bits > 64) {
        return Err(Failed);
    }
    Ok((width.unwrap_or(0), height.unwrap_or(0)))
}

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let mut input = Input::new(data);
    let order = input.u16()?;
    input.set_big_endian(order == 0x4D4D);
    input.u16()?;
    let offset = input.u32()?;
    input.seek(i64::from(offset))?;
    size_of(&fields(&mut input)?)
}
