use wordperch_domain::json::{self, Element};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Literal(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Value(Json),
    NotJson,
    Unsure,
}

const MAX_DEPTH: usize = 256;

impl Json {
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Literal(raw) | Self::String(raw) => Some(raw),
            Self::Null | Self::Array(_) | Self::Object(_) => None,
        }
    }

    pub const fn is_value_primitive(&self) -> bool {
        matches!(self, Self::Literal(_) | Self::String(_))
    }

    pub fn write(&self, out: &mut String) -> Result<(), String> {
        match self {
            Self::Null => out.push_str("null"),
            Self::Literal(raw) => out.push_str(&literal(raw)?),
            Self::String(s) => out.push_str(&quote(s)),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out)?;
                }
                out.push(']');
            }
            Self::Object(members) => {
                out.push('{');
                for (i, (key, value)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&quote(key));
                    out.push(':');
                    value.write(out)?;
                }
                out.push('}');
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, String> {
        let mut out = String::new();
        self.write(&mut out)?;
        Ok(out)
    }
}

fn literal(raw: &str) -> Result<String, String> {
    use wordperch_domain::java::{self, number};
    if let Some(long) = number::to_long_or_null(raw) {
        return Ok(long.to_string());
    }
    if let Some(unsigned) = number::to_ulong_or_null(raw) {
        return Ok(unsigned.to_string());
    }
    if let Some(double) = number::parse_double(raw) {
        if !double.is_finite() {
            return Err(format!(
                "Unexpected special floating-point value {}. By default, non-finite floating point values are \
                 prohibited because they do not conform JSON specification.\nIt is possible to deserialize them using \
                 'JsonBuilder.allowSpecialFloatingPointValues = true'",
                java::double_to_string(double)
            ));
        }
        return Ok(java::double_to_string(double));
    }
    Ok(match raw {
        "true" | "false" => raw.to_owned(),
        _ => quote(raw),
    })
}

pub fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| unreachable!("a string always serializes"))
}

impl From<Element> for Json {
    fn from(element: Element) -> Self {
        match element {
            Element::Null => Self::Null,
            Element::Literal { content, quoted: true } => Self::String(content),
            Element::Literal { content, quoted: false } => Self::Literal(content),
            Element::Array(items) => Self::Array(items.into_iter().map(Self::from).collect()),
            Element::Object(members) => Self::Object(members.into_iter().map(|(k, v)| (k, Self::from(v))).collect()),
        }
    }
}

pub fn parse(bytes: &[u8]) -> Parsed {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Parsed::NotJson;
    };
    if depth(text.as_bytes()) > MAX_DEPTH {
        return Parsed::Unsure;
    }
    json::element(text).map_or(Parsed::NotJson, |element| Parsed::Value(element.into()))
}

fn depth(text: &[u8]) -> usize {
    let (mut depth, mut deepest, mut quoted, mut escaped) = (0_usize, 0, false, false);
    for &byte in text {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b'[' | b'{' if !quoted => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b']' | b'}' if !quoted => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Json {
        match parse(text.as_bytes()) {
            Parsed::Value(v) => v,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn keeps_literals_as_written() {
        let v = value(r#" {"id": 1.5E3, "a":[-0, 2, TRUE, hi, true], "s":"\u00e9\ud83d\ude00\n"} "#);
        assert_eq!(
            v.to_json().unwrap(),
            r#"{"id":1500.0,"a":[0,2,"TRUE","hi",true],"s":"é😀\n"}"#
        );
        assert_eq!(v.get("id").and_then(Json::content), Some("1.5E3"));
    }

    #[test]
    fn refuses_what_is_not_json() {
        for text in [
            "",
            "  \n",
            "{nope",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "}",
            "{\"a\":1}x",
            "\"\\x\"",
            "{\"a\":\"b",
            "[1,]",
        ] {
            assert_eq!(parse(text.as_bytes()), Parsed::NotJson, "{text:?}");
        }
        assert_eq!(parse(b"\"\xff\""), Parsed::NotJson);
    }

    #[test]
    fn writes_literals_in_their_canonical_form() {
        for (raw, written) in [
            ("1", "1"),
            ("01", "1"),
            ("-0", "0"),
            ("+1", "1"),
            ("\u{663}", "3"),
            ("1.0", "1.0"),
            ("1.50", "1.5"),
            ("1e2", "100.0"),
            ("1e20", "1.0E20"),
            ("1e-7", "1.0E-7"),
            ("0.001", "0.001"),
            ("12345678901234567890", "12345678901234567890"),
            ("123456789012345678901", "1.2345678901234568E20"),
            ("-9223372036854775809", "-9.223372036854776E18"),
            (".5", "0.5"),
            ("1.", "1.0"),
            ("2e-324", "0.0"),
            ("1.0000000000000001", "1.0"),
            ("true", "true"),
            ("false", "false"),
            ("TRUE", "\"TRUE\""),
            ("hello", "\"hello\""),
            ("1e", "\"1e\""),
            ("0x10", "\"0x10\""),
            ("1_0", "\"1_0\""),
            ("-", "\"-\""),
            ("nUll", "\"nUll\""),
        ] {
            assert_eq!(literal(raw).as_deref(), Ok(written), "{raw}");
        }
        for raw in ["1e400", "NaN", "-Infinity"] {
            assert!(
                literal(raw)
                    .unwrap_err()
                    .starts_with("Unexpected special floating-point value "),
                "{raw}"
            );
        }
    }

    #[test]
    fn reads_the_lenient_forms() {
        assert_eq!(value("tru"), Json::Literal("tru".into()));
        assert_eq!(value("{\"a\":01}").to_json().unwrap(), "{\"a\":1}");
        assert_eq!(
            value("{\"a\":1,\"b\":3,\"a\":2}").to_json().unwrap(),
            "{\"a\":2,\"b\":3}"
        );
        assert_eq!(value("\"\\ud800\""), Json::String("?".into()));
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert_eq!(parse(deep.as_bytes()), Parsed::Unsure);
        assert_eq!(depth(br#"["[[[", {"a":"\"["}]"#), 2);
    }
}
