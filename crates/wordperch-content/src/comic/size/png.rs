//! `PNGImageReader.readHeader` (JDK 17): the signature, then an IHDR chunk whose fields pass its checks. The CRC
//! is skipped, never checked.

use super::{Failed, Input, Read};

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let mut input = Input::new(data);
    input.bytes(8)?;
    if input.i32()? != 13 || input.bytes(4)? != b"IHDR" {
        return Err(Failed);
    }
    let width = input.i32()?;
    let height = input.i32()?;
    let fields = input.bytes(5)?;
    let (depth, colour, compression, filter, interlace) = (fields[0], fields[1], fields[2], fields[3], fields[4]);
    let ok = width > 0
        && height > 0
        && matches!(depth, 1 | 2 | 4 | 8 | 16)
        && matches!(colour, 0 | 2 | 3 | 4 | 6)
        && !(colour == 3 && depth == 16)
        && (!matches!(colour, 2 | 4 | 6) || matches!(depth, 8 | 16))
        && compression == 0
        && filter == 0
        && interlace <= 1;
    if ok { Ok((width, height)) } else { Err(Failed) }
}
