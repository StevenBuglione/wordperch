//! Metadata schedules' next runs against the JDK's (`tests/fixtures/time/zones.json`, made by the Kotlin server's
//! `ZoneVectorsTest`): daily and weekly wall times around each 2025 transition of zones with gaps, overlaps, negative
//! and half-hour daylight time and a skipped day, then the refusals. None of these zones' rules changed after the
//! JDK's tzdb 2026b.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use serde_json::Value;
use wordperch_accounts::Error;
use wordperch_domain::java;
use wordperch_study::metadata::next_run;

#[test]
fn next_runs_match_next_recurring_instant_utc() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/time/zones.json");
    let vectors: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let cases = vectors["schedules"].as_array().unwrap();
    assert_eq!(cases.len(), 371);
    for case in cases {
        let zone = case["zone"].as_str().unwrap();
        let day = case["dayOfWeek"].as_i64().map(|d| i32::try_from(d).unwrap());
        let found = next_run(
            case["rule"].as_str().unwrap(),
            case["localTime"].as_str().unwrap(),
            day,
            zone,
            case["after"].as_i64().unwrap(),
        );
        match (found, case["refused"].as_str()) {
            (Ok(next), None) => {
                assert_eq!(Some(next), case["next"].as_i64(), "{case}");
                let local = java::zone_of(zone).unwrap().date_time(next);
                assert_eq!(Some(local.as_str()), case["nextLocal"].as_str(), "{case}");
            }
            (Err(Error::Failure(code)), Some(refused)) => assert_eq!(code, refused, "{case}"),
            (found, _) => panic!("{case}: {found:?}"),
        }
    }
}
