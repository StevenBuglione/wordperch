//! A raw DEFLATE stream inflated as the JDK's `Inflater(nowrap = true)` inflates it under `ZipInputStream`, which is
//! zlib's `inflate`: the same codes accepted (a complete set, or a single one-bit code, or none at all), the same
//! checks in the same order, and the same message for each (`invalid block type`, `invalid distance too far back`…).
//! The input runs to the end of the upload, not of the entry, as Java's stream feeds it; running out of it is
//! `InflaterInputStream`'s `Unexpected end of ZLIB input stream`.
//!
//! Bits are taken a byte at a time, as zlib pulls them, so a stream ends after the byte that holds its last bit.

/// Why inflating stopped short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// zlib's `Z_DATA_ERROR`, with its message (`DataFormatException`, rethrown as a `ZipException`).
    Corrupt(&'static str),
    /// The input ran out first.
    Eof,
}

/// How inflating ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// The final block ended, having used this many bytes of input.
    Stream(usize),
    /// The output reached what the reader asked for, and nothing more was read.
    Full,
}

/// Where the output goes: counted and checksummed; held whole up to `keep` bytes for the entry being read, or only
/// the last 32 KiB that back-references may reach for one being stepped over.
pub(crate) struct Output {
    bytes: Vec<u8>,
    dropped: u64,
    crc: crc32fast::Hasher,
    keep: Option<usize>,
}

/// How far back a reference may reach, and so what an entry being stepped over keeps.
const WINDOW: usize = 32 << 10;

impl Output {
    pub(crate) fn new(keep: Option<usize>) -> Self {
        Self {
            bytes: Vec::new(),
            dropped: 0,
            crc: crc32fast::Hasher::new(),
            keep,
        }
    }

    fn full(&self) -> bool {
        self.keep.is_some_and(|keep| self.bytes.len() >= keep)
    }

    /// Every byte written so far (`getBytesWritten`).
    pub(crate) fn total(&self) -> u64 {
        self.dropped + self.bytes.len() as u64
    }

    fn push(&mut self, byte: u8) {
        self.bytes.push(byte);
        if self.keep.is_none() && self.bytes.len() >= 32 * WINDOW {
            let cut = self.bytes.len() - WINDOW;
            self.crc.update(&self.bytes[..cut]);
            self.bytes.drain(..cut);
            self.dropped += cut as u64;
        }
    }

    /// A back-reference, refused where it reaches before the stream's first byte.
    fn copy(&mut self, distance: usize, length: usize) -> Result<(), Halt> {
        if distance as u64 > self.total() {
            return Err(Halt::Corrupt("invalid distance too far back"));
        }
        for _ in 0..length {
            let byte = self.bytes[self.bytes.len() - distance];
            self.push(byte);
            if self.full() {
                break;
            }
        }
        Ok(())
    }

    /// The bytes kept and the CRC-32 of everything written.
    pub(crate) fn finish(mut self) -> (Vec<u8>, u32) {
        self.crc.update(&self.bytes);
        (self.bytes, self.crc.finalize())
    }
}

/// The input as zlib's bit buffer reads it: least significant bit first, a byte pulled only when a bit is needed.
struct Bits<'a> {
    input: &'a [u8],
    at: usize,
    hold: u64,
    count: u32,
}

impl Bits<'_> {
    /// `NEEDBITS(n)`.
    fn need(&mut self, n: u32) -> Result<(), Halt> {
        while self.count < n {
            let byte = self.input.get(self.at).ok_or(Halt::Eof)?;
            self.hold |= u64::from(*byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
        Ok(())
    }

    /// `BITS(n)` then `DROPBITS(n)`, the bits already there.
    fn take(&mut self, n: u32) -> usize {
        let value = self.hold & ((1 << n) - 1);
        self.hold >>= n;
        self.count -= n;
        usize::try_from(value).unwrap_or_default()
    }

    fn read(&mut self, n: u32) -> Result<usize, Halt> {
        self.need(n)?;
        Ok(self.take(n))
    }
}

/// Which table `inflate_table` builds, which decides the incomplete sets it takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Codes,
    Lens,
    Dists,
}

/// A canonical Huffman code: how many codes each length has, and the symbols in code order.
struct Code {
    count: [usize; 16],
    symbols: Vec<usize>,
    longest: usize,
}

impl Code {
    /// `inflate_table`: `None` for a set it refuses (over-subscribed, or incomplete beyond a single one-bit code, or
    /// incomplete at all for the code-length code).
    fn build(lengths: &[usize], kind: Kind) -> Option<Self> {
        let mut count = [0; 16];
        for &length in lengths {
            count[length] += 1;
        }
        let longest = (1..16).rev().find(|&l| count[l] > 0).unwrap_or(0);
        let mut left: isize = 1;
        for &n in &count[1..] {
            left = (left << 1) - isize::try_from(n).ok()?;
            if left < 0 {
                return None;
            }
        }
        if longest > 0 && left > 0 && (kind == Kind::Codes || longest != 1) {
            return None;
        }
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] > 0).collect();
        symbols.sort_by_key(|&s| lengths[s]);
        Some(Self {
            count,
            symbols,
            longest,
        })
    }

    /// The next symbol, or `None` for bits no code has. A set with no codes takes one bit and finds nothing, as
    /// zlib's table for it does.
    fn decode(&self, bits: &mut Bits<'_>) -> Result<Option<usize>, Halt> {
        if self.longest == 0 {
            bits.read(1)?;
            return Ok(None);
        }
        let (mut code, mut first, mut index) = (0, 0, 0);
        for length in 1..=self.longest {
            code |= bits.read(1)?;
            let count = self.count[length];
            if code < first + count {
                return Ok(Some(self.symbols[index + code - first]));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Ok(None)
    }
}

const LENGTH_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];
/// The order the code-length code's lengths come in.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// `input`'s raw DEFLATE stream written to `out`: how it ended, or why it stopped.
pub(crate) fn inflate(input: &[u8], out: &mut Output) -> Result<End, Halt> {
    let mut bits = Bits {
        input,
        at: 0,
        hold: 0,
        count: 0,
    };
    loop {
        let last = bits.read(1)? == 1;
        let full = match bits.read(2)? {
            0 => stored(&mut bits, out)?,
            1 => fixed(&mut bits, out)?,
            2 => {
                let (lengths, distances) = dynamic(&mut bits)?;
                codes(&mut bits, out, &lengths, &distances)?
            }
            _ => return Err(Halt::Corrupt("invalid block type")),
        };
        if full {
            return Ok(End::Full);
        }
        if last {
            return Ok(End::Stream(bits.at));
        }
    }
}

/// A stored block: its length and the length's complement, then its bytes.
fn stored(bits: &mut Bits<'_>, out: &mut Output) -> Result<bool, Halt> {
    let skip = bits.count % 8;
    bits.take(skip);
    let length = bits.read(16)?;
    if length != bits.read(16)? ^ 0xffff {
        return Err(Halt::Corrupt("invalid stored block lengths"));
    }
    for _ in 0..length {
        out.push(u8::try_from(bits.read(8)?).unwrap_or_default());
        if out.full() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn fixed(bits: &mut Bits<'_>, out: &mut Output) -> Result<bool, Halt> {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    let lengths = Code::build(&lengths, Kind::Lens).ok_or(Halt::Corrupt("invalid literal/lengths set"))?;
    let distances = Code::build(&[5; 32], Kind::Dists).ok_or(Halt::Corrupt("invalid distances set"))?;
    codes(bits, out, &lengths, &distances)
}

/// A dynamic block's header (zlib's `TABLE`, `LENLENS` and `CODELENS`): its literal/length and distance codes.
fn dynamic(bits: &mut Bits<'_>) -> Result<(Code, Code), Halt> {
    bits.need(14)?;
    let (literals, distances, lengths) = (bits.take(5) + 257, bits.take(5) + 1, bits.take(4) + 4);
    if literals > 286 || distances > 30 {
        return Err(Halt::Corrupt("too many length or distance symbols"));
    }
    let mut code_lengths = [0; 19];
    for &symbol in &ORDER[..lengths] {
        code_lengths[symbol] = bits.read(3)?;
    }
    let code = Code::build(&code_lengths, Kind::Codes).ok_or(Halt::Corrupt("invalid code lengths set"))?;
    let repeat = Halt::Corrupt("invalid bit length repeat");
    let mut lens = vec![0; literals + distances];
    let mut have = 0;
    while have < lens.len() {
        let symbol = code.decode(bits)?.unwrap_or(0);
        if symbol < 16 {
            lens[have] = symbol;
            have += 1;
            continue;
        }
        let (length, copy) = match symbol {
            16 => {
                bits.need(2)?;
                let previous = *lens[..have].last().ok_or(repeat)?;
                (previous, 3 + bits.take(2))
            }
            17 => (0, 3 + bits.read(3)?),
            _ => (0, 11 + bits.read(7)?),
        };
        if have + copy > lens.len() {
            return Err(repeat);
        }
        lens[have..have + copy].fill(length);
        have += copy;
    }
    if lens[256] == 0 {
        return Err(Halt::Corrupt("invalid code -- missing end-of-block"));
    }
    let lengths = Code::build(&lens[..literals], Kind::Lens).ok_or(Halt::Corrupt("invalid literal/lengths set"))?;
    let distances = Code::build(&lens[literals..], Kind::Dists).ok_or(Halt::Corrupt("invalid distances set"))?;
    Ok((lengths, distances))
}

/// A block's literals and back-references up to its end-of-block code; `true` once the output is full.
fn codes(bits: &mut Bits<'_>, out: &mut Output, lengths: &Code, distances: &Code) -> Result<bool, Halt> {
    loop {
        let symbol = match lengths.decode(bits)? {
            Some(symbol) if symbol < 256 => {
                out.push(u8::try_from(symbol).unwrap_or_default());
                if out.full() {
                    return Ok(true);
                }
                continue;
            }
            Some(256) => return Ok(false),
            Some(symbol) if symbol < 286 => symbol - 257,
            _ => return Err(Halt::Corrupt("invalid literal/length code")),
        };
        let length = LENGTH_BASE[symbol] + bits.read(LENGTH_EXTRA[symbol])?;
        let code = match distances.decode(bits)? {
            Some(code) if code < 30 => code,
            _ => return Err(Halt::Corrupt("invalid distance code")),
        };
        let distance = DISTANCE_BASE[code] + bits.read(DISTANCE_EXTRA[code])?;
        out.copy(distance, length)?;
        if out.full() {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests;
