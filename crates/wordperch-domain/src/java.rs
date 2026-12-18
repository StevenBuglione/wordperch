//! Number and time rules of the JVM the Kotlin server runs on, so both servers write the same text.
//!
//! - [`double_to_string`] is `Double.toString`, which kotlinx.serialization writes for a `Double`, with JDK 17's
//!   digits ([`float`]), and [`float::float_to_string`] is `Float.toString`.
//! - [`zone_of`] is `ZoneId.of`, with regions such as `Europe/Paris` from the system's time-zone database, [`zone`]
//!   the zone a reader's statistics follow, and [`system_offset`] the offset of `ZoneId.systemDefault()`.
//! - [`civil`] and [`epoch_day`] convert epoch days as `LocalDate` does.
//! - [`string_hash`] and [`hash_set_order`] are `String.hashCode` and the order a `HashSet` of strings iterates in.
//! - [`name_uuid`] is `UUID.nameUUIDFromBytes`: an MD5 name-based (version 3) UUID.
//! - [`number`] reads numbers as `Double.parseDouble` and Kotlin's `toIntOrNull` do, and [`utf8`] decodes bytes as
//!   the JDK does when it replaces or reports what isn't UTF-8.

mod bignum;
pub mod float;
pub mod number;
pub mod utf8;
mod zone;

pub use zone::{Refusal, Zone, offset, system_offset, zone, zone_of};

/// Java's `Double.toString` as JDK 17 writes it, the JVM both shipped Kotlin servers run on. See [`float`].
pub fn double_to_string(value: f64) -> String {
    float::double_to_string(value)
}

/// `ZoneOffset.getId()`: `Z`, `+01:00`, or `-05:30:15` with seconds.
pub fn offset_id(total: i32) -> String {
    if total == 0 {
        return "Z".into();
    }
    let all = total.unsigned_abs();
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    let mut id = format!("{}{hours:02}:{minutes:02}", if total < 0 { '-' } else { '+' });
    if seconds != 0 {
        use std::fmt::Write as _;
        let _ = write!(id, ":{seconds:02}");
    }
    id
}

/// The epoch day of an instant in epoch seconds at a fixed offset (`Instant.atZone(zone).toLocalDate()`).
pub fn day_of(seconds: i64, offset: i32) -> i64 {
    (seconds + i64::from(offset)).div_euclid(86_400)
}

/// `LocalDate.ofEpochDay(day)` as year, month (1 to 12) and day of the month.
pub fn civil(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, u32::try_from(m).unwrap_or(1), u32::try_from(d).unwrap_or(1))
}

/// `LocalDate.of(year, month, day).toEpochDay()`.
pub fn epoch_day(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `DayOfWeek.getValue()`: Monday is 1 and Sunday 7.
pub fn day_of_week(day: i64) -> i64 {
    (day + 3).rem_euclid(7) + 1
}

/// `String.hashCode`: over UTF-16 code units, `31 * h + c` with wrapping.
pub fn string_hash(text: &str) -> i32 {
    text.encode_utf16()
        .fold(0_i32, |h, unit| h.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// The strings of a `HashSet<String>` filled in this order, as it iterates: by bucket, and within a bucket in the
/// order they were added. A set holding more than three quarters of its buckets has doubled them, starting from 16.
/// (A bucket of eight or more is a tree in Java and may iterate otherwise; strings this hashes never get there in
/// practice.)
pub fn hash_set_order<I: IntoIterator<Item = String>>(items: I) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    let mut buckets = 16_usize;
    while unique.len() * 4 > buckets * 3 {
        buckets *= 2;
    }
    let bucket = |text: &str| {
        let h = string_hash(text).cast_unsigned();
        // `HashMap.hash`: the high half folded into the low one.
        usize::try_from(h ^ (h >> 16)).unwrap_or_default() & (buckets - 1)
    };
    let mut ordered: Vec<(usize, usize, String)> = unique
        .into_iter()
        .enumerate()
        .map(|(at, text)| (bucket(&text), at, text))
        .collect();
    ordered.sort_by_key(|(bucket, at, _)| (*bucket, *at));
    ordered.into_iter().map(|(_, _, text)| text).collect()
}

/// Bytes as lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// `UUID.nameUUIDFromBytes(bytes).toString()`.
pub fn name_uuid(bytes: &[u8]) -> String {
    let mut digest = md5(bytes);
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    let hex = hex(&digest);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

const MD5_SHIFTS: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];

const MD5_K: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

/// MD5 (RFC 1321), which `nameUUIDFromBytes` uses; only for that, never for security.
#[allow(clippy::many_single_char_names, reason = "the names RFC 1321 gives them")]
fn md5(bytes: &[u8]) -> [u8; 16] {
    let mut message = bytes.to_vec();
    let bits = (bytes.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bits.to_le_bytes());
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in message.as_chunks::<64>().0 {
        let words: Vec<u32> = block
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(MD5_K[i])
                .wrapping_add(words[g])
                .rotate_left(MD5_SHIFTS[(i / 16) * 4 + i % 4]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0_u8; 16];
    for (chunk, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// `LocalDate.toString()` for an epoch day: `2026-12-17`, a year past 9999 with a `+`.
pub fn local_date(day: i64) -> String {
    let (year, month, date) = civil(day);
    let year = if year > 9999 {
        format!("+{year}")
    } else if year < 0 {
        format!("-{:04}", year.unsigned_abs())
    } else {
        format!("{year:04}")
    };
    format!("{year}-{month:02}-{date:02}")
}

/// `Instant.ofEpochSecond(seconds).toString()`: `2026-12-17T09:05:00Z`, seconds always written.
pub fn instant(seconds: i64) -> String {
    instant_at(seconds, 0)
}

/// `Instant.now().toString()` for `time`, as JDK 17 writes it on Linux: its clock keeps the nanoseconds the system
/// clock gives, so the fraction is usually nine digits, trimmed as [`instant_at`] trims it.
pub fn instant_of(time: std::time::SystemTime) -> String {
    match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => instant_at(i64::try_from(after.as_secs()).unwrap_or(i64::MAX), after.subsec_nanos()),
        Err(before) => {
            let before = before.duration();
            let seconds = i64::try_from(before.as_secs()).unwrap_or(i64::MAX);
            match before.subsec_nanos() {
                0 => instant_at(-seconds, 0),
                nanos => instant_at(-seconds - 1, 1_000_000_000 - nanos),
            }
        }
    }
}

/// `Instant.ofEpochSecond(seconds, nanos).toString()`: the fraction, if any, in groups of three digits
/// (`.120Z`, `.123456Z`, `.123456789Z`).
pub fn instant_at(seconds: i64, nanos: u32) -> String {
    let day = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let fraction = match nanos {
        0 => String::new(),
        n if n % 1_000_000 == 0 => format!(".{:03}", n / 1_000_000),
        n if n % 1_000 == 0 => format!(".{:06}", n / 1_000),
        n => format!(".{n:09}"),
    };
    format!(
        "{}T{:02}:{:02}:{:02}{fraction}Z",
        local_date(day),
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instants_are_written_as_java_writes_them() {
        assert_eq!(instant(0), "1970-01-01T00:00:00Z");
        assert_eq!(instant_at(1_797_538_503, 120_000_000), "2026-12-17T20:15:03.120Z");
        assert_eq!(instant_at(1_797_538_503, 123_456_000), "2026-12-17T20:15:03.123456Z");
        assert_eq!(instant_at(1_797_538_503, 123_456_789), "2026-12-17T20:15:03.123456789Z");
    }

    #[test]
    fn the_clock_is_written_with_every_nanosecond_java_keeps() {
        use std::time::{Duration, UNIX_EPOCH};
        let at = |seconds, nanos| instant_of(UNIX_EPOCH + Duration::new(seconds, nanos));
        // As a Kotlin `backup create` wrote `capturedAt` on JDK 17 here: nine digits, never cut to microseconds.
        assert_eq!(at(1_797_606_070, 360_767_686), "2026-12-18T15:01:10.360767686Z");
        assert_eq!(at(1_797_606_070, 360_767_000), "2026-12-18T15:01:10.360767Z");
        assert_eq!(at(1_797_606_070, 360_000_000), "2026-12-18T15:01:10.360Z");
        assert_eq!(at(1_797_606_070, 0), "2026-12-18T15:01:10Z");
        assert_eq!(at(1_797_606_070, 1), "2026-12-18T15:01:10.000000001Z");
        assert_eq!(
            instant_of(UNIX_EPOCH - Duration::new(1, 500_000_000)),
            "1969-12-31T23:59:58.500Z"
        );
        assert_eq!(instant_of(UNIX_EPOCH - Duration::from_secs(1)), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn names_and_hashes_match_the_jvm() {
        assert_eq!(name_uuid(b""), "d41d8cd9-8f00-3204-a980-0998ecf8427e");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        // Two blocks: the padding spills past the first.
        assert_eq!(
            hex(&md5(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            )),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
        assert_eq!(string_hash("hello"), 99_162_322);
        assert_eq!(string_hash("polygenelubricants"), i32::MIN);
        // Buckets by the low bits of the hash: "zz" (3904) is in bucket 0, "a" (97) in bucket 1.
        let order = hash_set_order(["b", "a", "c", "zz", "a"].map(String::from));
        assert_eq!(order, ["zz", "a", "b", "c"]);
    }

    #[test]
    fn doubles_read_as_java_writes_them() {
        for (value, text) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (2.5, "2.5"),
            (10_000.0, "10000.0"),
            (0.001, "0.001"),
            (0.0001, "1.0E-4"),
            (0.000_15, "1.5E-4"),
            (1e7, "1.0E7"),
            (1.234_5e10, "1.2345E10"),
            (9_999_999.0, "9999999.0"),
            (123.456, "123.456"),
            (-0.5, "-0.5"),
            (0.1 + 0.2, "0.30000000000000004"),
        ] {
            assert_eq!(double_to_string(value), text, "{value}");
        }
    }

    #[test]
    fn dates_match_local_date() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(epoch_day(2024, 1, 1), 19_723);
        assert_eq!(epoch_day(2000, 2, 29), 11_016);
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(day_of_week(0), 4);
        assert_eq!(day_of_week(19_723), 1);
        assert_eq!(day_of(-1, 0), -1);
        assert_eq!(day_of(86_399, 1), 1);
    }
}
