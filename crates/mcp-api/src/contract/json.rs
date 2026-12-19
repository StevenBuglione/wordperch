use wordperch_core::db::Db;

use super::{held, some};
use crate::json::{Json, JsonCalls, Parsed, literal, quote};

const DEPTH: usize = 256;

fn value<D: Db, M: JsonCalls<D>>(text: &str) -> Result<Json, String> {
    match M::parse(text.as_bytes()) {
        Parsed::Value(value) => Ok(value),
        other @ (Parsed::NotJson | Parsed::Unsure) => held::<Json, _>(text, Err(other)),
    }
}

fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

pub fn literals_are_written_in_their_canonical_form<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: JsonCalls<D>,
{
    let body = value::<D, M>(r#" {"id": 1.5E3, "a":[-0, 2, TRUE, hi, true, null], "s":"\u00e9\n"} "#)?;
    assert_eq!(
        held("write the body", body.to_json())?,
        r#"{"id":1500.0,"a":[0,2,"TRUE","hi",true,null],"s":"é\n"}"#
    );
    assert_eq!(body.get("id").and_then(Json::content), Some("1.5E3"));
    assert_eq!(body.get("s"), Some(&Json::String("é\n".to_owned())));
    assert!(body.get("missing").is_none());
    assert!(some("the id", body.get("id"))?.is_value_primitive());
    assert!(!some("the array", body.get("a"))?.is_value_primitive());
    assert_eq!(some("the array", body.get("a"))?.content(), None);
    assert_eq!(Json::Null.content(), None);
    let repeated = value::<D, M>(r#"{"a":1,"b":3,"a":2}"#)?;
    assert_eq!(held("write repeated keys", repeated.to_json())?, r#"{"a":2,"b":3}"#);
    assert_eq!(value::<D, M>("tru")?, Json::Literal("tru".to_owned()));
    for (raw, written) in [
        ("01", "1"),
        ("-0", "0"),
        ("+1", "1"),
        ("1.50", "1.5"),
        ("1e2", "100.0"),
        ("1e20", "1.0E20"),
        ("12345678901234567890", "12345678901234567890"),
        ("123456789012345678901", "1.2345678901234568E20"),
        (".5", "0.5"),
        ("true", "true"),
        ("false", "false"),
        ("TRUE", "\"TRUE\""),
        ("0x10", "\"0x10\""),
        ("nUll", "\"nUll\""),
    ] {
        assert_eq!(literal(raw).as_deref(), Ok(written), "{raw}");
    }
    for raw in ["1e400", "NaN", "-Infinity"] {
        let refused = literal(raw).err().unwrap_or_default();
        assert!(
            refused.starts_with("Unexpected special floating-point value "),
            "{raw}: {refused}"
        );
    }
    let infinite = Json::Array(vec![Json::Literal("1e400".to_owned())]);
    assert!(infinite.to_json().is_err());
    assert_eq!(quote("say \"hi\""), r#""say \"hi\"""#);
    Ok(())
}

pub fn bodies_that_are_not_json_or_too_deep_are_not_values<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: JsonCalls<D>,
{
    for text in [
        "",
        "  \n",
        "{nope",
        "{\"a\":1,}",
        "{\"a\" 1}",
        "}",
        "{\"a\":1}x",
        "\"\\x\"",
        "[1,]",
    ] {
        assert_eq!(M::parse(text.as_bytes()), Parsed::NotJson, "{text:?}");
    }
    assert_eq!(M::parse(b"\"\xff\""), Parsed::NotJson);
    assert!(matches!(M::parse(nested(DEPTH).as_bytes()), Parsed::Value(_)));
    assert_eq!(M::parse(nested(DEPTH + 1).as_bytes()), Parsed::Unsure);
    let quoted = format!(r#"["{}"]"#, "[".repeat(DEPTH * 2));
    assert!(matches!(M::parse(quoted.as_bytes()), Parsed::Value(_)));
    let escaped = format!(r#"["\"{}"]"#, "{".repeat(DEPTH * 2));
    assert!(matches!(M::parse(escaped.as_bytes()), Parsed::Value(_)));
    Ok(())
}
