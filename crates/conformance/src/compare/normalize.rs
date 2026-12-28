use serde_json::{Map, Value};

use super::identity::{
    Ids, RANDOM_QUERY, is_identifier, is_random_name, is_time_name, looks_like_iso_time, split_uuid, tokens,
};
use crate::client::Exchange;

const RECORDED: [&str; 7] = [
    "everydayRecords",
    "developmentRecords",
    "oldest",
    "problems",
    "timings",
    "records",
    "bytes",
];

pub fn normalize(value: &Value, key: Option<&str>, ids: &mut Ids) -> Value {
    if let Some(key) = key {
        if is_random_name(key) && !value.is_null() {
            let blob = value
                .as_str()
                .and_then(|t| t.strip_prefix("<blob "))
                .and_then(|t| t.split(" bytes").next());
            return Value::String(blob.map_or_else(|| "<random>".into(), |n| format!("<random blob {n} bytes>")));
        }
        if is_time_name(key) && (value.is_number() || value.as_str().is_some_and(looks_like_iso_time)) {
            return Value::String("<time>".into());
        }
    }
    if let Value::String(text) = value
        && let Some(mask) = mask_secret(key, text)
    {
        return Value::String(mask);
    }
    match value {
        Value::String(text) if key == Some("text") && text.starts_with(['{', '[']) => {
            match serde_json::from_str::<Value>(text) {
                Ok(inner @ (Value::Object(_) | Value::Array(_))) => {
                    Value::String(normalize(&inner, None, ids).to_string())
                }
                _ => Value::String(normalize_text(text, ids)),
            }
        }
        Value::String(text) => Value::String(normalize_text(text, ids)),
        Value::Array(items) => Value::Array(items.iter().map(|v| normalize(v, None, ids)).collect()),
        Value::Object(map) => {
            let timed = map
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| is_time_name(name) || name.starts_with("inbox.seenAt:"));
            let mut out = Map::new();
            let server_info = key == Some("serverInfo");
            let overview = map.contains_key("uptimeSeconds") && map.contains_key("health");
            let fills_a_disk = map.get("kind").and_then(Value::as_str) == Some("disk_full");
            let recorded =
                map.contains_key("everydayRecords") || map.contains_key("problems") && map.contains_key("timings");
            for (k, v) in map {
                if recorded && RECORDED.contains(&k.as_str()) {
                    out.insert(k.clone(), Value::String("<measure>".into()));
                    continue;
                }
                if fills_a_disk && k == "name" {
                    out.insert(k.clone(), measured(v));
                    continue;
                }
                if server_info && k == "version" {
                    out.insert(k.clone(), Value::String("<version>".into()));
                    continue;
                }
                if overview && (k == "uptimeSeconds" || k == "health") {
                    out.insert(k.clone(), measured(v));
                    continue;
                }
                let numeric = v.is_number()
                    || v.as_str()
                        .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()));
                let value = if timed && k == "value" && numeric {
                    Value::String("<time>".into())
                } else {
                    normalize(v, Some(k), ids)
                };
                out.insert(k.clone(), value);
            }
            Value::Object(out)
        }
        other @ (Value::Null | Value::Bool(_) | Value::Number(_)) => other.clone(),
    }
}

fn measured(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(map.keys().map(|k| (k.clone(), measured(&Value::Null))).collect()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Value::String("<measure>".into())
        }
    }
}

fn is_token(text: &str) -> bool {
    text.len() == 43
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

pub(super) fn chosen_by_id<'a>(target: &str, body: &'a Value) -> std::borrow::Cow<'a, Value> {
    let path = target.split('?').next().unwrap_or(target);
    if path.ends_with("/devices/now") || path.ends_with("/display/commands") {
        return std::borrow::Cow::Owned(without_the_start(body));
    }
    let listed = path.ends_with("/authors");
    if !listed && !path.ends_with("/search") {
        return std::borrow::Cow::Borrowed(body);
    }
    let mut body = body.clone();
    if let Some(lines) = body.get_mut("xml").and_then(Value::as_array_mut).filter(|_| listed) {
        lines.iter_mut().for_each(any_cover);
    }
    if let Some(authors) = body.get_mut("authors").and_then(Value::as_array_mut) {
        for author in authors {
            if let Some(cover) = author.get_mut("cover").filter(|c| c.is_string()) {
                *cover = Value::String("<one of their books>".into());
            }
        }
    }
    std::borrow::Cow::Owned(body)
}

fn without_the_start(body: &Value) -> Value {
    let mut body = body.clone();
    if let Some(server) = body.get_mut("server").filter(|s| s.is_string()) {
        *server = Value::String("<this start>".into());
    }
    for mark in ["version", "changed"] {
        if let Some(mark) = body.get_mut(mark)
            && let Some((_, counted)) = mark.as_str().and_then(|m| m.split_once('-'))
        {
            *mark = Value::String(format!("<this start>-{counted}"));
        }
    }
    body
}

fn any_cover(line: &mut Value) {
    let Some(text) = line
        .as_str()
        .filter(|t| t.starts_with("<link rel=\"http://opds-spec.org/image"))
    else {
        return;
    };
    let href = text.find("/books/").zip(text.find("/cover\""));
    if let Some((from, to)) = href.filter(|(from, to)| from < to) {
        *line = Value::String(format!("{}/books/<one of their books>{}", &text[..from], &text[to..]));
    }
}

fn is_sealed_cursor(text: &str) -> bool {
    let sealed = text.strip_prefix("live.").unwrap_or(text);
    sealed.len() >= 40
        && sealed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(super) fn mask_cursor(target: &str) -> std::borrow::Cow<'_, str> {
    let Some((path, query)) = target.split_once('?') else {
        return target.into();
    };
    if !query
        .split('&')
        .any(|p| p.strip_prefix("cursor=").is_some_and(is_sealed_cursor))
    {
        return target.into();
    }
    let masked: Vec<&str> = query
        .split('&')
        .map(|p| match p.strip_prefix("cursor=") {
            Some(c) if is_sealed_cursor(c) => "cursor=<cursor>",
            _ => p,
        })
        .collect();
    format!("{path}?{}", masked.join("&")).into()
}

fn is_pairing_code(text: &str) -> bool {
    text.len() == 8 && text.bytes().all(|b| b"23456789BCDFGHJKMNPQRSTVWXYZ".contains(&b))
}

pub fn mask_secret(key: Option<&str>, text: &str) -> Option<String> {
    for prefix in ["wpk_", "wpa_", "wpt_"] {
        if let Some(rest) = text.strip_prefix(prefix)
            && rest.len() >= 16
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Some(format!("<{prefix}key>"));
        }
    }
    match key {
        Some("code") if is_pairing_code(text) => Some("<pairing code>".into()),
        Some("nextCursor") if is_sealed_cursor(text) => Some("<cursor>".into()),
        Some("login")
            if text.len() == 13 && text.starts_with("wp-") && text[3..].bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            Some("<app login>".into())
        }
        Some("destination" | "label" | "model" | "name")
            if text
                .strip_prefix("127.0.0.1:")
                .is_some_and(|port| port.len() == 5 && port.bytes().all(|b| b.is_ascii_digit())) =>
        {
            Some("127.0.0.1:<test port>".into())
        }
        _ if is_token(text) => Some("<token>".into()),
        _ => None,
    }
}

pub fn normalize_header(name: &str, value: &str, ids: &mut Ids) -> String {
    match name {
        "set-cookie" => normalize_cookie(value),
        "location" => normalize_location(value, ids),
        "retry-after" if !value.trim().is_empty() && value.trim().bytes().all(|b| b.is_ascii_digit()) => {
            "<seconds>".into()
        }
        "retry-after" | "x-ratelimit-reset" => "<time>".into(),
        "vary" => {
            let mut parts: Vec<String> = value.split(',').map(|p| p.trim().to_ascii_lowercase()).collect();
            parts.sort();
            parts.join(", ")
        }
        _ => value.to_owned(),
    }
}

fn normalize_cookie(value: &str) -> String {
    let mut parts = value.split(';');
    let mut out = match parts.next().and_then(|p| p.split_once('=')) {
        Some((name, v)) if v.trim().is_empty() => format!("{name}="),
        Some((name, _)) => format!("{name}=<token>"),
        None => value.split(';').next().unwrap_or_default().to_owned(),
    };
    for part in parts {
        out.push(';');
        let trimmed = part.trim_start();
        let lead = &part[..part.len() - trimmed.len()];
        match trimmed.split_once('=') {
            Some((attribute, when))
                if attribute.eq_ignore_ascii_case("expires") && !when.contains("01 Jan 1970 00:00:00") =>
            {
                out.push_str(lead);
                out.push_str(attribute);
                out.push_str("=<time>");
            }
            _ => out.push_str(part),
        }
    }
    out
}

fn normalize_location(value: &str, ids: &mut Ids) -> String {
    let Some((path, query)) = value.split_once('?') else {
        return normalize_text(value, ids);
    };
    let query: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((k, _)) if RANDOM_QUERY.contains(&k) => format!("{k}=<random>"),
            Some((k, v)) => format!("{k}={}", normalize_text(v, ids)),
            None => pair.to_owned(),
        })
        .collect();
    format!("{}?{}", normalize_text(path, ids), query.join("&"))
}

pub(super) fn headers(exchange: &Exchange, ids: &mut Ids) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (name, value) in &exchange.headers {
        let value = normalize_header(name, value, ids);
        match out.iter_mut().find(|(n, _)| n == name) {
            Some((_, values)) => values.push(value),
            None => out.push((name.clone(), vec![value])),
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn mask_tokens(text: &str) -> std::borrow::Cow<'_, str> {
    let base64url = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !text.split(|c: char| !base64url(c)).any(is_token) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        out.push_str(if is_token(run) { "<token>" } else { run });
        run.clear();
    };
    for c in text.chars() {
        if base64url(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out.into()
}

pub fn normalize_text(text: &str, ids: &mut Ids) -> String {
    if is_identifier(text) {
        return ids.label(text);
    }
    if looks_like_iso_time(text) && text.len() <= 35 {
        return "<time>".into();
    }
    let masked = mask_tokens(text);
    let text = masked.as_ref();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    for token in tokens(text) {
        let at = rest.find(token).unwrap_or(0);
        out.push_str(&rest[..at]);
        let (prefix, id) = split_uuid(token);
        out.push_str(prefix);
        out.push_str(&if is_identifier(id) {
            ids.label(id)
        } else {
            id.to_owned()
        });
        rest = &rest[at + token.len()..];
    }
    out.push_str(rest);
    out
}
