use std::fs;

use wordperch_content::fonts;
use wordperch_core::numeric::Wrap;

use super::{fixture, root, sha256_hex, str_of};

#[test]
fn fonts_are_checked_and_normalised_as_recorded() {
    let vectors = fixture("fonts.json");
    let mut checked = 0;
    for v in vectors["fonts"].as_array().unwrap() {
        let input = str_of(&v["input"]);
        let path = if input.starts_with("corpus/") {
            root().join(input)
        } else {
            root().join("..").join(input)
        };
        let mut bytes = fs::read(path).unwrap();
        for d in v["damage"].as_array().unwrap() {
            let (at, value) = (d[0].as_i64().unwrap(), d[1].as_u64().unwrap());
            match usize::try_from(at) {
                Ok(at) => bytes[at] = Wrap::<u8>::wrap(value),
                Err(_) => bytes.truncate(usize::try_from(value).unwrap()),
            }
        }
        let label = format!("{input} {}", v["damage"]);
        let got = match fonts::check(&bytes) {
            Ok(f) => serde_json::json!({"font": {"format": f.format, "family": f.family, "style": f.style,
                "glyphs": f.glyphs, "variable": f.variable, "weight": f.weight, "italic": f.italic,
                "scripts": f.scripts, "sfntLength": f.sfnt.len(), "sfntSha256": sha256_hex(&f.sfnt)}}),
            Err(refusal) => serde_json::json!({"refused": refusal.code()}),
        };
        let expected = v.get("font").map_or_else(
            || serde_json::json!({"refused": v["refused"]}),
            |f| serde_json::json!({ "font": f }),
        );
        assert_eq!(got, expected, "{label}");
        checked += 1;
    }
    assert!(checked >= 120, "only {checked} font vectors");
}
