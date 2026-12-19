use wordperch_core::db::Db;
use wordperch_core::json::Element;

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

impl Json {
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            Self::Null | Self::Literal(_) | Self::String(_) | Self::Array(_) => None,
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
                    separate(out, i);
                    item.write(out)?;
                }
                out.push(']');
            }
            Self::Object(members) => {
                out.push('{');
                for (i, (key, value)) in members.iter().enumerate() {
                    separate(out, i);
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

fn separate(out: &mut String, index: usize) {
    if index > 0 {
        out.push(',');
    }
}

pub fn literal(raw: &str) -> Result<String, String> {
    use wordperch_core::java::{self, number};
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

pub trait JsonCalls<D: Db> {
    fn parse(bytes: &[u8]) -> Parsed;
}
