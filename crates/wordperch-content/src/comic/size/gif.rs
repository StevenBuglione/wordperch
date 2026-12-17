//! `GIFImageReader` (JDK 17): the screen descriptor and colour table, then blocks up to the first image
//! descriptor, whose width and height are the picture's.

use super::{Failed, Input, Read};

/// `concatenateBlocks`: data sub-blocks up to an empty one.
fn blocks(input: &mut Input<'_>) -> Read<()> {
    loop {
        let length = input.u8()?;
        if length == 0 {
            return Ok(());
        }
        input.bytes(u64::from(length))?;
    }
}

fn colour_table(input: &mut Input<'_>, packed: u8) -> Read<()> {
    if packed & 0x80 != 0 {
        input.bytes(3 * (1 << ((packed & 7) + 1)))?;
    }
    Ok(())
}

/// One extension block after its introducer.
fn extension(input: &mut Input<'_>) -> Read<()> {
    match input.u8()? {
        0xF9 => {
            input.u8()?;
            input.u8()?;
            input.u16()?;
            input.u8()?;
            input.u8()?;
        }
        0x01 => {
            input.u8()?;
            for _ in 0..4 {
                input.u16()?;
            }
            input.bytes(4)?;
            blocks(input)?;
        }
        0xFE => blocks(input)?,
        0xFF => {
            let size = input.u8()?;
            input.bytes(u64::from(size))?;
            blocks(input)?;
        }
        _ => loop {
            let length = input.u8()?;
            input.skip(i64::from(length))?;
            if length == 0 {
                break;
            }
        },
    }
    Ok(())
}

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let mut input = Input::new(data);
    input.set_big_endian(false);
    input.bytes(6)?;
    input.u16()?;
    input.u16()?;
    let packed = input.u8()?;
    input.u8()?;
    input.u8()?;
    colour_table(&mut input, packed)?;
    loop {
        match input.u8()? {
            0x2C => {
                input.u16()?;
                input.u16()?;
                let width = input.u16()?;
                let height = input.u16()?;
                let packed = input.u8()?;
                colour_table(&mut input, packed)?;
                return Ok((i32::from(width), i32::from(height)));
            }
            0x21 => extension(&mut input)?,
            _ => return Err(Failed),
        }
    }
}
