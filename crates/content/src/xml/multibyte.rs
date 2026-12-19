use std::io::Read;
use std::sync::OnceLock;

use encoding_rs::{BIG5, EUC_JP, EUC_KR, Encoding, GB18030, GBK, SHIFT_JIS};

mod iso2022;
mod tables;

use iso2022::Iso2022;

const REPLACEMENT: u16 = 0xFFFD;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Charset {
    ShiftJis,
    Windows31j,
    EucJp,
    EucKr,
    Gb2312,
    Gbk,
    Gb18030,
    Big5,
    Iso2022Jp,
    Iso2022Kr,
    Iso2022Cn,
    Jis0208,
    Jis0212,
}

impl Charset {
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

enum Step {
    Char(u16, usize),
    Pair(u16, u16),
    Shift(usize),
    Bad(usize),
    Short,
}

pub(crate) fn decode(charset: Charset, bytes: &[u8]) -> String {
    let mut out: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut iso = Iso2022::default();
    let mut at = 0;
    while let Some(rest @ [_, ..]) = bytes.get(at..) {
        let step = match charset {
            Charset::EucJp => euc_jp(rest),
            Charset::Gb18030 => gb18030(rest),
            Charset::Iso2022Jp => iso.jp(rest),
            Charset::Iso2022Kr => iso.kr(rest),
            Charset::Iso2022Cn => iso.cn(rest),
            Charset::ShiftJis
            | Charset::Windows31j
            | Charset::EucKr
            | Charset::Gb2312
            | Charset::Gbk
            | Charset::Big5
            | Charset::Jis0208
            | Charset::Jis0212 => double_byte(&DoubleByte::of(charset), rest),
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

struct DoubleByte {
    pairs: &'static [u16],
    lead: fn(u8) -> bool,
    kana: bool,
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
            Charset::Jis0208
            | Charset::EucJp
            | Charset::Gb18030
            | Charset::Iso2022Jp
            | Charset::Iso2022Kr
            | Charset::Iso2022Cn => (Table::Jis0208, |_| true, false, true),
        };
        Self {
            pairs: pairs.get(),
            lead,
            kana,
            dbcs_only,
        }
    }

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

fn lookup(pairs: &[u16], b1: u8, b2: u8) -> u16 {
    pairs.get(key(b1, b2)).copied().unwrap_or(REPLACEMENT)
}

fn double_byte(db: &DoubleByte, rest: &[u8]) -> Step {
    let &[b1, ..] = rest else {
        return Step::Short;
    };
    let single = db.single(b1);
    if single != REPLACEMENT {
        return Step::Char(single, 1);
    }
    let Some(&b2) = rest.get(1) else {
        return Step::Short;
    };
    let c = lookup(db.pairs, b1, b2);
    if c != REPLACEMENT {
        return Step::Char(c, 2);
    }
    if db.dbcs_only || ((db.lead)(b1) && !(db.lead)(b2) && db.single(b2) == REPLACEMENT) {
        Step::Bad(2)
    } else {
        Step::Bad(1)
    }
}

fn jis(table: Table, b1: i32, b2: i32) -> u16 {
    match (u8::try_from(b1), u8::try_from(b2)) {
        (Ok(b1), Ok(b2)) => table.pair(b1, b2),
        _ => REPLACEMENT,
    }
}

fn euc_jp(rest: &[u8]) -> Step {
    let &[b1, ..] = rest else {
        return Step::Short;
    };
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

fn gb18030(rest: &[u8]) -> Step {
    let &[b1, ..] = rest else {
        return Step::Short;
    };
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
        _ => Step::Char(Table::Gb18030.pair(b1, b2), 2),
    }
}

fn gb18030_bmp(offset: u32, bytes: [u8; 4]) -> u16 {
    let runs = tables::GB18030_QUADS;
    let found = runs
        .partition_point(|&(start, _, _)| start <= offset)
        .checked_sub(1)
        .and_then(|at| runs.get(at));
    if let Some(&(start, len, first)) = found
        && offset < start + u32::from(len)
    {
        return counted(first, offset - start);
    }
    base(GB18030, &bytes)
}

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

fn counted(first: u16, i: u32) -> u16 {
    if first == REPLACEMENT {
        first
    } else {
        u16::try_from(u32::from(first) + i).unwrap_or(REPLACEMENT)
    }
}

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
        let [
            shift_jis,
            windows31j,
            big5,
            euc_kr,
            gb2312,
            gbk,
            gb18030,
            jis0208,
            jis0212,
        ] = &TABLES;
        let slot = match self {
            Self::ShiftJis => shift_jis,
            Self::Windows31j => windows31j,
            Self::Big5 => big5,
            Self::EucKr => euc_kr,
            Self::Gb2312 => gb2312,
            Self::Gbk => gbk,
            Self::Gb18030 => gb18030,
            Self::Jis0208 => jis0208,
            Self::Jis0212 => jis0212,
        };
        slot.get_or_init(|| self.build())
    }

    fn pair(self, b1: u8, b2: u8) -> u16 {
        lookup(self.get(), b1, b2)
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
                    Self::ShiftJis
                    | Self::Windows31j
                    | Self::Big5
                    | Self::EucKr
                    | Self::Gb2312
                    | Self::Gbk
                    | Self::Gb18030 => base(encoding, &[b1, b2]),
                }
            })
            .collect();
        for &(start, len, first) in runs {
            count_run(&mut pairs, start, len, first);
        }
        pairs.into_boxed_slice()
    }
}

fn count_run(pairs: &mut [u16], start: u32, len: u16, first: u16) {
    for i in 0..u32::from(len) {
        if let Some(slot) = usize::try_from(start + i).ok().and_then(|at| pairs.get_mut(at)) {
            *slot = counted(first, i);
        }
    }
}

fn cns(plane: usize, b1: u8, b2: u8) -> u16 {
    static PLANES: OnceLock<Box<[u16]>> = OnceLock::new();
    let planes = PLANES.get_or_init(cns_planes);
    if (0xA1..=0xFE).contains(&b1) && (0xA1..=0xFE).contains(&b2) {
        planes
            .get(plane * 94 * 94 + usize::from(b1 - 0xA1) * 94 + usize::from(b2 - 0xA1))
            .copied()
            .unwrap_or(REPLACEMENT)
    } else {
        REPLACEMENT
    }
}

fn cns_planes() -> Box<[u16]> {
    let mut planes = vec![REPLACEMENT; 3 * 94 * 94];
    let mut raw = Vec::new();
    if flate2::read::DeflateDecoder::new(&include_bytes!("multibyte/cns11643.bin")[..])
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
            if (0xA1..=0xFE).contains(&b1)
                && (0xA1..=0xFE).contains(&b2)
                && let Some(slot) =
                    planes.get_mut(plane * 94 * 94 + usize::from(b1 - 0xA1) * 94 + usize::from(b2 - 0xA1))
            {
                *slot = u16::try_from(c).unwrap_or(REPLACEMENT);
            }
        }
    }
    planes.into_boxed_slice()
}
