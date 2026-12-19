use std::cmp::Ordering;

use serde_json::Value;
use wordperch_content::java::chars::{compare_to_ignore_case, hex_digit, is_digit_unit, to_lower, to_upper};
use wordperch_content::java::collections::hash_map_order;
use wordperch_content::java::float::{double_to_string, float_to_string};
use wordperch_content::java::text::{collapse_whitespace, decode_utf8, is_regex_space, is_regex_z_or_space};
use wordperch_content::java::uri::{Uri, url_decode};
use wordperch_content::order::{natural_order, sort_pages};
use wordperch_core::numeric::{Approx, Wrap};

use super::{SplitMix, check_sweep, every_code_point, fixture, opt_str, ranges, str_of, unhex};

fn random_floats(seed: u64, count: usize) -> impl Iterator<Item = f32> {
    let mut random = SplitMix(seed);
    std::iter::from_fn(move || {
        loop {
            let value = f32::from_bits(Wrap::<u32>::wrap(random.next()));
            if !value.is_nan() {
                return Some(value);
            }
        }
    })
    .take(count)
}

fn random_doubles(seed: u64, count: usize) -> impl Iterator<Item = f64> {
    let mut random = SplitMix(seed);
    std::iter::from_fn(move || {
        loop {
            let value = f64::from_bits(random.next());
            if !value.is_nan() {
                return Some(value);
            }
        }
    })
    .take(count)
}

#[test]
fn floats_and_doubles_print_as_jdk_17_prints_them() {
    let vectors = fixture("java-float.json");
    for case in vectors["floats"].as_array().unwrap() {
        let value = f32::from_bits(Wrap::<u32>::wrap(case[0].as_u64().unwrap()));
        assert_eq!(float_to_string(value), str_of(&case[1]), "bits {}", case[0]);
    }
    for case in vectors["doubles"].as_array().unwrap() {
        let value = f64::from_bits(str_of(&case[0]).parse().unwrap());
        assert_eq!(double_to_string(value), str_of(&case[1]), "bits {}", case[0]);
    }
    let sweeps = vectors["sweeps"].as_array().unwrap();
    check_sweep(
        &sweeps[0],
        (0..=10_000).map(|k| float_to_string(Approx::<f32>::approx(k) / 10000.0)),
    );
    check_sweep(
        &sweeps[1],
        (0..=1_440_000).map(|n| float_to_string(Approx::<f32>::approx(n) / 100.0)),
    );
    check_sweep(
        &sweeps[2],
        (0..=100_000).map(|n| float_to_string(Approx::<f32>::approx(n))),
    );
    check_sweep(&sweeps[3], random_floats(3, 300_000).map(float_to_string));
    check_sweep(
        &sweeps[4],
        (0..=100_000).map(|n| double_to_string(f64::from(n) / 1000.0)),
    );
    check_sweep(&sweeps[5], random_doubles(4, 200_000).map(double_to_string));
}

const UTF8_PALETTE: [u8; 28] = [
    0x00, 0x41, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC0, 0xC1, 0xC2, 0xC3, 0xDF, 0xE0, 0xE1, 0xE3, 0xED, 0xEE,
    0xEF, 0xF0, 0xF1, 0xF3, 0xF4, 0xF5, 0xF8, 0xFE, 0xFF,
];

fn random_bytes(random: &mut SplitMix) -> Vec<u8> {
    let len = 1 + random.below(10);
    (0..len)
        .map(|_| {
            if random.below(5) == 0 {
                u8::try_from(random.below(256)).unwrap()
            } else {
                UTF8_PALETTE[random.below(28)]
            }
        })
        .collect()
}

#[test]
fn utf8_decodes_with_the_jdks_replacements() {
    let vectors = fixture("java-text.json");
    for case in vectors["utf8"].as_array().unwrap() {
        let bytes = unhex(str_of(&case["hex"]));
        assert_eq!(decode_utf8(&bytes), str_of(&case["string"]), "{}", case["hex"]);
        assert_eq!(decode_utf8(&bytes), str_of(&case["decoder"]), "{}", case["hex"]);
        assert_eq!(
            std::str::from_utf8(&bytes).is_ok(),
            case["strict"].as_bool().unwrap(),
            "{}",
            case["hex"]
        );
    }
    for sweep in vectors["sweeps"].as_array().unwrap() {
        let mut random = SplitMix(6);
        check_sweep(sweep, (0..200_000).map(|_| decode_utf8(&random_bytes(&mut random))));
    }
}

#[test]
fn character_classes_are_unicode_13s() {
    let vectors = fixture("java-text.json");
    let char_test = |f: fn(char) -> bool| move |cp: u32| char::from_u32(cp).is_some_and(f);
    every_code_point("\\s", &ranges(&vectors["javaRegexSpace"]), char_test(is_regex_space));
    every_code_point(
        "[\\p{Z}\\s]",
        &ranges(&vectors["javaRegexZOrSpace"]),
        char_test(is_regex_z_or_space),
    );
    every_code_point(
        "Character.isWhitespace || Character.isSpaceChar",
        &ranges(&vectors["javaIsWhitespaceOrSpaceChar"]),
        char_test(wordperch_core::utf16::is_whitespace),
    );
    every_code_point("Character.isDigit", &ranges(&vectors["javaIsDigit"]), |cp| {
        u16::try_from(cp).is_ok_and(is_digit_unit)
    });
    let mut digits = std::collections::BTreeMap::new();
    for run in vectors["javaHexDigit"].as_array().unwrap() {
        let (first, last, value) = (
            u32::try_from(run[0].as_u64().unwrap()).unwrap(),
            u32::try_from(run[1].as_u64().unwrap()).unwrap(),
            u32::try_from(run[2].as_u64().unwrap()).unwrap(),
        );
        for cp in first..=last {
            digits.insert(cp, value + cp - first);
        }
    }
    let wrong: Vec<u32> = (0..=0x10_FFFF)
        .filter(|cp| hex_digit(*cp) != digits.get(cp).copied())
        .collect();
    assert!(wrong.is_empty(), "Character.digit(cp, 16) differs at {wrong:X?}");
    let mut case = std::collections::BTreeMap::new();
    for row in vectors["javaCase"].as_array().unwrap() {
        case.insert(
            u32::try_from(row[0].as_u64().unwrap()).unwrap(),
            (
                u32::try_from(row[1].as_u64().unwrap()).unwrap(),
                u32::try_from(row[2].as_u64().unwrap()).unwrap(),
            ),
        );
    }
    let wrong: Vec<String> = (0..=0x10_FFFF)
        .filter(|cp| (to_upper(*cp), to_lower(*cp)) != case.get(cp).copied().unwrap_or((*cp, *cp)))
        .map(|cp| {
            format!(
                "({cp:#X}, {:#X}, {:#X})",
                case.get(&cp).map_or(cp, |c| c.0),
                case.get(&cp).map_or(cp, |c| c.1)
            )
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "case mapping differs at {} code points: {}",
        wrong.len(),
        wrong.join(", ")
    );
    for row in vectors["collapse"].as_array().unwrap() {
        assert_eq!(collapse_whitespace(str_of(&row[0])), str_of(&row[1]), "{:?}", row[0]);
    }
}

#[test]
fn uris_parse_as_java_net_uri_does() {
    let vectors = fixture("java-uri.json");
    for case in vectors["uri"].as_array().unwrap() {
        let (input, expected) = (str_of(&case[0]), &case[1]);
        match Uri::parse(input) {
            Err(e) => assert_eq!(
                expected["error"],
                Value::Bool(true),
                "{input:?} refused ({e}) but Java parses it: {expected}"
            ),
            Ok(uri) => {
                assert!(
                    expected.get("error").is_none(),
                    "{input:?} parsed as {uri:?} but Java refuses it"
                );
                assert_eq!(uri.scheme, opt_str(&expected["scheme"]), "{input:?} scheme");
                assert_eq!(
                    uri.raw_authority,
                    opt_str(&expected["authority"]),
                    "{input:?} authority"
                );
                assert_eq!(uri.path(), opt_str(&expected["path"]), "{input:?} path");
                assert_eq!(uri.raw_query, opt_str(&expected["query"]), "{input:?} query");
                assert_eq!(uri.raw_fragment, opt_str(&expected["fragment"]), "{input:?} fragment");
            }
        }
    }
    for case in vectors["urlDecoder"].as_array().unwrap() {
        let (input, expected) = (str_of(&case[0]), &case[1]);
        match url_decode(input) {
            Ok(value) => assert_eq!(Some(value.as_str()), expected["value"].as_str(), "{input:?}"),
            Err(e) => assert!(
                expected.get("error").is_some(),
                "{input:?} refused ({e}) but Java decodes it: {expected}"
            ),
        }
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn comic_pages_sort_in_the_recorded_natural_order() {
    let vectors = fixture("java-natural-order.json");
    for case in vectors["ignoreCase"].as_array().unwrap() {
        let (a, b) = (str_of(&case[0]), str_of(&case[1]));
        let expected = case[2].as_i64().unwrap();
        assert_eq!(
            i64::from(compare_to_ignore_case(&units(a), &units(b))).signum(),
            expected.signum(),
            "{a:?} vs {b:?}"
        );
    }
    for case in vectors["compare"].as_array().unwrap() {
        let (a, b) = (str_of(&case[0]), str_of(&case[1]));
        let expected = case[2].as_i64().unwrap().cmp(&0);
        assert_eq!(natural_order(a, b), expected, "{a:?} vs {b:?}");
    }
    let mut refused = 0;
    for case in vectors["sorted"]
        .as_array()
        .unwrap()
        .iter()
        .chain(vectors["sortedLarge"].as_array().unwrap())
    {
        let names: Vec<&str> = case[0].as_array().unwrap().iter().map(str_of).collect();
        match (sort_pages(&names), case[1].as_array()) {
            (Ok(order), Some(expected)) => {
                let sorted: Vec<&str> = order.iter().map(|&i| names[i]).collect();
                assert_eq!(sorted, expected.iter().map(str_of).collect::<Vec<_>>());
            }
            (Err(e), None) => {
                assert_eq!(format!("error: {e}"), str_of(&case[1]));
                refused += 1;
            }
            (result, _) => panic!("{names:?}: {result:?}, but the vector records {}", case[1]),
        }
    }
    eprintln!("{refused} lists the sort refused");
    for case in vectors["hashOrder"].as_array().unwrap() {
        let names: Vec<&str> = case[0].as_array().unwrap().iter().map(str_of).collect();
        let expected: Vec<usize> = case[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| usize::try_from(i.as_u64().unwrap()).unwrap())
            .collect();
        assert_eq!(hash_map_order(&names), expected, "{names:?}");
    }
    assert_eq!(natural_order("page2", "page10"), Ordering::Less);
}
