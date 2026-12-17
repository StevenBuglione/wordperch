//! The multi-byte Java charsets Xerces reads a document in, decoded as an `InputStreamReader` decodes them: every
//! malformed or unmappable sequence replaced with one U+FFFD, and what is left at the end, if it is too short to be
//! a character, with one more.
//!
//! The mappings are `encoding_rs`'s, corrected where JDK 17 differs ([`tables`], generated from the JDK's own
//! tables); the CNS 11643 planes ISO-2022-CN uses, which `encoding_rs` lacks, are the JDK's (`cns11643.bin`). The decoding
//! rules are ports of the JDK's decoders (`DoubleByte.Decoder`, `EUC_JP`, `GB18030`, `ISO2022_JP`, `ISO2022_KR`,
//! `ISO2022_CN`): how many bytes a bad sequence takes decides what follows it.

use std::io::Read;
use std::sync::OnceLock;

use encoding_rs::{BIG5, EUC_JP, EUC_KR, Encoding, GB18030, GBK, SHIFT_JIS};

mod tables;

const REPLACEMENT: u16 = 0xFFFD;

/// A multi-byte Java charset, by what decodes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Charset {
    /// `Shift_JIS` (`SJIS`).
    ShiftJis,
    /// `windows-31j` (`MS932`).
    Windows31j,
    /// `EUC-JP` (`EUCJIS`).
    EucJp,
    /// `EUC-KR` (`KSC5601`, `KS_C_5601-1987`).
    EucKr,
    /// `GB2312` (`EUC_CN`).
    Gb2312,
    Gbk,
    Gb18030,
    Big5,
    /// `ISO-2022-JP` (`JIS`).
    Iso2022Jp,
    Iso2022Kr,
    Iso2022Cn,
    /// `x-JIS0208`: JIS X 0208 alone, two 7-bit bytes a character.
    Jis0208,
    /// `JIS_X0212-1990`.
    Jis0212,
}

impl Charset {
    /// The decoder for a Java charset's canonical name.
    pub(crate) fn java(canonical: &str) -> Option<Self> {
        Some(match canonical {
            "Shift_JIS" => Self::ShiftJis,
            "windows-31j" => Self::Windows31j,
            "EUC-JP" => Self::EucJp,
            "EUC-KR" => Self::EucKr,
            "GB2312" => Self::Gb2312,
            "GBK" => Self::Gbk,
            "GB18030" => Self::Gb18030,
            "Big5" => Self::Big5,
            "ISO-2022-JP" => Self::Iso2022Jp,
            "ISO-2022-KR" => Self::Iso2022Kr,
            "ISO-2022-CN" => Self::Iso2022Cn,
            "x-JIS0208" => Self::Jis0208,
            "JIS_X0212-1990" => Self::Jis0212,
            _ => return None,
        })
    }
}

/// One step of a decoder over what is left of the input.
enum Step {
    /// A character, and the bytes it took.
    Char(u16, usize),
    /// A supplementary character (GB18030's four bytes).
    Pair(u16, u16),
    /// A change of state that writes nothing.
    Shift(usize),
    /// A malformed or unmappable sequence of this many bytes: one U+FFFD.
    Bad(usize),
    /// Too few bytes for the character they start; at the end of the input, one U+FFFD for all of them.
    Short,
}

/// `bytes` decoded by `charset`.
pub(crate) fn decode(charset: Charset, bytes: &[u8]) -> String {
    let mut out: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut iso = Iso2022::default();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let step = match charset {
            Charset::EucJp => euc_jp(rest),
            Charset::Gb18030 => gb18030(rest),
            Charset::Iso2022Jp => iso.jp(rest),
            Charset::Iso2022Kr => iso.kr(rest),
            Charset::Iso2022Cn => iso.cn(rest),
            _ => double_byte(&DoubleByte::of(charset), rest),
        };
        match step {
            Step::Char(c, n) => {
                out.push(c);
                at += n;
            }
            Step::Pair(high, low) => {
                out.extend([high, low]);
                at += 4;
            }
            Step::Shift(n) => at += n,
            Step::Bad(n) => {
                out.push(REPLACEMENT);
                at += n;
            }
            Step::Short => {
                out.push(REPLACEMENT);
                break;
            }
        }
    }
    String::from_utf16_lossy(&out)
}

/// A `DoubleByte.Decoder`'s tables and ranges.
struct DoubleByte {
    /// Each pair's character, keyed `b1 << 8 | b2`; U+FFFD where it has none.
    pairs: &'static [u16],
    /// The bytes that start a pair (a row with any character).
    lead: fn(u8) -> bool,
    /// `Shift_JIS` and `windows-31j` read 0xA1–0xDF alone, as half-width katakana.
    kana: bool,
    /// `Decoder_DBCSONLY`: no byte stands alone, and a bad pair is always both bytes.
    dbcs_only: bool,
}

impl DoubleByte {
    fn of(charset: Charset) -> Self {
        let (pairs, lead, kana, dbcs_only): (_, fn(u8) -> bool, _, _) = match charset {
            Charset::ShiftJis => (
                Table::ShiftJis,
                |b| matches!(b, 0x81..=0x84 | 0x88..=0x9F | 0xE0..=0xEA),
                true,
                false,
            ),
            Charset::Windows31j => (
                Table::Windows31j,
                |b| matches!(b, 0x81..=0x84 | 0x87..=0x9F | 0xE0..=0xEA | 0xED..=0xEE | 0xF0..=0xFC),
                true,
                false,
            ),
            Charset::Big5 => (Table::Big5, |b| matches!(b, 0xA1..=0xC7 | 0xC9..=0xF9), false, false),
            Charset::EucKr => (
                Table::EucKr,
                |b| matches!(b, 0xA1..=0xAC | 0xB0..=0xC8 | 0xCA..=0xFD),
                false,
                false,
            ),
            Charset::Gb2312 => (Table::Gb2312, |b| matches!(b, 0xA1..=0xA9 | 0xB0..=0xF7), false, false),
            Charset::Gbk => (Table::Gbk, |b| matches!(b, 0x81..=0xFE), false, false),
            Charset::Jis0212 => (Table::Jis0212, |_| true, false, true),
            _ => (Table::Jis0208, |_| true, false, true),
        };
        Self {
            pairs: pairs.get(),
            lead,
            kana,
            dbcs_only,
        }
    }

    /// `b2cSB`: the character of a byte that stands alone, U+FFFD for one that starts a pair (or is bad).
    fn single(&self, b: u8) -> u16 {
        match b {
            _ if self.dbcs_only => REPLACEMENT,
            0..=0x7F => u16::from(b),
            0xA1..=0xDF if self.kana => 0xFF61 + u16::from(b - 0xA1),
            _ => REPLACEMENT,
        }
    }
}

fn key(b1: u8, b2: u8) -> usize {
    usize::from(b1) << 8 | usize::from(b2)
}

/// `DoubleByte.Decoder.decodeArrayLoop` and `crMalformedOrUnmappable`.
fn double_byte(db: &DoubleByte, rest: &[u8]) -> Step {
    let b1 = rest[0];
    let single = db.single(b1);
    if single != REPLACEMENT {
        return Step::Char(single, 1);
    }
    let Some(&b2) = rest.get(1) else {
        return Step::Short;
    };
    let c = db.pairs[key(b1, b2)];
    if c != REPLACEMENT {
        return Step::Char(c, 2);
    }
    // A bad pair takes one byte when the second could start (or be) a character of its own.
    if db.dbcs_only || ((db.lead)(b1) && !(db.lead)(b2) && db.single(b2) == REPLACEMENT) {
        Step::Bad(2)
    } else {
        Step::Bad(1)
    }
}

/// `JIS_X_0208` or `JIS_X_0212` `decodeDouble`, which takes negative bytes as unmapped.
fn jis(table: Table, b1: i32, b2: i32) -> u16 {
    match (u8::try_from(b1), u8::try_from(b2)) {
        (Ok(b1), Ok(b2)) => table.get()[key(b1, b2)],
        _ => REPLACEMENT,
    }
}

/// `EUC_JP.Decoder`: JIS X 0208 in two bytes, half-width katakana after 0x8E, JIS X 0212 after 0x8F.
fn euc_jp(rest: &[u8]) -> Step {
    let b1 = rest[0];
    if b1 < 0x80 {
        return Step::Char(u16::from(b1), 1);
    }
    let (c, n) = if b1 == 0x8F {
        let [_, b2, b3, ..] = *rest else {
            return Step::Short;
        };
        (jis(Table::Jis0212, i32::from(b2) - 0x80, i32::from(b3) - 0x80), 3)
    } else {
        let Some(&b2) = rest.get(1) else {
            return Step::Short;
        };
        let c = match b1 {
            0x8E if (0xA1..=0xDF).contains(&b2) => 0xFF61 + u16::from(b2 - 0xA1),
            0x8E => REPLACEMENT,
            _ => jis(Table::Jis0208, i32::from(b1) - 0x80, i32::from(b2) - 0x80),
        };
        (c, 2)
    };
    if c == REPLACEMENT {
        Step::Bad(n)
    } else {
        Step::Char(c, n)
    }
}

/// `GB18030.Decoder` (GB 18030-2022, the JDK 17 default).
fn gb18030(rest: &[u8]) -> Step {
    let b1 = rest[0];
    match b1 {
        0..=0x7F => return Step::Char(u16::from(b1), 1),
        0x80 | 0xFF => return Step::Bad(1),
        _ => {}
    }
    let Some(&b2) = rest.get(1) else {
        return Step::Short;
    };
    match b2 {
        0..=0x2F => Step::Bad(1),
        0x30..=0x39 => {
            let [_, _, b3, b4, ..] = *rest else {
                return Step::Short;
            };
            if !(0x81..=0xFE).contains(&b3) {
                return Step::Bad(3);
            }
            if !(0x30..=0x39).contains(&b4) {
                return Step::Bad(4);
            }
            let offset = ((u32::from(b1 - 0x81) * 10 + u32::from(b2 - 0x30)) * 126 + u32::from(b3 - 0x81)) * 10
                + u32::from(b4 - 0x30);
            match offset {
                0..=0x99FB => Step::Char(gb18030_bmp(offset, [b1, b2, b3, b4]), 4),
                0x2_E248..0x12_E248 => {
                    let cp = offset - 0x1_E248 - 0x1_0000;
                    let unit = |bits: u32| u16::try_from(bits).unwrap_or(REPLACEMENT);
                    Step::Pair(0xD800 + unit(cp >> 10), 0xDC00 + unit(cp & 0x3FF))
                }
                _ => Step::Bad(4),
            }
        }
        0x3A..=0x3F | 0x7F | 0xFF => Step::Bad(2),
        _ => Step::Char(Table::Gb18030.get()[key(b1, b2)], 2),
    }
}

/// A four-byte GB18030 sequence in the BMP, by its linear offset.
fn gb18030_bmp(offset: u32, bytes: [u8; 4]) -> u16 {
    let runs = tables::GB18030_QUADS;
    if let Some(at) = runs.partition_point(|&(start, _, _)| start <= offset).checked_sub(1) {
        let (start, len, first) = runs[at];
        if offset < start + u32::from(len) {
            return counted(first, offset - start);
        }
    }
    base(GB18030, &bytes)
}

/// What `encoding_rs` makes of `bytes` as one character: U+FFFD for anything else.
fn base(encoding: &'static Encoding, bytes: &[u8]) -> u16 {
    let Some(text) = encoding.decode_without_bom_handling_and_without_replacement(bytes) else {
        return REPLACEMENT;
    };
    let mut units = text.encode_utf16();
    match (units.next(), units.next()) {
        (Some(unit), None) => unit,
        _ => REPLACEMENT,
    }
}

/// The `i`th character of a run of corrections: U+FFFD throughout, or counting up from `first`.
fn counted(first: u16, i: u32) -> u16 {
    if first == REPLACEMENT {
        first
    } else {
        u16::try_from(u32::from(first) + i).unwrap_or(REPLACEMENT)
    }
}

/// A two-byte table, built on first use from `encoding_rs` and the JDK's corrections.
#[derive(Debug, Clone, Copy)]
enum Table {
    ShiftJis,
    Windows31j,
    Big5,
    EucKr,
    Gb2312,
    Gbk,
    Gb18030,
    Jis0208,
    Jis0212,
}

impl Table {
    fn get(self) -> &'static [u16] {
        static TABLES: [OnceLock<Box<[u16]>>; 9] = [const { OnceLock::new() }; 9];
        TABLES[self as usize].get_or_init(|| self.build())
    }

    fn build(self) -> Box<[u16]> {
        let (encoding, runs) = match self {
            Self::ShiftJis => (SHIFT_JIS, tables::SJIS),
            Self::Windows31j => (SHIFT_JIS, tables::MS932),
            Self::Big5 => (BIG5, tables::BIG5),
            Self::EucKr => (EUC_KR, tables::EUC_KR),
            Self::Gb2312 => (GBK, tables::EUC_CN),
            Self::Gbk => (GBK, tables::GBK),
            Self::Gb18030 => (GB18030, tables::GB18030_PAIRS),
            Self::Jis0208 => (EUC_JP, tables::JIS0208),
            Self::Jis0212 => (EUC_JP, tables::JIS0212),
        };
        let mut pairs: Vec<u16> = (0..=0xFFFF_u16)
            .map(|k| {
                let [b1, b2] = k.to_be_bytes();
                let seven = (0x21..=0x7E).contains(&b1) && (0x21..=0x7E).contains(&b2);
                match self {
                    Self::Jis0208 if seven => base(encoding, &[b1 | 0x80, b2 | 0x80]),
                    Self::Jis0212 if seven => base(encoding, &[0x8F, b1 | 0x80, b2 | 0x80]),
                    Self::Jis0208 | Self::Jis0212 => REPLACEMENT,
                    _ => base(encoding, &[b1, b2]),
                }
            })
            .collect();
        for &(start, len, first) in runs {
            for i in 0..u32::from(len) {
                if let Some(slot) = usize::try_from(start + i).ok().and_then(|at| pairs.get_mut(at)) {
                    *slot = counted(first, i);
                }
            }
        }
        pairs.into_boxed_slice()
    }
}

/// CNS 11643 planes 1 to 3, as `EUC_TW.Decoder.decodeSingleOrReplace` reads them: 94 × 94 characters a plane.
fn cns(plane: usize, b1: u8, b2: u8) -> u16 {
    static PLANES: OnceLock<Box<[u16]>> = OnceLock::new();
    let planes = PLANES.get_or_init(cns_planes);
    if (0xA1..=0xFE).contains(&b1) && (0xA1..=0xFE).contains(&b2) {
        planes[plane * 94 * 94 + usize::from(b1 - 0xA1) * 94 + usize::from(b2 - 0xA1)]
    } else {
        REPLACEMENT
    }
}

/// The planes from `cns11643.bin`: for each plane its count, then for each character the change in its key
/// (`b1 << 8 | b2`) and the zigzag change in its character, as varints, the whole deflated.
fn cns_planes() -> Box<[u16]> {
    let mut planes = vec![REPLACEMENT; 3 * 94 * 94];
    let mut raw = Vec::new();
    if flate2::read::DeflateDecoder::new(&include_bytes!("cns11643.bin")[..])
        .read_to_end(&mut raw)
        .is_err()
    {
        return planes.into_boxed_slice();
    }
    let mut bytes = raw.into_iter();
    let mut varint = || {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let b = bytes.next()?;
            value |= u32::from(b & 0x7F) << shift;
            if b < 0x80 {
                return Some(value);
            }
        }
        None
    };
    for plane in 0..3 {
        let (mut key, mut c) = (0u32, 0i64);
        for _ in 0..varint().unwrap_or(0) {
            let (Some(step), Some(delta)) = (varint(), varint()) else {
                break;
            };
            key += step;
            let delta = i64::from(delta);
            c += (delta >> 1) ^ -(delta & 1);
            let [_, _, b1, b2] = key.to_be_bytes();
            if (0xA1..=0xFE).contains(&b1) && (0xA1..=0xFE).contains(&b2) {
                planes[plane * 94 * 94 + usize::from(b1 - 0xA1) * 94 + usize::from(b2 - 0xA1)] =
                    u16::try_from(c).unwrap_or(REPLACEMENT);
            }
        }
    }
    planes.into_boxed_slice()
}

const ESC: u8 = 0x1B;
const SO: u8 = 0x0E;
const SI: u8 = 0x0F;

/// The state of the ISO-2022 decoders.
#[derive(Debug, Default)]
struct Iso2022 {
    /// ISO-2022-JP: the character set in use, and the one SI returns to.
    jp: Jp,
    jp_before_shift: Jp,
    /// ISO-2022-KR and ISO-2022-CN: after SO.
    shifted: bool,
    /// ISO-2022-CN: CNS 11643 plane 1, rather than GB 2312, after SO.
    cns: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Jp {
    #[default]
    Ascii,
    Roman,
    Kana,
    Kanji,
    ShiftOut,
}

impl Iso2022 {
    /// `ISO2022_JP.Decoder`, without JIS X 0212.
    fn jp(&mut self, rest: &[u8]) -> Step {
        let b1 = rest[0];
        if b1 >= 0x80 {
            return Step::Bad(1);
        }
        match b1 {
            ESC => {
                let [_, b2, b3, ..] = *rest else {
                    return Step::Short;
                };
                self.jp = match (b2, b3) {
                    (b'(', b'B') => Jp::Ascii,
                    (b'(', b'J') => Jp::Roman,
                    (b'(', b'I') => Jp::Kana,
                    (b'$', b'@' | b'B') => Jp::Kanji,
                    (b'(' | b'$', _) => return Step::Bad(3),
                    _ => return Step::Bad(2),
                };
                return Step::Shift(3);
            }
            SO => {
                self.jp_before_shift = self.jp;
                self.jp = Jp::ShiftOut;
                return Step::Shift(1);
            }
            SI => {
                self.jp = self.jp_before_shift;
                return Step::Shift(1);
            }
            _ => {}
        }
        match self.jp {
            Jp::Ascii => Step::Char(u16::from(b1), 1),
            Jp::Roman => Step::Char(
                match b1 {
                    0x5C => 0xA5,
                    0x7E => 0x203E,
                    _ => u16::from(b1),
                },
                1,
            ),
            Jp::Kanji => {
                let Some(&b2) = rest.get(1) else {
                    return Step::Short;
                };
                match Table::Jis0208.get()[key(b1, b2)] {
                    REPLACEMENT => Step::Bad(2),
                    c => Step::Char(c, 2),
                }
            }
            Jp::Kana | Jp::ShiftOut if b1 > 0x5F => Step::Bad(1),
            Jp::Kana | Jp::ShiftOut => Step::Char(u16::from(b1) + 0xFF40, 1),
        }
    }

    /// `ISO2022_KR.Decoder`: KS X 1001 after SO, every other byte as Latin-1.
    fn kr(&mut self, rest: &[u8]) -> Step {
        match rest[0] {
            SO | SI => {
                self.shifted = rest[0] == SO;
                Step::Shift(1)
            }
            ESC => match rest {
                [_, b'$', b')', b'C', ..] => Step::Shift(4),
                [_, 0x4E | 0x4F, _, _, ..] => Step::Char(REPLACEMENT, 4),
                [_, _, _, _, ..] => Step::Bad(2),
                _ => Step::Short,
            },
            b1 if !self.shifted => Step::Char(u16::from(b1), 1),
            b1 => match rest.get(1) {
                Some(&b2) => Step::Char(Table::EucKr.get()[key(b1 | 0x80, b2 | 0x80)], 2),
                None => Step::Short,
            },
        }
    }

    /// `ISO2022_CN.Decoder`: GB 2312 or CNS 11643 plane 1 after SO, planes 2 and 3 a character at a time after
    /// SS2 and SS3, every other byte as Latin-1.
    fn cn(&mut self, rest: &[u8]) -> Step {
        match rest[0] {
            SO | SI => {
                self.shifted = rest[0] == SO;
                Step::Shift(1)
            }
            ESC => self.cn_escape(rest),
            b1 if !self.shifted => Step::Char(u16::from(b1), 1),
            b1 => {
                let Some(&b2) = rest.get(1) else {
                    return Step::Short;
                };
                let c = if self.cns {
                    cns(0, b1 | 0x80, b2 | 0x80)
                } else {
                    Table::Gb2312.get()[key(b1 | 0x80, b2 | 0x80)]
                };
                if c == REPLACEMENT {
                    Step::Bad(2)
                } else {
                    Step::Char(c, 2)
                }
            }
        }
    }

    fn cn_escape(&mut self, rest: &[u8]) -> Step {
        // Any escape, even a bad one, returns SO to GB 2312.
        self.cns = false;
        let Some(&b2) = rest.get(1) else {
            return Step::Short;
        };
        match b2 {
            b'$' => {
                let Some(&b3) = rest.get(2) else {
                    return Step::Short;
                };
                match b3 {
                    b'A' => Step::Shift(3),
                    b')' | b'*' | b'+' => {
                        let Some(&b4) = rest.get(3) else {
                            return Step::Short;
                        };
                        match (b3, b4) {
                            (b')', b'A') | (b'*', b'H') | (b'+', b'I') => Step::Shift(4),
                            (b')', b'G') => {
                                self.cns = true;
                                Step::Shift(4)
                            }
                            _ => Step::Bad(4),
                        }
                    }
                    _ => Step::Bad(3),
                }
            }
            0x4E | 0x4F => {
                let [_, _, b3, b4, ..] = *rest else {
                    return Step::Short;
                };
                match cns(usize::from(b2 - 0x4D), b3 | 0x80, b4 | 0x80) {
                    REPLACEMENT => Step::Bad(4),
                    c => Step::Char(c, 4),
                }
            }
            _ => Step::Bad(2),
        }
    }
}
