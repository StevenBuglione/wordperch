//! The query string as Ktor on Netty reads it: `NettyApplicationRequest.queryParameters`, which is Netty's
//! `QueryStringDecoder` (UTF-8, at most 1024 parameters, `;` an ordinary character). Every name and value is
//! percent-decoded with `+` as a space, bytes that aren't UTF-8 becoming U+FFFD as the JDK replaces them, and a name
//! without `=` has the value `""`. An escape that isn't two hex digits fails the whole query, and Ktor then answers
//! every route it found with [`refused`] before any of the route's own code runs.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

/// The most parameters Netty decodes; the rest of the query is never read.
const LIMIT: usize = 1024;

/// A query with an escape Netty can't decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Undecodable;

/// A decoded query: each name once, in the order first seen, with all its values.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Query(Vec<(String, Vec<String>)>);

impl Query {
    /// The query of `uri` (everything after its first `?`).
    pub(crate) fn of(uri: &Uri) -> Result<Self, Undecodable> {
        Self::parse(uri.query().unwrap_or_default())
    }

    /// `QueryStringDecoder.decodeParams`.
    pub(crate) fn parse(raw: &str) -> Result<Self, Undecodable> {
        let mut query = Self::default();
        let bytes = raw.as_bytes();
        let (mut name, mut value): (usize, Option<usize>) = (0, None);
        let mut end = bytes.len();
        let mut added = 0;
        for (i, b) in bytes.iter().enumerate() {
            match b {
                b'=' if name == i => name = i + 1,
                b'=' if value.is_none_or(|v| v < name) => value = Some(i + 1),
                b'&' => {
                    if query.add(raw, name, value, i)? {
                        added += 1;
                        if added == LIMIT {
                            return Ok(query);
                        }
                    }
                    (name, value) = (i + 1, None);
                }
                b'#' => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        query.add(raw, name, value, end)?;
        Ok(query)
    }

    /// `addParam`: the pair from `name` to `end`, its value from `value` if it has one.
    fn add(&mut self, raw: &str, name: usize, value: Option<usize>, end: usize) -> Result<bool, Undecodable> {
        if name >= end {
            return Ok(false);
        }
        let value = value.filter(|v| *v > name).unwrap_or(end + 1);
        let key = decode(&raw[name..value - 1])?;
        let text = if value <= end {
            decode(&raw[value..end])?
        } else {
            String::new()
        };
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, values)) => values.push(text),
            None => self.0.push((key, vec![text])),
        }
        Ok(true)
    }

    /// `call.parameters[name]`: the first value.
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.all(name).first().map(String::as_str)
    }

    /// `getAll(name)`, empty when it's absent.
    pub(crate) fn all(&self, name: &str) -> &[String] {
        self.0
            .iter()
            .find(|(k, _)| k == name)
            .map_or(&[], |(_, values)| values.as_slice())
    }

    /// Every name with its values, in order.
    pub(crate) fn entries(&self) -> &[(String, Vec<String>)] {
        &self.0
    }
}

/// `QueryStringDecoder.decodeComponent`: `+` is a space, and each run of `%XX` escapes is one byte string, decoded
/// as `new String(bytes, UTF_8)` does.
fn decode(text: &str) -> Result<String, Undecodable> {
    if !text.contains(['%', '+']) {
        return Ok(text.to_owned());
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut run = Vec::new();
    let mut i = 0;
    let mut plain = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        out.push_str(&text[plain..i].replace('+', " "));
        run.clear();
        while i < bytes.len() && bytes[i] == b'%' {
            let pair = bytes.get(i + 1..i + 3).ok_or(Undecodable)?;
            let hex = std::str::from_utf8(pair).map_err(|_| Undecodable)?;
            let byte = u8::from_str_radix(hex, 16)
                .ok()
                .filter(|_| pair.iter().all(u8::is_ascii_hexdigit));
            run.push(byte.ok_or(Undecodable)?);
            i += 3;
        }
        out.push_str(&wordperch_domain::java::utf8::lossy(&run));
        plain = i;
    }
    out.push_str(&text[plain..].replace('+', " "));
    Ok(out)
}

/// Ktor's reply to a query it can't decode: `BadRequestException("Unable to decode query parameters")`.
pub(crate) fn refused() -> Response {
    let mut response = (StatusCode::BAD_REQUEST, Body::from("Unable to decode query parameters")).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(raw: &str) -> Vec<(String, Vec<String>)> {
        Query::parse(raw).map_or_default(|q| q.0)
    }

    #[test]
    fn reads_a_query_as_netty_does() {
        let owned = |items: &[(&str, &[&str])]| {
            items
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            pairs("b=2&a=1&b=3&c&d=x+y%21&&=e&f==g;h"),
            owned(&[
                ("b", &["2", "3"]),
                ("a", &["1"]),
                ("c", &[""]),
                ("d", &["x y!"]),
                ("e", &[""]),
                ("f", &["=g;h"])
            ])
        );
        assert_eq!(pairs("a=%ed%a0%80%c3%a9"), owned(&[("a", &["\u{FFFD}é"])]));
        assert_eq!(pairs("a+b=1#c=%zz"), owned(&[("a b", &["1"])]));
        for bad in ["a=%zz", "a=%2", "%=1", "a%2=1", "a=%", "a=%é1"] {
            assert_eq!(Query::parse(bad), Err(Undecodable), "{bad}");
        }
        let many = "a=1&".repeat(LIMIT) + "b=%zz";
        assert_eq!(Query::parse(&many).map(|q| q.all("a").len()), Ok(LIMIT));
    }
}
