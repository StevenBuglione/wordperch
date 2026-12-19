use super::Refusal;

#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

type Read<T> = Result<T, Refusal>;

impl<'a> Reader<'a> {
    pub(crate) const fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    pub(crate) const fn left(&self) -> usize {
        self.data.len() - self.at
    }

    pub(crate) fn bytes(&mut self, n: usize) -> Read<&'a [u8]> {
        if n > self.left() {
            return Err(Refusal::Unreadable);
        }
        let bytes = self.data.get(self.at..self.at + n).ok_or(Refusal::Unreadable)?;
        self.at += n;
        Ok(bytes)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Read<&'a [u8; N]> {
        self.bytes(N)?.first_chunk::<N>().ok_or(Refusal::Unreadable)
    }

    pub(crate) fn sub(&mut self, n: usize) -> Read<Self> {
        self.bytes(n).map(Self::new)
    }

    pub(crate) fn skip(&mut self, n: usize) -> Read<()> {
        self.bytes(n).map(drop)
    }

    pub(crate) fn u8(&mut self) -> Read<i32> {
        let &[b] = self.array::<1>()?;
        Ok(i32::from(b))
    }

    pub(crate) fn u16(&mut self) -> Read<i32> {
        Ok(i32::from(u16::from_be_bytes(*self.array()?)))
    }

    pub(crate) fn s16(&mut self) -> Read<i32> {
        Ok(i32::from(i16::from_be_bytes(*self.array()?)))
    }

    pub(crate) fn u32(&mut self) -> Read<u64> {
        Ok(u64::from(u32::from_be_bytes(*self.array()?)))
    }

    pub(crate) fn base128(&mut self) -> Read<u64> {
        let mut v = 0u64;
        for i in 0..5 {
            let b = self.u8()?;
            if (i == 0 && b == 0x80) || v & 0xFE00_0000 != 0 {
                return Err(Refusal::Unreadable);
            }
            v = (v << 7) | u64::from(b.unsigned_abs() & 0x7F);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(Refusal::Unreadable)
    }

    pub(crate) fn u255(&mut self) -> Read<i32> {
        Ok(match self.u8()? {
            253 => self.u16()?,
            255 => 253 + self.u8()?,
            254 => 506 + self.u8()?,
            code => code,
        })
    }
}
