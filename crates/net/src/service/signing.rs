use std::fmt::{self, Write as _};

use ring::{digest, hmac};
use wordperch_core::java::civil;
use zeroize::Zeroizing;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const SERVICE: &str = "s3";
const ENDING: &str = "aws4_request";
const DAY: i64 = 86_400;

pub(super) struct Signer {
    key_id: String,
    secret: Zeroizing<String>,
    region: String,
}

impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signer")
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Unsigned<'a> {
    pub(super) method: &'a str,
    pub(super) path: &'a str,
    pub(super) query: &'a [(String, String)],
    pub(super) headers: &'a [(String, String)],
    pub(super) payload: &'a str,
}

pub(super) fn stamp(seconds: i64) -> String {
    let (year, month, day) = civil(seconds.div_euclid(DAY));
    let left = seconds.rem_euclid(DAY);
    let (hour, minute, second) = (left / 3_600, left / 60 % 60, left % 60);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

pub(super) fn encoded(text: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
            continue;
        }
        out.push('%');
        for nibble in [byte >> 4, byte & 0xf] {
            if let Some(&digit) = DIGITS.get(usize::from(nibble)) {
                out.push(char::from(digit));
            }
        }
    }
    out
}

pub(super) fn encoded_path(path: &str) -> String {
    path.split('/').map(encoded).collect::<Vec<_>>().join("/")
}

pub(super) fn encoded_query(query: &[(String, String)]) -> String {
    let mut pairs: Vec<(String, String)> = query
        .iter()
        .map(|(name, value)| (encoded(name), encoded(value)))
        .collect();
    pairs.sort_unstable();
    let pairs: Vec<String> = pairs
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    pairs.join("&")
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

pub(super) fn digest_of(bytes: &[u8]) -> String {
    hex(digest::digest(&digest::SHA256, bytes).as_ref())
}

fn keyed(key: &[u8], text: &str) -> hmac::Tag {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), text.as_bytes())
}

impl Signer {
    pub(super) fn new(key_id: &str, secret: &str, region: &str) -> Self {
        Self {
            key_id: key_id.to_owned(),
            secret: Zeroizing::new(secret.to_owned()),
            region: region.to_owned(),
        }
    }

    pub(super) fn authorization(&self, request: Unsigned<'_>, stamp: &str) -> String {
        let mut headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned()))
            .collect();
        headers.sort_unstable();
        let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
        let names = names.join(";");
        let lines: Vec<String> = headers
            .iter()
            .map(|(name, value)| format!("{name}:{value}\n"))
            .collect();
        let canonical = format!(
            "{}\n{}\n{}\n{}\n{names}\n{}",
            request.method,
            encoded_path(request.path),
            encoded_query(request.query),
            lines.concat(),
            request.payload
        );
        let day = stamp.split('T').next().unwrap_or_default();
        let scope = format!("{day}/{}/{SERVICE}/{ENDING}", self.region);
        let signed = format!("{ALGORITHM}\n{stamp}\n{scope}\n{}", digest_of(canonical.as_bytes()));
        let signature = hex(keyed(self.key(day).as_ref(), &signed).as_ref());
        format!(
            "{ALGORITHM} Credential={}/{scope},SignedHeaders={names},Signature={signature}",
            self.key_id
        )
    }

    fn key(&self, day: &str) -> hmac::Tag {
        let first = Zeroizing::new(format!("AWS4{}", self.secret.as_str()));
        [self.region.as_str(), SERVICE, ENDING]
            .iter()
            .fold(keyed(first.as_bytes(), day), |key, part| keyed(key.as_ref(), part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: i64 = 1_369_353_600;
    const HOST: &str = "examplebucket.s3.amazonaws.com";

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn signature(method: &str, path: &str, query: &[(&str, &str)], headers: &[(&str, &str)], body: &str) -> String {
        let signer = Signer::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "us-east-1",
        );
        let payload = digest_of(body.as_bytes());
        let stamp = stamp(AT);
        let mut all = pairs(headers);
        all.extend(pairs(&[
            ("Host", HOST),
            ("x-amz-date", &stamp),
            ("x-amz-content-sha256", &payload),
        ]));
        signer.authorization(
            Unsigned {
                method,
                path,
                query: &pairs(query),
                headers: &all,
                payload: &payload,
            },
            &stamp,
        )
    }

    #[test]
    fn amazons_published_examples_give_amazons_signatures() {
        assert_eq!(stamp(AT), "20130524T000000Z");
        assert_eq!(
            signature("GET", "/test.txt", &[], &[("Range", "bytes=0-9")], ""),
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,\
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date,\
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
        let put = signature(
            "PUT",
            "/test$file.text",
            &[],
            &[
                ("Date", "Fri, 24 May 2013 00:00:00 GMT"),
                ("x-amz-storage-class", "REDUCED_REDUNDANCY"),
            ],
            "Welcome to Amazon S3.",
        );
        assert!(
            put.ends_with(
                "SignedHeaders=date;host;x-amz-content-sha256;x-amz-date;x-amz-storage-class,\
                 Signature=98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"
            ),
            "{put}"
        );
        for (query, expected) in [
            (
                &[("lifecycle", "")][..],
                "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543",
            ),
            (
                &[("prefix", "J"), ("max-keys", "2")],
                "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7",
            ),
        ] {
            let found = signature("GET", "/", query, &[], "");
            assert!(found.ends_with(&format!("Signature={expected}")), "{found}");
        }
    }

    #[test]
    fn names_are_written_the_way_the_signature_expects() {
        assert_eq!(encoded_path("/a b/ü+c"), "/a%20b/%C3%BC%2Bc");
        assert_eq!(
            encoded_query(&pairs(&[("b", "x/y"), ("a", "1 2"), ("a", "1+2")])),
            "a=1%202&a=1%2B2&b=x%2Fy"
        );
    }

    #[test]
    fn a_signer_never_prints_its_key() {
        let shown = format!("{:?}", Signer::new("the-id", "the-secret", "auto"));
        assert!(!shown.contains("the-id") && !shown.contains("the-secret"), "{shown}");
    }
}
