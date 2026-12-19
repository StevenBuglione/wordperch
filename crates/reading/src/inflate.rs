#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    Corrupt(&'static str),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Stream(usize),
    Full,
}

pub(crate) struct Output {
    bytes: Vec<u8>,
    dropped: u64,
    crc: crc32fast::Hasher,
    keep: Option<usize>,
}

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

    pub(crate) fn total(&self) -> u64 {
        self.dropped + u64::try_from(self.bytes.len()).unwrap_or(u64::MAX)
    }

    fn push(&mut self, byte: u8) {
        self.bytes.push(byte);
        if self.keep.is_none() && self.bytes.len() >= 32 * WINDOW {
            let cut = self.bytes.len() - WINDOW;
            if let Some(head) = self.bytes.get(..cut) {
                self.crc.update(head);
            }
            self.bytes.drain(..cut);
            self.dropped += u64::try_from(cut).unwrap_or(u64::MAX);
        }
    }

    fn copy(&mut self, distance: usize, length: usize) -> Result<(), Halt> {
        let too_far = Halt::Corrupt("invalid distance too far back");
        if u64::try_from(distance).unwrap_or(u64::MAX) > self.total() {
            return Err(too_far);
        }
        for _ in 0..length {
            let at = self.bytes.len().checked_sub(distance).ok_or(too_far)?;
            let byte = *self.bytes.get(at).ok_or(too_far)?;
            self.push(byte);
            if self.full() {
                break;
            }
        }
        Ok(())
    }

    pub(crate) fn finish(mut self) -> (Vec<u8>, u32) {
        self.crc.update(&self.bytes);
        (self.bytes, self.crc.finalize())
    }
}

struct Bits<'a> {
    input: &'a [u8],
    at: usize,
    hold: u64,
    count: u32,
}

impl Bits<'_> {
    fn need(&mut self, n: u32) -> Result<(), Halt> {
        while self.count < n {
            let byte = self.input.get(self.at).ok_or(Halt::Eof)?;
            self.hold |= u64::from(*byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
        Ok(())
    }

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Codes,
    Lens,
    Dists,
}

struct Code {
    count: [usize; 16],
    symbols: Vec<usize>,
    longest: usize,
}

impl Code {
    fn build(lengths: &[usize], kind: Kind) -> Option<Self> {
        let mut count = [0; 16];
        for &length in lengths {
            *count.get_mut(length)? += 1;
        }
        let longest = count.iter().rposition(|&n| n > 0).unwrap_or(0);
        let mut left: isize = 1;
        for &n in count.iter().skip(1) {
            left = (left << 1) - isize::try_from(n).ok()?;
            if left < 0 {
                return None;
            }
        }
        if longest > 0 && left > 0 && (kind == Kind::Codes || longest != 1) {
            return None;
        }
        let mut symbols: Vec<usize> = lengths
            .iter()
            .enumerate()
            .filter(|&(_, &length)| length > 0)
            .map(|(symbol, _)| symbol)
            .collect();
        symbols.sort_by_key(|&s| lengths.get(s).copied().unwrap_or(0));
        Some(Self {
            count,
            symbols,
            longest,
        })
    }

    fn decode(&self, bits: &mut Bits<'_>) -> Result<Option<usize>, Halt> {
        if self.longest == 0 {
            bits.read(1)?;
            return Ok(None);
        }
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in self.count.iter().take(self.longest + 1).skip(1) {
            code |= bits.read(1)?;
            if code < first + count {
                return Ok(self.symbols.get(index + code - first).copied());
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
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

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
    for (symbol, length) in lengths.iter_mut().enumerate() {
        *length = match symbol {
            144..256 => 9,
            256..280 => 7,
            _ => 8,
        };
    }
    let lengths = Code::build(&lengths, Kind::Lens).ok_or(Halt::Corrupt("invalid literal/lengths set"))?;
    let distances = Code::build(&[5; 32], Kind::Dists).ok_or(Halt::Corrupt("invalid distances set"))?;
    codes(bits, out, &lengths, &distances)
}

fn dynamic(bits: &mut Bits<'_>) -> Result<(Code, Code), Halt> {
    bits.need(14)?;
    let (literals, distances, lengths) = (bits.take(5) + 257, bits.take(5) + 1, bits.take(4) + 4);
    if literals > 286 || distances > 30 {
        return Err(Halt::Corrupt("too many length or distance symbols"));
    }
    let mut code_lengths = [0; 19];
    for &symbol in ORDER.iter().take(lengths) {
        let length = bits.read(3)?;
        if let Some(slot) = code_lengths.get_mut(symbol) {
            *slot = length;
        }
    }
    let code = Code::build(&code_lengths, Kind::Codes).ok_or(Halt::Corrupt("invalid code lengths set"))?;
    let repeat = Halt::Corrupt("invalid bit length repeat");
    let mut lens = vec![0; literals + distances];
    let mut have = 0;
    while have < lens.len() {
        let symbol = code.decode(bits)?.unwrap_or(0);
        if symbol < 16 {
            *lens.get_mut(have).ok_or(repeat)? = symbol;
            have += 1;
            continue;
        }
        let (length, copy) = match symbol {
            16 => {
                bits.need(2)?;
                let previous = *have.checked_sub(1).and_then(|at| lens.get(at)).ok_or(repeat)?;
                (previous, 3 + bits.take(2))
            }
            17 => (0, 3 + bits.read(3)?),
            _ => (0, 11 + bits.read(7)?),
        };
        lens.get_mut(have..have + copy).ok_or(repeat)?.fill(length);
        have += copy;
    }
    if lens.get(256).is_none_or(|&length| length == 0) {
        return Err(Halt::Corrupt("invalid code -- missing end-of-block"));
    }
    let invalid_lengths = Halt::Corrupt("invalid literal/lengths set");
    let (literal_lens, distance_lens) = lens.split_at_checked(literals).ok_or(invalid_lengths)?;
    let lengths = Code::build(literal_lens, Kind::Lens).ok_or(invalid_lengths)?;
    let distances = Code::build(distance_lens, Kind::Dists).ok_or(Halt::Corrupt("invalid distances set"))?;
    Ok((lengths, distances))
}

fn codes(bits: &mut Bits<'_>, out: &mut Output, lengths: &Code, distances: &Code) -> Result<bool, Halt> {
    loop {
        let (base, extra) = match lengths.decode(bits)? {
            Some(symbol) if symbol < 256 => {
                out.push(u8::try_from(symbol).unwrap_or_default());
                if out.full() {
                    return Ok(true);
                }
                continue;
            }
            Some(256) => return Ok(false),
            Some(symbol) if symbol < 286 => match (LENGTH_BASE.get(symbol - 257), LENGTH_EXTRA.get(symbol - 257)) {
                (Some(&base), Some(&extra)) => (base, extra),
                _ => return Err(Halt::Corrupt("invalid literal/length code")),
            },
            _ => return Err(Halt::Corrupt("invalid literal/length code")),
        };
        let length = base + bits.read(extra)?;
        let (base, extra) = match distances.decode(bits)? {
            Some(code) => match (DISTANCE_BASE.get(code), DISTANCE_EXTRA.get(code)) {
                (Some(&base), Some(&extra)) => (base, extra),
                _ => return Err(Halt::Corrupt("invalid distance code")),
            },
            None => return Err(Halt::Corrupt("invalid distance code")),
        };
        let distance = base + bits.read(extra)?;
        out.copy(distance, length)?;
        if out.full() {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests;
