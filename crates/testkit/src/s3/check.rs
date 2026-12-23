use std::fmt::Write as _;

use axum::http::request::Parts;
use ring::hmac;
use sha2::{Digest as _, Sha256};

pub const KEY_ID: &str = "SYNTHETICKEYID";
pub const SECRET: &str = "synthetic-secret-for-tests";
pub const REGION: &str = "eu-synthetic-1";

pub(super) fn hex(bytes: &[u8]) -> String {
    printed(&Sha256::digest(bytes))
}

fn printed(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

fn sealed(key: &[u8], text: &str) -> Vec<u8> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&key, text.as_bytes()).as_ref().to_vec()
}

fn plain(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let half = |index: usize| char::from(*bytes.get(index)?).to_digit(16);
        if let (b'%', Some(high), Some(low)) = (byte, half(at + 1), half(at + 2)) {
            out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
            at += 3;
        } else {
            out.push(*byte);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn query(raw: &str) -> Vec<(String, String)> {
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (plain(name), plain(value))
        })
        .collect()
}

fn part<'a>(authorization: &'a str, name: &str) -> Option<&'a str> {
    let rest = authorization.split_once(&format!("{name}="))?.1;
    Some(rest.split(',').next().unwrap_or(rest).trim())
}

pub(super) fn signed(head: &Parts, body: &[u8]) -> Result<(), &'static str> {
    let header = |name: &str| head.headers.get(name).and_then(|value| value.to_str().ok());
    let authorization = header("authorization").ok_or("AccessDenied")?;
    if !authorization.starts_with("AWS4-HMAC-SHA256 ") {
        return Err("AccessDenied");
    }
    let scope = part(authorization, "Credential").ok_or("AccessDenied")?;
    let (key_id, scope) = scope.split_once('/').ok_or("AccessDenied")?;
    if key_id != KEY_ID {
        return Err("InvalidAccessKeyId");
    }
    let stamp = header("x-amz-date").ok_or("AccessDenied")?;
    let day = stamp.get(..8).ok_or("AccessDenied")?;
    if scope != format!("{day}/{REGION}/s3/aws4_request") {
        return Err("AuthorizationHeaderMalformed");
    }
    let payload = header("x-amz-content-sha256").ok_or("AccessDenied")?;
    if payload != hex(body) {
        return Err("XAmzContentSHA256Mismatch");
    }
    let names = part(authorization, "SignedHeaders").ok_or("AccessDenied")?;
    let mut pairs: Vec<&str> = head.uri.query().unwrap_or_default().split('&').collect();
    pairs.sort_unstable();
    let mut canonical = format!("{}\n{}\n{}\n", head.method, head.uri.path(), pairs.join("&"));
    for name in names.split(';') {
        let value = header(name).ok_or("AccessDenied")?;
        let _ = writeln!(canonical, "{name}:{}", value.trim());
    }
    let _ = write!(canonical, "\n{names}\n{payload}");
    let text = format!("AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}", hex(canonical.as_bytes()));
    let key = [day, REGION, "s3", "aws4_request"]
        .iter()
        .fold(format!("AWS4{SECRET}").into_bytes(), |key, next| sealed(&key, next));
    let right = printed(&sealed(&key, &text));
    if part(authorization, "Signature") == Some(right.as_str()) {
        Ok(())
    } else {
        Err("SignatureDoesNotMatch")
    }
}
