use super::*;

const JSON: &[u8] = br#"{"format":"wordperch-reader-archive","version":1}"#;

/// How an entry is written.
#[derive(Clone, Copy, Default)]
struct Shape {
    deflate: bool,
    flags: u16,
    method: Option<u16>,
    crc: Option<u32>,
    size: Option<u32>,
    packed: Option<u32>,
    /// A data descriptor after the data: signed or not, and the size it gives.
    descriptor: Option<(bool, Option<u32>)>,
}

fn entry(name: &[u8], data: &[u8], shape: Shape) -> Vec<u8> {
    let stream = if shape.deflate {
        miniz_oxide::deflate::compress_to_vec(data, 6)
    } else {
        data.to_vec()
    };
    let crc = shape.crc.unwrap_or_else(|| crc32fast::hash(data));
    let size = shape.size.unwrap_or(u32::try_from(data.len()).unwrap_or_default());
    let packed = shape.packed.unwrap_or(u32::try_from(stream.len()).unwrap_or_default());
    let method = shape.method.unwrap_or(if shape.deflate { 8 } else { 0 });
    let flags = shape.flags | if shape.descriptor.is_some() { 8 } else { 0 };
    let mut zip = b"PK\x03\x04\x14\x00".to_vec();
    zip.extend(flags.to_le_bytes());
    zip.extend(method.to_le_bytes());
    zip.extend([0; 4]);
    let sizes = if shape.descriptor.is_some() {
        [0; 3]
    } else {
        [crc, packed, size]
    };
    for value in sizes {
        zip.extend(value.to_le_bytes());
    }
    zip.extend(u16::try_from(name.len()).unwrap_or_default().to_le_bytes());
    zip.extend([0, 0]);
    zip.extend(name);
    zip.extend(&stream);
    if let Some((signed, told)) = shape.descriptor {
        if signed {
            zip.extend(b"PK\x07\x08");
        }
        for value in [crc, packed, told.unwrap_or(size)] {
            zip.extend(value.to_le_bytes());
        }
    }
    zip
}

fn stored(name: &[u8], data: &[u8]) -> Vec<u8> {
    entry(name, data, Shape::default())
}

type Read = Result<Option<String>, Thrown>;

fn says(message: &str) -> Read {
    Err(Thrown(Some(message.to_owned())))
}

/// `wordperch.json` written as `change` makes its entry.
fn json(change: impl FnOnce(&mut Shape)) -> Vec<u8> {
    let mut shape = Shape::default();
    change(&mut shape);
    entry(b"wordperch.json", JSON, shape)
}

fn check(cases: Vec<(Vec<u8>, Read)>) {
    for (i, (zip, expected)) in cases.into_iter().enumerate() {
        assert_eq!(archive_text(&zip), expected, "case {i}");
    }
}

/// ZIPs `ZipInputStream` reads (`m10-s8c` lane).
#[test]
fn reads_as_zip_input_stream_reads() {
    let text = Ok(Some(String::from_utf8_lossy(JSON).into_owned()));
    let deflated = Shape {
        deflate: true,
        ..Shape::default()
    };
    let empty_bad_crc = entry(
        b"a.txt",
        b"",
        Shape {
            crc: Some(5),
            ..Shape::default()
        },
    );
    check(vec![
        (json(|_| {}), text.clone()),
        (json(|s| s.deflate = true), text.clone()),
        (
            json(|s| (s.deflate, s.descriptor) = (true, Some((true, None)))),
            text.clone(),
        ),
        (
            [
                stored(b"x/a.bin", &[7; 200]),
                entry(b"dir/wordperch.json", JSON, deflated),
            ]
            .concat(),
            text.clone(),
        ),
        ([empty_bad_crc, json(|_| {})].concat(), text.clone()),
        (json(|s| s.flags = 0x800), text),
        (
            [stored(b"a.txt", b"hi"), b"garbage-not-a-header".to_vec()].concat(),
            Ok(None),
        ),
    ]);
}

/// ZIPs `ZipInputStream` throws on, answered with a 500 (`m10-s8c` lane), and the message it carries.
#[test]
fn throws_as_zip_input_stream_throws() {
    check(vec![
        (
            json(|s| s.crc = Some(1)),
            says("invalid entry CRC (expected 0x1 but got 0xccf2480f)"),
        ),
        (
            json(|s| s.size = Some(5)),
            says("invalid entry CRC (expected 0xccf2480f but got 0x522f919c)"),
        ),
        (json(|s| s.size = Some(60)), says("unexpected EOF")),
        (
            json(|s| s.descriptor = Some((true, None))),
            says("only DEFLATED entries can have EXT descriptor"),
        ),
        (json(|s| s.flags = 1), says("encrypted ZIP entry not supported")),
        (json(|s| s.method = Some(99)), says("invalid compression method")),
        (
            [stored(b"\xff.json", b"x"), json(|_| {})].concat(),
            says("malformed input off : 0, length : 1"),
        ),
        (
            json(|s| (s.deflate, s.descriptor) = (true, Some((true, Some(3))))),
            says("invalid entry size (expected 3 but got 49 bytes)"),
        ),
        (
            json(|s| (s.deflate, s.size) = (true, Some(3))),
            says("invalid entry size (expected 3 but got 49 bytes)"),
        ),
        (json(|_| {})[..35].to_vec(), Err(Thrown(None))),
        (
            json(|s| (s.deflate, s.descriptor) = (true, Some((false, None)))),
            Err(Thrown(None)),
        ),
    ]);
}

#[test]
fn stops_at_the_bytes_the_stream_runs_out_or_breaks() {
    let zip = entry(
        b"wordperch.json",
        &JSON.repeat(20),
        Shape {
            deflate: true,
            ..Shape::default()
        },
    );
    assert_eq!(archive_text(&zip[..45]), says("Unexpected end of ZLIB input stream"));
    let mut corrupt = stored(b"wordperch.json", b"");
    corrupt[8] = 8;
    corrupt.extend([0xff; 6]);
    assert_eq!(archive_text(&corrupt), says("invalid block type"));
    let packed = Shape {
        deflate: true,
        packed: Some(3),
        ..Shape::default()
    };
    let small = entry(b"wordperch.json", b"xxxx", packed);
    assert_eq!(
        archive_text(&small),
        says("invalid entry compressed size (expected 3 but got 6 bytes)")
    );
}
