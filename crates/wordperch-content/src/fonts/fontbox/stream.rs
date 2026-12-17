//! `FontBox`'s `RandomAccessReadDataStream` over a whole font file: reads past the end return -1 byte by byte, and
//! only the reads that check for it fail.

/// `FontBox` threw while reading: every such font is refused alike, so the reason is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fail;

pub(crate) type Read<T> = Result<T, Fail>;

/// A cursor over the font's bytes. Positions are clamped to the end, as `seek` clamps them.
#[derive(Debug, Clone)]
pub(crate) struct Stream<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Stream<'a> {
    pub(crate) const fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    /// The whole font.
    pub(crate) const fn data(&self) -> &'a [u8] {
        self.data
    }

    pub(crate) const fn len(&self) -> usize {
        self.data.len()
    }

    pub(crate) const fn position(&self) -> usize {
        self.at
    }

    /// `seek`: a negative position throws; one past the end lands on the end.
    pub(crate) fn seek(&mut self, to: i64) -> Read<()> {
        if to < 0 {
            return Err(Fail);
        }
        self.at = usize::try_from(to).unwrap_or(usize::MAX).min(self.data.len());
        Ok(())
    }

    /// `read()`: the next byte, or -1 at the end (which does not move).
    pub(crate) fn byte(&mut self) -> i32 {
        match self.data.get(self.at) {
            Some(&b) => {
                self.at += 1;
                i32::from(b)
            }
            None => -1,
        }
    }

    /// `readUnsignedByte`.
    pub(crate) fn u8(&mut self) -> Read<u32> {
        u32::try_from(self.byte()).map_err(|_| Fail)
    }

    /// `readSignedByte`: no check, so the end reads as -1.
    pub(crate) fn s8(&mut self) -> i32 {
        let b = self.byte();
        if b <= 127 { b } else { b - 256 }
    }

    /// `readUnsignedShort`.
    pub(crate) fn u16(&mut self) -> Read<u32> {
        let (b1, b2) = (self.byte(), self.byte());
        if (b1 | b2) < 0 {
            return Err(Fail);
        }
        u32::try_from((b1 << 8) + b2).map_err(|_| Fail)
    }

    /// `readSignedShort`.
    pub(crate) fn s16(&mut self) -> Read<i16> {
        let value = u16::try_from(self.u16()?).map_err(|_| Fail)?;
        Ok(i16::from_be_bytes(value.to_be_bytes()))
    }

    /// `readUnsignedInt`: the end only shows in the last byte, and once it is reached every later byte is too.
    pub(crate) fn u32(&mut self) -> Read<u32> {
        let mut value = 0u32;
        for _ in 0..4 {
            let b = self.byte();
            if b < 0 {
                return Err(Fail);
            }
            value = (value << 8) | u32::try_from(b).map_err(|_| Fail)?;
        }
        Ok(value)
    }

    /// `read32Fixed`, in `float` arithmetic.
    pub(crate) fn fixed(&mut self) -> Read<f32> {
        let whole = f32::from(self.s16()?);
        let fraction = u16::try_from(self.u16()?).map_err(|_| Fail)?;
        Ok(whole + f32::from(fraction) / 65536.0)
    }

    /// `readLong` (and so `readInternationalDate`): eight bytes, never checked.
    pub(crate) fn skip_long(&mut self) {
        self.at = (self.at + 8).min(self.data.len());
    }

    /// `read(n)`: exactly `n` bytes or a throw; a negative length throws too (`new byte[n]`).
    pub(crate) fn bytes(&mut self, n: i64) -> Read<&'a [u8]> {
        let n = usize::try_from(n).map_err(|_| Fail)?;
        let end = self.at.checked_add(n).filter(|&e| e <= self.data.len()).ok_or(Fail)?;
        let bytes = &self.data[self.at..end];
        self.at = end;
        Ok(bytes)
    }

    /// `readUnsignedByteArray(n)`: `n` unchecked reads.
    pub(crate) fn skip_unchecked(&mut self, n: usize) {
        self.at = self.at.saturating_add(n).min(self.data.len());
    }

    /// `readUnsignedShortArray(n)`.
    pub(crate) fn u16s(&mut self, n: usize) -> Read<Vec<u32>> {
        (0..n).map(|_| self.u16()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_as_fontbox_does_at_the_end() {
        let mut s = Stream::new(&[0x12, 0x34, 0x56]);
        assert_eq!(s.u16(), Ok(0x1234));
        assert_eq!(s.u16(), Err(Fail));
        let mut s = Stream::new(&[0xFF]);
        assert_eq!(s.s8(), -1);
        assert_eq!(s.s8(), -1);
        let mut s = Stream::new(&[0x4F, 0x54, 0x54, 0x4F]);
        assert_eq!(s.fixed().map(f32::to_bits), Ok(1_184_802_985));
        assert_eq!(s.seek(-1), Err(Fail));
        assert_eq!(s.seek(99), Ok(()));
        assert_eq!(s.position(), 4);
        assert_eq!(s.bytes(-1), Err(Fail));
    }
}
