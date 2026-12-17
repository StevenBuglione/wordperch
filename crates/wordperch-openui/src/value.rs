//! The values a program evaluates to.

use std::sync::Arc;

/// A value: what a component's prop holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// A JavaScript number: `NaN` and the infinities included.
    Number(f64),
    String(Arc<str>),
    Array(Arc<[Value]>),
    /// An object's entries in the order they were first written.
    Object(Arc<[(String, Value)]>),
    Element(Arc<Element>),
}

/// A component and its props, in the order its catalogue entry lists them. A prop the program left out is absent.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub name: String,
    pub props: Vec<(String, Value)>,
}

impl Element {
    /// A prop's value, `None` when the program left it out.
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.iter().find(|(key, _)| key == name).map(|(_, value)| value)
    }

    /// A prop that holds a string.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.prop(name) {
            Some(Value::String(s)) => Some(s),
            _ => None,
        }
    }

    /// The components in the `children` prop, or `None` when it holds something else. No `children` is no children.
    pub fn children(&self) -> Option<Vec<Arc<Element>>> {
        match self.prop("children") {
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| match item {
                    Value::Element(e) => Some(Arc::clone(e)),
                    _ => None,
                })
                .collect(),
            _ => Some(Vec::new()),
        }
    }
}

/// JavaScript's `String(number)` (`JsCoercion.numToStr`): the shortest digits that read back as the same number.
pub(crate) fn number_text(d: f64) -> String {
    if d.is_nan() {
        return "NaN".to_owned();
    }
    if d == 0.0 {
        return "0".to_owned();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if d < 0.0 {
        return format!("-{}", number_text(-d));
    }
    // Rust's `{:e}` writes the shortest round-trip digits, as Java's search over BigDecimal precisions finds them.
    let scientific = format!("{d:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let n = exponent.parse::<i64>().unwrap_or(0) + 1;
    let zeros = |count: i64| "0".repeat(usize::try_from(count).unwrap_or(0));
    if k <= n && n < 22 {
        format!("{digits}{}", zeros(n - k))
    } else if (1..22).contains(&n) {
        let (int, frac) = digits.split_at(usize::try_from(n).unwrap_or(0));
        format!("{int}.{frac}")
    } else if n > -6 && n <= 0 {
        format!("0.{}{digits}", zeros(-n))
    } else {
        let (first, rest) = digits.split_at(1);
        let dot = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{dot}e{}{}", if n > 0 { '+' } else { '-' }, (n - 1).abs())
    }
}

#[cfg(test)]
mod tests {
    use super::number_text;

    #[test]
    fn numbers_read_as_javascript_writes_them() {
        for (n, text) in [
            (0.0, "0"),
            (-0.0, "0"),
            (7.0, "7"),
            (-2.5, "-2.5"),
            (2.5, "2.5"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (123_456_789_012_345_680.0, "123456789012345680"),
            (1e-7, "1e-7"),
            (1.5e-6, "0.0000015"),
            (0.1 + 0.2, "0.30000000000000004"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(number_text(n), text, "{n}");
        }
    }
}
