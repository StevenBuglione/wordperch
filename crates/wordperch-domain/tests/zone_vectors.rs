//! Region time zones against the JDK's (`tests/fixtures/time/zones.json`, made by the Kotlin server's
//! `ZoneVectorsTest` on JDK 17 with tzdb 2026b): what `ZoneId.of` makes of each name, an instant in each zone as
//! `ZonedDateTime.toString` writes it with its day and offset, and a digest per zone of instants from 1900 to 2100.
//! The metadata schedules' cases are `wordperch-study`'s.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_domain::java::{self, Refusal};

/// Zones whose rules changed in a tzdb release after the JDK's 2026b, where the system's newer data answers otherwise,
/// as an updated JDK would: Morocco stays on +00 from 20 September 2026 (Nix's tzdb 2026e, read the same by Python's
/// `zoneinfo`). Alberta and Manitoba (`America/Edmonton`, `America/Winnipeg` and their links), which
/// stay on daylight time from November 2026, aren't among the vectors' zones.
const CHANGED_AFTER_2026B: [&str; 1] = ["Africa/Casablanca"];

fn vectors() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/time/zones.json");
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

#[test]
fn the_vectors_name_the_jdk_and_its_tzdb() {
    let jdk = &vectors()["jdk"];
    assert_eq!((text(&jdk["version"]), text(&jdk["tzdb"])), ("17", "2026b"));
}

#[test]
fn names_read_as_zone_id_of() {
    for case in vectors()["names"].as_array().unwrap() {
        let name = text(&case["name"]);
        match java::zone_of(name) {
            Ok(zone) => {
                assert_eq!(Some(zone.id()), case["id"].as_str(), "{name:?}");
                assert_eq!(
                    Some(zone.normalized().as_str()),
                    case["normalized"].as_str(),
                    "{name:?}"
                );
            }
            Err(refusal) => {
                let class = match refusal {
                    Refusal::Invalid(_) => "java.time.DateTimeException",
                    Refusal::Unknown(_) => "java.time.zone.ZoneRulesException",
                };
                assert_eq!(Some(class), case["error"].as_str(), "{name:?}");
                assert_eq!(Some(refusal.message()), case["message"].as_str(), "{name:?}");
            }
        }
        assert_eq!(java::zone(Some(name)).id(), text(&case["stats"]), "{name:?}");
    }
}

/// The zones that answer otherwise than the vectors, each with its first difference.
fn differences(check: impl Fn(&Value) -> Result<(), String>, cases: &[Value]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for case in cases {
        let zone = text(&case["zone"]).to_owned();
        if let Err(why) = check(case)
            && !out.iter().any(|(z, _)| *z == zone)
        {
            out.push((zone, why));
        }
    }
    out
}

fn only_changed_zones(differences: &[(String, String)]) {
    let unexpected: Vec<_> = differences
        .iter()
        .filter(|(zone, _)| !CHANGED_AFTER_2026B.contains(&zone.as_str()))
        .collect();
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}

#[test]
fn instants_read_as_zoned_date_time() {
    let check = |case: &Value| {
        let zone = java::zone_of(text(&case["zone"])).unwrap();
        let at = case["at"].as_i64().unwrap();
        let day = zone.day_of(at);
        let found = (
            zone.date_time(at),
            java::local_date(day),
            day,
            i64::from(zone.offset_at(at)),
        );
        let expected = (
            text(&case["zoned"]).to_owned(),
            text(&case["date"]).to_owned(),
            case["epochDay"].as_i64().unwrap(),
            case["offset"].as_i64().unwrap(),
        );
        if found == expected {
            Ok(())
        } else {
            Err(format!("at {at}: {found:?}, not {expected:?}"))
        }
    };
    only_changed_zones(&differences(check, vectors()["instants"].as_array().unwrap()));
}

/// `JavaRuleVectors.SplitMix`.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> i64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)).cast_signed()
    }
}

/// The SHA-256 of `<epoch second> <ZonedDateTime>` lines.
fn digest(zone: &java::Zone, instants: impl Iterator<Item = i64>) -> String {
    let mut sha = Sha256::new();
    for at in instants {
        sha.update(format!("{at} {}\n", zone.date_time(at)).as_bytes());
    }
    sha.finalize().iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// `ZoneVectorsTest.sweep`: instants from 1900 to 2100.
fn sweep(zone: &java::Zone, count: u64) -> String {
    const FIRST: i64 = -2_208_988_800;
    const LAST: i64 = 4_102_444_800;
    let mut random = SplitMix(0x5EF0_0000);
    digest(zone, (0..count).map(|_| FIRST + random.next().rem_euclid(LAST - FIRST)))
}

#[test]
fn sweeps_from_1900_to_2100_match() {
    let check = |case: &Value| {
        let zone = java::zone_of(text(&case["zone"])).unwrap();
        let digest = sweep(&zone, case["count"].as_u64().unwrap());
        if digest == text(&case["sha256"]) {
            Ok(())
        } else {
            Err(digest)
        }
    };
    only_changed_zones(&differences(check, vectors()["sweeps"].as_array().unwrap()));
}

/// The JDK's own `SystemV` zones, which no system database holds, against digests recorded from JDK 17 (tzdb 2026b):
/// `ZoneVectorsTest.sweep`'s instants, and every half hour of 1899 to 1900 and 1972 to 1977, where daylight time
/// begins and the 1974 and 1975 dates differ.
#[test]
fn system_v_zones_match_the_jdk() {
    for (name, expected) in SYSTEM_V_SWEEPS {
        assert_eq!(sweep(&java::zone_of(name).unwrap(), 4_000), expected, "{name}");
    }
    let (first, second) = (-2_240_524_800_i64..-2_177_452_800, 63_072_000_i64..252_460_800);
    for (name, expected) in SYSTEM_V_HALF_HOURS {
        let instants = first.clone().step_by(1_800).chain(second.clone().step_by(1_800));
        assert_eq!(digest(&java::zone_of(name).unwrap(), instants), expected, "{name}");
    }
}

const SYSTEM_V_SWEEPS: [(&str, &str); 13] = [
    (
        "SystemV/AST4",
        "7bbf8ad5269cabb309da1924df2eb7a7e4184a0fd8af7cab0192e37ed24f6c4a",
    ),
    (
        "SystemV/AST4ADT",
        "ba69ad28fdb7a1ce54402f199142c79a5fbd1596e661be7b0270d501e9eda23e",
    ),
    (
        "SystemV/EST5",
        "d8737b81e01f706a5e84d9c981cb6b5ceedfad8c1973bd6550f69d3a2e3ef2cf",
    ),
    (
        "SystemV/EST5EDT",
        "3c5d337fc10cb4ad48dd1ebf8014b66c29b0b6d38ba1851ff793b58abd31e7b9",
    ),
    (
        "SystemV/CST6",
        "e5e41e59432cfc9708d2c5cdaae731d9038f680513011b2d1d2342f26af5ac21",
    ),
    (
        "SystemV/CST6CDT",
        "df33480c78fe33071364ed8f268f8fbc5c99e122813dd6bfcd4a50beabb5a4dd",
    ),
    (
        "SystemV/MST7",
        "f1b41f518bc092e162308de6c749e3fae62ae3d50e64ae97197fecb29101f2f3",
    ),
    (
        "SystemV/MST7MDT",
        "041638e054bd889f629517a173426df62bc661752ce46f6b2225ee47810c0972",
    ),
    (
        "SystemV/PST8",
        "0ebd5b22f8b69cdec56635e1f1021949f5cb720c92b9fcd0edd7224691ac45c1",
    ),
    (
        "SystemV/PST8PDT",
        "58b0871963e89e5a306cf11e7bcfff01750e12680db5512aba500f5ab93a3ab4",
    ),
    (
        "SystemV/YST9",
        "03c180b8e8835a89bade46f4d48a08e4a596c6a5424a043352c5f6251132f426",
    ),
    (
        "SystemV/YST9YDT",
        "a528891ed61b89b4ab30babb4186e6fffbf8e87b2c86c5eb66ce00b249ae448f",
    ),
    (
        "SystemV/HST10",
        "b224596330c86413bc7fd4bd763d014bd4f9e98e6c3ba785b5c645aa2bb4e956",
    ),
];

const SYSTEM_V_HALF_HOURS: [(&str, &str); 3] = [
    (
        "SystemV/AST4ADT",
        "b576b1b39320ed09da1ed995a134807e033201fd7d2492e1324b04f6a36a8460",
    ),
    (
        "SystemV/EST5EDT",
        "21f0bb66bfbc1fd95bdf34f61659d3a1f973dade22c909ba87c191ab84894780",
    ),
    (
        "SystemV/YST9YDT",
        "0beb020069ca552f542d92c5c22f7fdc29c4a1cb0af42c79cdb0298aa6a4f3a4",
    ),
];
