use crate::library::data::crc32;

const WIDTH: u16 = 160;
const HEIGHT: u16 = 240;
const SHADES: u8 = 32;
const ADLER: u32 = 65_521;

fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let named = [kind.as_slice(), data].concat();
    out.extend(&named);
    out.extend(crc32(&named).to_be_bytes());
}

fn stored(rows: &[u8]) -> Vec<u8> {
    let size = u16::try_from(rows.len()).unwrap_or(0);
    let mut out = vec![0x78, 0x01, 0x01];
    out.extend(size.to_le_bytes());
    out.extend((!size).to_le_bytes());
    out.extend(rows);
    let (low, high) = rows.iter().fold((1u32, 0u32), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % ADLER;
        (low, (high + low) % ADLER)
    });
    out.extend((high << 16 | low).to_be_bytes());
    out
}

pub(super) fn jacket(id: i32) -> Vec<u8> {
    let [red, green, blue, slant] = id.unsigned_abs().wrapping_mul(0x9e37_79b9).to_le_bytes();
    let palette: Vec<u8> = (0..SHADES)
        .flat_map(|shade| [red, green, blue].map(|base| (base / 2).saturating_add(shade * 4)))
        .collect();
    let lean = u16::from(slant % 5) + 1;
    let rows: Vec<u8> = (0..HEIGHT)
        .flat_map(|y| {
            let across = (0..WIDTH).map(move |x| {
                let band = (x * lean + y) / 6 + (x ^ y) % 3;
                u8::try_from(band % u16::from(SHADES)).unwrap_or(0)
            });
            std::iter::once(0).chain(across)
        })
        .collect();
    let size = [u32::from(WIDTH).to_be_bytes(), u32::from(HEIGHT).to_be_bytes()].concat();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, *b"IHDR", &[size.as_slice(), &[8, 3, 0, 0, 0]].concat());
    chunk(&mut out, *b"PLTE", &palette);
    chunk(&mut out, *b"IDAT", &stored(&rows));
    chunk(&mut out, *b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_series_has_its_own_picture() {
        let one = jacket(1);
        assert_eq!(one, jacket(1));
        assert_ne!(one, jacket(2));
        assert_eq!(
            one.len(),
            8 + 4 * 12 + 13 + 3 * usize::from(SHADES) + 11 + usize::from(HEIGHT) * (usize::from(WIDTH) + 1)
        );
    }

    #[test]
    fn the_rows_are_wrapped_the_way_zlib_wraps_them() {
        assert_eq!(
            stored(b"abc"),
            [0x78, 1, 1, 3, 0, 0xfc, 0xff, b'a', b'b', b'c', 0x02, 0x4d, 0x01, 0x27]
        );
    }
}
