use std::io::{BufRead as _, BufReader, Read as _};
use std::net::TcpStream;

use serde_json::Value;

use super::{Answer, Request};

pub(super) fn part_of(answer: Answer, span: Option<&str>) -> (Answer, Option<String>) {
    let (status, kind, body, pagination) = answer;
    let whole = body.len();
    let asked = span.filter(|_| status == 200).and_then(|span| {
        let (from, to) = span.strip_prefix("bytes=")?.split_once('-')?;
        Some(if from.is_empty() {
            whole.saturating_sub(to.parse().ok()?)..whole
        } else {
            from.parse().ok()?..to.parse::<usize>().ok()?.saturating_add(1).min(whole)
        })
    });
    let part = asked.and_then(|span| Some((body.get(span.clone())?.to_vec(), span)));
    match part {
        Some((part, span)) => {
            let placed = format!("bytes {}-{}/{whole}", span.start, span.end.saturating_sub(1));
            ((206, kind, part, pagination), Some(placed))
        }
        None => ((status, kind, body, pagination), None),
    }
}

pub(super) fn read(reader: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let target = line.split_whitespace().nth(1)?.to_owned();
    let (mut key, mut length, mut span) = (None, 0usize, None);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? <= 2 {
            break;
        }
        let (name, value) = header.split_once(':')?;
        match name.trim().to_ascii_lowercase().as_str() {
            "x-api-key" => key = Some(value.trim().to_owned()),
            "range" => span = Some(value.trim().to_owned()),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    Some(Request {
        route: path.strip_prefix("/api/").unwrap_or(path).to_owned(),
        query: query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                (decode(k), decode(v))
            })
            .collect(),
        key,
        span,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}

pub(crate) fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        match (byte, tail) {
            (b'+', _) => out.push(b' '),
            (b'%', [high, low, after @ ..]) => {
                let hex = std::str::from_utf8(&[*high, *low])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                out.push(hex.unwrap_or(b'%'));
                rest = after;
            }
            (byte, _) => out.push(byte),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
