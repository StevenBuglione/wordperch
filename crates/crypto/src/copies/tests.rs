use super::*;
use crate::gcm::TAG;

const NAME: &str = "wordperch-backups/set/copies/one/database";

fn long(size: usize) -> u64 {
    u64::try_from(size).unwrap()
}

fn key() -> SetKey {
    SetKey::new(&RecoveryKey::generate().unwrap(), "set").unwrap()
}

fn sealed(key: &SetKey, name: &str, plain: &[u8]) -> Vec<u8> {
    let mut sealer = key.sealer(name).unwrap();
    let mut out = sealer.header().to_vec();
    let mut pieces = plain.chunks(PIECE).peekable();
    if pieces.peek().is_none() {
        out.extend(sealer.piece(&[], true).unwrap());
    }
    while let Some(piece) = pieces.next() {
        out.extend(sealer.piece(piece, pieces.peek().is_none()).unwrap());
    }
    assert!(sealer.piece(&[], true).is_err(), "nothing follows the last piece");
    out
}

fn opened(key: &SetKey, name: &str, sealed: &[u8]) -> Result<Vec<u8>, Error> {
    opened_size(long(sealed.len())).ok_or(Error::Decrypt)?;
    let (header, body) = sealed.split_at(HEADER);
    let mut opener = key.opener(name, header)?;
    let mut out = Vec::new();
    let mut pieces = body.chunks(PIECE + TAG).peekable();
    while let Some(piece) = pieces.next() {
        out.extend(opener.piece(piece, pieces.peek().is_none())?);
    }
    assert!(opener.ended());
    Ok(out)
}

fn sample(size: usize) -> Vec<u8> {
    (0..=250_u8).cycle().take(size).collect()
}

#[test]
fn a_file_of_any_size_opens_again() {
    let key = key();
    for size in [0, 1, PIECE - 1, PIECE, PIECE + 1, 3 * PIECE, 3 * PIECE + 77] {
        let plain = sample(size);
        let copy = sealed(&key, NAME, &plain);
        assert_eq!(long(copy.len()), sealed_size(long(size)));
        assert_eq!(opened_size(long(copy.len())), Some(long(size)));
        assert_eq!(opened(&key, NAME, &copy).unwrap(), plain);
        let start = &copy[..copy.len().min(HEADER + PIECE + TAG)];
        assert!(key.made(NAME, start, long(copy.len())));
    }
    for impossible in [
        0,
        43,
        44,
        59,
        sealed_size(long(PIECE)) + 1,
        sealed_size(long(PIECE)) + 16,
    ] {
        assert_eq!(opened_size(impossible), None, "{impossible}");
    }
}

#[test]
fn the_same_file_never_looks_the_same_twice() {
    let key = key();
    let (one, other) = (sealed(&key, NAME, b"book"), sealed(&key, NAME, b"book"));
    assert_ne!(one[5..], other[5..]);
    let mut names: Vec<String> = ["a", "b"].iter().map(|digest| key.name_of(digest).unwrap()).collect();
    names.push(self::key().name_of("a").unwrap());
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 3);
    assert_eq!(key.name_of("a").unwrap(), key.name_of("a").unwrap());
}

#[test]
fn a_changed_shortened_reordered_or_swapped_file_is_refused() {
    let key = key();
    let plain = sample(3 * PIECE + 5);
    let good = sealed(&key, NAME, &plain);
    let step = PIECE + TAG;
    let piece = |at: usize| HEADER + at * step..HEADER + (at + 1) * step;
    let refused = |what: &str, bytes: &[u8]| assert!(opened(&key, NAME, bytes).is_err(), "{what}");
    for at in [0, 4, 5, 36, 37, 43, 44, HEADER + step, good.len() - 1] {
        let mut changed = good.clone();
        changed[at] ^= 1;
        refused(&format!("byte {at}"), &changed);
    }
    for shorter in [HEADER + step, HEADER + 2 * step, HEADER + 3 * step, good.len() - 1] {
        refused("shortened", &good[..shorter]);
    }
    refused("longer", &[good.as_slice(), &[0; 20]].concat());
    let reordered = [
        &good[..HEADER],
        &good[piece(1)],
        &good[piece(0)],
        &good[piece(2).start..],
    ]
    .concat();
    refused("reordered", &reordered);
    let doubled = [&good[..piece(1).end], &good[piece(1).start..]].concat();
    refused("a piece twice", &doubled);
    let mut other = sealed(&key, NAME, &plain);
    other[piece(1)].copy_from_slice(&good[piece(1)]);
    refused("a piece of another file", &other);
    assert!(opened(&key, "wordperch-backups/set/copies/two/database", &good).is_err());
    assert!(opened(&self::key(), NAME, &good).is_err());
    assert!(!key.made(
        "wordperch-backups/set/copies/two/database",
        &good[..HEADER + step],
        long(good.len())
    ));
    assert!(!key.made(NAME, b"WPBK", 4));
}

#[test]
fn another_set_has_another_key() {
    let recovery = RecoveryKey::generate().unwrap();
    let one = SetKey::new(&recovery, "one").unwrap();
    assert_eq!(one.as_bytes(), SetKey::new(&recovery, "one").unwrap().as_bytes());
    assert_ne!(one.as_bytes(), SetKey::new(&recovery, "two").unwrap().as_bytes());
    assert_eq!(SetKey::from_bytes(one.as_bytes()).unwrap().as_bytes(), one.as_bytes());
    assert!(SetKey::from_bytes(b"short").is_err());
}

#[test]
fn a_recovery_key_is_easy_to_write_down_and_type() {
    for _ in 0..200 {
        let key = RecoveryKey::generate().unwrap();
        let written = key.written();
        let groups: Vec<&str> = written.split('-').collect();
        assert_eq!(groups.len(), 8);
        assert!(groups.iter().all(|group| group.len() == 4));
        assert!(!written.contains(['0', 'O', '1', 'I', 'L', '2', 'Z', '5', 'S', '8', 'B', 'U']));
        for typed in [
            written.to_string(),
            written.to_lowercase(),
            written.replace('-', ""),
            format!("  {} ", written.replace('-', " \u{2013} ")),
            written.replace('-', "\n"),
        ] {
            assert_eq!(RecoveryKey::typed(&typed).unwrap().as_bytes(), key.as_bytes());
        }
        let end = key.end();
        assert!(same_end(end.as_bytes(), &groups[7].to_lowercase()));
        assert!(same_end(end.as_bytes(), &format!(" {} ", groups[7])));
        assert!(!same_end(end.as_bytes(), "") && !same_end(end.as_bytes(), &written) && !same_end(b"", ""));
    }
}

#[test]
fn known_recovery_keys_never_change_how_they_are_written() {
    let written = |bytes: [u8; 16]| {
        let key = RecoveryKey(Zeroizing::new(bytes));
        assert_eq!(RecoveryKey::typed(&key.written()).unwrap().as_bytes(), bytes);
        key.written().to_string()
    };
    assert_eq!(written([0; 16]), "3333-3333-3333-3333-3333-3333-3333-9NR7");
    assert_eq!(written([255; 16]), "MKYH-Y7F6-J6KT-QDNC-VVXC-6AWT-9JME-CG4X");
}

#[test]
fn a_file_made_by_another_program_from_the_written_format_opens() {
    let bytes = |hex: &str| -> Vec<u8> {
        let digit = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(digit).collect()
    };
    let recovery = RecoveryKey::typed("3337-6FPM-YRYY-RTF7-NNHG-XJDH-F3RP-QQ4Q").unwrap();
    let key = SetKey::new(&recovery, "set").unwrap();
    assert_eq!(
        to_hex(key.as_bytes()),
        "31dc014783ba5f06a3eaed942a99c6d16ee778fad27bc426ee150908d652ea96"
    );
    assert_eq!(
        key.name_of("abc").unwrap(),
        "f5d829080967233cc55224ba3166921301982a16bbb3fa758a028d1edc87a40e"
    );
    let file = bytes(
        "5750424b01000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f6e6f6e63652d37\
         6f9fed0fe7dcdfa8a24e6c8fb6bd2d7b8adcc5029359622a15cb1f47",
    );
    assert_eq!(opened(&key, NAME, &file).unwrap(), b"a small book");
}

#[test]
fn a_mistyped_recovery_key_is_noticed() {
    let key = RecoveryKey::generate().unwrap();
    let written = key.written().replace('-', "");
    let mut missed = 0;
    for at in 0..32 {
        for letter in "34679ACDEFGHJKMNPQRTVWXY".chars() {
            let mut typed: Vec<char> = written.chars().collect();
            if typed[at] == letter {
                continue;
            }
            typed[at] = letter;
            let typed: String = typed.iter().collect();
            missed += usize::from(RecoveryKey::typed(&typed).is_ok());
        }
        let mut swapped: Vec<char> = written.chars().collect();
        if at < 31 && swapped[at] != swapped[at + 1] {
            swapped.swap(at, at + 1);
            let swapped: String = swapped.iter().collect();
            missed += usize::from(RecoveryKey::typed(&swapped).is_ok());
        }
    }
    assert!(missed <= 1, "{missed} mistakes passed");
    assert_eq!(RecoveryKey::typed("").unwrap_err(), Mistake::Length);
    assert_eq!(RecoveryKey::typed(&written[..31]).unwrap_err(), Mistake::Length);
    assert_eq!(RecoveryKey::typed(&format!("{written}3")).unwrap_err(), Mistake::Length);
    assert_eq!(
        RecoveryKey::typed(&written.replacen(&written[..1], "O", 1)).unwrap_err(),
        Mistake::Letter
    );
    assert_eq!(RecoveryKey::typed(&"Y".repeat(32)).unwrap_err(), Mistake::Mistyped);
}

#[test]
fn keys_are_never_printed() {
    let recovery = RecoveryKey::generate().unwrap();
    let key = SetKey::new(&recovery, "set").unwrap();
    let sealer = key.sealer(NAME).unwrap();
    let opener = key.opener(NAME, sealer.header()).unwrap();
    assert_eq!(sealer.identity(), opener.identity());
    assert_eq!(
        format!("{recovery:?} {key:?} {sealer:?} {opener:?}"),
        "RecoveryKey(redacted) SetKey(redacted) Sealer(key redacted) Opener(key redacted)"
    );
}
