use super::*;

/// What zlib (1.3.2, the JDK's) made of a stream, written as the vectors below write it: `ok:<bytes used>:<crc>:<size>`,
/// `eof`, or `err:<message>`.
fn outcome(input: &[u8]) -> String {
    let mut out = Output::new(None);
    match inflate(input, &mut out) {
        Ok(End::Stream(used)) => {
            let size = out.total();
            let (_, crc) = out.finish();
            format!("ok:{used}:{crc:08x}:{size}")
        }
        Ok(End::Full) => "full".to_owned(),
        Err(Halt::Eof) => "eof".to_owned(),
        Err(Halt::Corrupt(message)) => format!("err:{message}"),
    }
}

fn hex(text: &str) -> Vec<u8> {
    if text == "-" {
        return Vec::new();
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap_or_default())
        .collect()
}

/// Streams and what zlib made of each, one for every message it has for a raw stream (recorded with Python's `zlib`
/// on the JDK's zlib, `m10-s8c` lane).
const VECTORS: &str = "\
- eof
0300 ok:2:00000000:0
0320 ok:2:00000000:0
4b0400 ok:3:e8b7be43:1
4b04004b ok:3:e8b7be43:1
4b04 eof
63600000 ok:4:41d912ff:2
cb48cdc9c957c840220000 ok:10:0c373ca3:18
010000ffff ok:5:00000000:0
05e0 eof
0500fe eof
07 err:invalid block type
091000ffef err:invalid stored block lengths
8d5e78 err:too many length or distance symbols
b4111e55 err:invalid code lengths set
7c01948df9a2553a56bda6a4a01bb004be4f7cc8 err:invalid bit length repeat
4300 err:invalid distance too far back
1b03 err:invalid literal/length code
2a827fa0 err:invalid distance code
05e0010400000000101c0000000000000000000000000000000000000000000000000000000000000004 err:invalid literal/lengths set
05e20104000000001004000000000000000000000000000000000000000000000000000000000000003c err:invalid distances set
05e001040000000010040000000000000000000000000000000000000000000000000000000000000000 err:invalid code -- missing end-of-block
05e001040000000010000000000000000000000000000000000000000000000000000000000000000014 err:invalid literal/length code
0de0010400000080200c00000000000000000000000000000000000000000000000000000000000000b804 err:invalid distance code
05e001040000000010040000000000000000000000000000000000000000000000000000000000000024 ok:42:d202ef8d:1
";

#[test]
fn inflates_as_zlib_does() {
    for line in VECTORS.lines() {
        let (input, expected) = line.split_once(' ').unwrap_or_default();
        assert_eq!(outcome(&hex(input)), expected.trim(), "{input}");
    }
}

/// Vectors from a file (`WORDPERCH_INFLATE_VECTORS`), for checking against zlib at length; skipped without one.
#[test]
fn inflates_recorded_vectors() {
    let Ok(path) = std::env::var("WORDPERCH_INFLATE_VECTORS") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut wrong = Vec::new();
    for line in text.lines() {
        let (input, expected) = line.split_once(' ').unwrap_or_default();
        let got = outcome(&hex(input));
        if got != expected {
            wrong.push(format!("{input} {expected} != {got}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong, e.g. {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(5)]
    );
}

#[test]
fn stops_when_the_reader_has_enough() {
    let mut out = Output::new(Some(2));
    assert_eq!(inflate(&hex("cb48cdc9c957c840220000"), &mut out), Ok(End::Full));
    assert_eq!(out.finish().0, b"he");
}
