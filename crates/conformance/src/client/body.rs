use reqwest::header::HeaderMap;
use serde_json::Value;

pub(super) fn decoded(headers: &HeaderMap, bytes: &[u8], json: bool) -> Option<Value> {
    if json && !bytes.is_empty() {
        serde_json::from_slice(bytes).ok()
    } else if typed(headers, "application/zip") {
        unzipped(bytes)
    } else if typed(headers, "application/atom+xml") || typed(headers, "application/opensearchdescription+xml") {
        std::str::from_utf8(bytes).ok().map(xml_lines)
    } else {
        None
    }
}

pub fn xml_lines(text: &str) -> Value {
    let lines: Vec<Value> = text
        .replace("><", ">\n<")
        .split('\n')
        .map(|line| Value::String(line.to_owned()))
        .collect();
    serde_json::json!({ "xml": lines })
}

pub(super) fn masked_xml(body: &Value) -> std::borrow::Cow<'_, Value> {
    let Some(lines) = body.get("xml").and_then(Value::as_array) else {
        return std::borrow::Cow::Borrowed(body);
    };
    let masked: Vec<Value> = lines
        .iter()
        .map(|line| Value::String(mask_link_cursors(&mask_times(line.as_str().unwrap_or_default()))))
        .collect();
    std::borrow::Cow::Owned(serde_json::json!({ "xml": masked }))
}

fn mask_link_cursors(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("cursor=") {
        out.push_str(&rest[..at + 7]);
        rest = &rest[at + 7..];
        if let Some(sealed) = rest.strip_prefix("live.") {
            out.push_str("live.");
            rest = sealed;
        }
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        out.push_str(if end > 0 { "<cursor>" } else { "" });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

pub fn unzipped(zip: &[u8]) -> Option<Value> {
    let le16 =
        |at: usize| -> Option<usize> { Some(usize::from(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?))) };
    let le32 = |at: usize| -> Option<usize> {
        usize::try_from(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?)).ok()
    };
    let end = (0..=zip.len().checked_sub(22)?)
        .rev()
        .find(|&at| zip.get(at..at + 4).is_some_and(|magic| magic == b"PK\x05\x06"))?;
    let (count, mut at) = (le16(end + 10)?, le32(end + 16)?);
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if zip.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (method, size) = (le16(at + 10)?, le32(at + 20)?);
        let (name_length, extra, comment) = (le16(at + 28)?, le16(at + 30)?, le16(at + 32)?);
        let local = le32(at + 42)?;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_length)?).into_owned();
        let data_at = local + 30 + le16(local + 26)? + le16(local + 28)?;
        let raw = zip.get(data_at..data_at + size)?;
        let data = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(raw).ok()?,
            _ => return None,
        };
        let lines: Vec<Value> = String::from_utf8_lossy(&data)
            .split('\n')
            .map(|line| Value::String(mask_times(line)))
            .collect();
        entries.push(serde_json::json!({"name": name, "lines": lines}));
        at += 46 + name_length + extra + comment;
    }
    Some(serde_json::json!({ "zip": entries }))
}

pub fn mask_times(line: &str) -> String {
    let b = line.as_bytes();
    let digits = |from: usize, n: usize| b.get(from..from + n).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let date = |at: usize| {
        digits(at, 4)
            && digits(at + 5, 2)
            && digits(at + 8, 2)
            && b.get(at + 4)
                .is_some_and(|&separator| b.get(at + 7) == Some(&separator) && matches!(separator, b'-' | b'/'))
    };
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < b.len() {
        if !line.is_char_boundary(i) || !date(i) {
            let c = line[i..].chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8().max(1);
            continue;
        }
        let end = i + 10;
        let clock = b.get(end) == Some(&b'T')
            && digits(end + 1, 2)
            && b.get(end + 3) == Some(&b':')
            && digits(end + 4, 2)
            && b.get(end + 6) == Some(&b':')
            && digits(end + 7, 2);
        if clock {
            let end = fraction_end(b, end + 9);
            if b.get(end) == Some(&b'Z') {
                out.push_str("<instant>");
                i = end + 1;
                continue;
            }
        }
        out.push_str("<date>");
        i += 10;
    }
    timed_numbers(&out)
}

fn fraction_end(b: &[u8], mut end: usize) -> usize {
    if b.get(end) == Some(&b'.') {
        end += 1;
        while b.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    end
}

fn timed_numbers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('"') {
        let bytes = rest.as_bytes();
        let mut close = open + 1;
        while let Some(&byte) = bytes.get(close)
            && byte != b'"'
        {
            close += if byte == b'\\' { 2 } else { 1 };
        }
        if close >= bytes.len() {
            break;
        }
        let key = &rest[open + 1..close];
        let after = &rest[close + 1..];
        out.push_str(&rest[..=close]);
        rest = after;
        let Some(value) = after.strip_prefix(": ").or_else(|| after.strip_prefix(':')) else {
            continue;
        };
        let number = value.bytes().take_while(|c| c.is_ascii_digit() || *c == b'-').count();
        if number > 0 && crate::compare::is_time_name(key) {
            out.push_str(&after[..after.len() - value.len()]);
            out.push_str("<time>");
            rest = &value[number..];
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn typed(headers: &HeaderMap, kind: &str) -> bool {
    headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with(kind))
}

pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}
