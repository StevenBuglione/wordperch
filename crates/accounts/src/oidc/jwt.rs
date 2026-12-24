use base64::Engine as _;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey, VerificationAlgorithm};
use serde_json::Value;

use super::Failure;
use crate::identity::primitive_content;
pub use wordperch_accounts_api::oidc::jwt::Logout;
pub(crate) use wordperch_accounts_api::oidc::jwt::Object;
use wordperch_core::utf16;

pub(crate) const SKEW_SECONDS: i64 = 120;
pub(crate) const LOGOUT_AGE_SECONDS: i64 = 10 * 60;
const LOGOUT_EVENT: &str = "http://schemas.openid.net/event/backchannel-logout";

const JAVA_URL: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
    JAVA_URL.decode(text).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Algorithm {
    Rs256,
    Rs384,
    Rs512,
    Ps256,
    Ps384,
    Es256,
    Es384,
}

impl Algorithm {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "RS256" => Self::Rs256,
            "RS384" => Self::Rs384,
            "RS512" => Self::Rs512,
            "PS256" => Self::Ps256,
            "PS384" => Self::Ps384,
            "ES256" => Self::Es256,
            "ES384" => Self::Es384,
            _ => return None,
        })
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Rs256 => "RS256",
            Self::Rs384 => "RS384",
            Self::Rs512 => "RS512",
            Self::Ps256 => "PS256",
            Self::Ps384 => "PS384",
            Self::Es256 => "ES256",
            Self::Es384 => "ES384",
        }
    }

    const fn key_type(self) -> &'static str {
        match self {
            Self::Es256 | Self::Es384 => "EC",
            Self::Rs256 | Self::Rs384 | Self::Rs512 | Self::Ps256 | Self::Ps384 => "RSA",
        }
    }

    const fn curve(self) -> Option<(&'static str, usize)> {
        match self {
            Self::Es256 => Some(("P-256", 32)),
            Self::Es384 => Some(("P-384", 48)),
            Self::Rs256 | Self::Rs384 | Self::Rs512 | Self::Ps256 | Self::Ps384 => None,
        }
    }

    fn ring(self) -> &'static dyn VerificationAlgorithm {
        match self {
            Self::Rs256 => &signature::RSA_PKCS1_2048_8192_SHA256,
            Self::Rs384 => &signature::RSA_PKCS1_2048_8192_SHA384,
            Self::Rs512 => &signature::RSA_PKCS1_2048_8192_SHA512,
            Self::Ps256 => &signature::RSA_PSS_2048_8192_SHA256,
            Self::Ps384 => &signature::RSA_PSS_2048_8192_SHA384,
            Self::Es256 => &signature::ECDSA_P256_SHA256_FIXED,
            Self::Es384 => &signature::ECDSA_P384_SHA384_FIXED,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Key {
    Rsa { n: Vec<u8>, e: Vec<u8> },
    Ec(Vec<u8>),
}

fn number(jwk: &Object, name: &str) -> Option<Vec<u8>> {
    let bytes = decode(&primitive_content(jwk.get(name)?)?)?;
    let start = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());
    bytes.get(start..).map(<[u8]>::to_vec)
}

fn bit_length(n: &[u8]) -> usize {
    n.first()
        .and_then(|first| usize::try_from(first.leading_zeros()).ok())
        .map_or(0, |zeros| n.len() * 8 - zeros)
}

impl Key {
    fn of(jwk: &Object, algorithm: Algorithm) -> Option<Self> {
        if let Some((curve, size)) = algorithm.curve() {
            if jwk.get("crv").and_then(primitive_content).as_deref() != Some(curve) {
                return None;
            }
            let x = number(jwk, "x")?;
            let y = number(jwk, "y")?;
            if x.len() > size || y.len() > size {
                return None;
            }
            let mut point = vec![4_u8];
            for coordinate in [x, y] {
                point.extend(std::iter::repeat_n(0, size - coordinate.len()));
                point.extend(coordinate);
            }
            Some(Self::Ec(point))
        } else {
            let n = number(jwk, "n")?;
            let e = number(jwk, "e")?;
            (bit_length(&n) >= 2048).then_some(Self::Rsa { n, e })
        }
    }

    fn verifies(&self, algorithm: Algorithm, data: &[u8], signature: &[u8]) -> bool {
        match self {
            Self::Rsa { n, e } => RsaPublicKeyComponents { n, e }
                .verify(
                    match algorithm {
                        Algorithm::Rs256 => &signature::RSA_PKCS1_2048_8192_SHA256,
                        Algorithm::Rs384 => &signature::RSA_PKCS1_2048_8192_SHA384,
                        Algorithm::Rs512 => &signature::RSA_PKCS1_2048_8192_SHA512,
                        Algorithm::Ps256 => &signature::RSA_PSS_2048_8192_SHA256,
                        Algorithm::Ps384 => &signature::RSA_PSS_2048_8192_SHA384,
                        Algorithm::Es256 | Algorithm::Es384 => return false,
                    },
                    data,
                    signature,
                )
                .is_ok(),
            Self::Ec(point) => UnparsedPublicKey::new(algorithm.ring(), point)
                .verify(data, signature)
                .is_ok(),
        }
    }
}

pub(crate) fn candidates(keys: &[Value], kid: Option<&str>, algorithm: Algorithm) -> Vec<Key> {
    keys.iter()
        .filter_map(Value::as_object)
        .filter(|key| {
            let field = |name: &str| key.get(name).and_then(primitive_content);
            (kid.is_none() || field("kid").as_deref() == kid)
                && field("kty").as_deref() == Some(algorithm.key_type())
                && field("use").is_none_or(|u| u == "sig")
                && field("alg").is_none_or(|a| a == algorithm.name())
        })
        .filter_map(|key| Key::of(key, algorithm))
        .collect()
}

pub(crate) struct Parsed {
    pub header: Object,
    pub claims: Object,
    pub algorithm: Algorithm,
    pub kid: Option<String>,
    signed: Vec<u8>,
    signature: Vec<u8>,
}

impl std::fmt::Debug for Parsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parsed").finish_non_exhaustive()
    }
}

fn object(part: &str) -> Result<Object, Failure> {
    let bytes = decode(part).ok_or(Failure("oidc_token_invalid"))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Failure("oidc_token_invalid"))?;
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(Failure("oidc_token_invalid")),
    }
}

pub(crate) fn parse(token: &str) -> Result<Parsed, Failure> {
    let parts: Vec<&str> = token.split('.').collect();
    let &[encoded_header, encoded_claims, encoded_signature] = parts.as_slice() else {
        return Err(Failure("oidc_token_invalid"));
    };
    if utf16::utf16_len(token) > 16_384 {
        return Err(Failure("oidc_token_invalid"));
    }
    let header = object(encoded_header)?;
    let claims = object(encoded_claims)?;
    let signature = decode(encoded_signature).ok_or(Failure("oidc_token_invalid"))?;
    let name = header
        .get("alg")
        .and_then(primitive_content)
        .ok_or(Failure("oidc_token_invalid"))?;
    let algorithm = Algorithm::named(&name).ok_or(Failure("oidc_algorithm_rejected"))?;
    if header.contains_key("crit") {
        return Err(Failure("oidc_token_invalid"));
    }
    let kid = header.get("kid").and_then(primitive_content);
    Ok(Parsed {
        signed: format!("{encoded_header}.{encoded_claims}").into_bytes(),
        header,
        claims,
        algorithm,
        kid,
        signature,
    })
}

impl Parsed {
    pub(crate) fn signed_by_any(&self, keys: &[Key]) -> bool {
        keys.iter()
            .any(|key| key.verifies(self.algorithm, &self.signed, &self.signature))
    }
}

pub(crate) fn text<'a>(claims: &'a Object, name: &str) -> Option<&'a str> {
    claims.get(name).and_then(Value::as_str)
}

pub(crate) fn whole(claims: &Object, name: &str) -> Option<i64> {
    claims.get(name).and_then(Value::as_i64)
}

pub(crate) fn check_signed(claims: &Object, issuer: &str, client_id: &str, now: i64) -> Result<(), Failure> {
    if text(claims, "iss") != Some(issuer) {
        return Err(Failure("oidc_token_invalid"));
    }
    let audience: Vec<String> = match claims.get("aud") {
        Some(Value::Array(items)) => items.iter().filter_map(primitive_content).collect(),
        Some(other) => primitive_content(other).into_iter().collect(),
        None => Vec::new(),
    };
    if !audience.iter().any(|a| a == client_id) {
        return Err(Failure("oidc_token_invalid"));
    }
    if audience.len() > 1 && text(claims, "azp") != Some(client_id) {
        return Err(Failure("oidc_token_invalid"));
    }
    for name in ["iat", "nbf"] {
        if whole(claims, name).is_some_and(|t| t.saturating_sub(SKEW_SECONDS) > now) {
            return Err(Failure("oidc_token_invalid"));
        }
    }
    Ok(())
}

pub(crate) fn check_id_token(claims: &Object, now: i64, nonce: Option<&str>) -> Result<(), Failure> {
    let expiry = whole(claims, "exp").ok_or(Failure("oidc_token_invalid"))?;
    if expiry.saturating_add(SKEW_SECONDS) <= now {
        return Err(Failure("oidc_token_expired"));
    }
    if let Some(nonce) = nonce {
        let sent = text(claims, "nonce").ok_or(Failure("oidc_token_invalid"))?;
        if !bool::from(subtle::ConstantTimeEq::ct_eq(sent.as_bytes(), nonce.as_bytes())) {
            return Err(Failure("oidc_token_invalid"));
        }
    }
    Ok(())
}

pub(crate) fn check_logout(header: &Object, claims: &Object, issuer: &str, now: i64) -> Result<Logout, Failure> {
    if let Some(kind) = header.get("typ").and_then(primitive_content) {
        let kind = kind.to_lowercase();
        let kind = kind.strip_prefix("application/").unwrap_or(&kind);
        if kind != "logout+jwt" && kind != "jwt" {
            return Err(Failure("oidc_token_invalid"));
        }
    }
    let events = claims
        .get("events")
        .and_then(Value::as_object)
        .ok_or(Failure("oidc_token_invalid"))?;
    if !events.get(LOGOUT_EVENT).is_some_and(Value::is_object) {
        return Err(Failure("oidc_token_invalid"));
    }
    if claims.contains_key("nonce") {
        return Err(Failure("oidc_token_invalid"));
    }
    let short = |name: &str| {
        text(claims, name)
            .filter(|v| !v.is_empty() && utf16::utf16_len(v) <= 255)
            .map(str::to_owned)
    };
    let subject = short("sub");
    let sid = short("sid");
    if subject.is_none() && sid.is_none() {
        return Err(Failure("oidc_token_invalid"));
    }
    let jti = short("jti").ok_or(Failure("oidc_token_invalid"))?;
    let issued_at = whole(claims, "iat").ok_or(Failure("oidc_token_invalid"))?;
    if issued_at < now.saturating_sub(LOGOUT_AGE_SECONDS) {
        return Err(Failure("oidc_token_expired"));
    }
    let expiry = whole(claims, "exp");
    if expiry.is_some_and(|e| e.saturating_add(SKEW_SECONDS) <= now) {
        return Err(Failure("oidc_token_expired"));
    }
    Ok(Logout {
        issuer: issuer.to_owned(),
        subject,
        sid,
        jti,
        expires_at: expiry
            .unwrap_or(0)
            .max(issued_at.saturating_add(LOGOUT_AGE_SECONDS))
            .saturating_add(SKEW_SECONDS),
    })
}

pub(crate) fn claim_values(claims: &Object, path: &str) -> Vec<String> {
    let mut current = Some(Value::Object(claims.clone()));
    for segment in path.split('.') {
        current = current.and_then(|v| v.as_object().and_then(|o| o.get(segment).cloned()));
    }
    let found: Vec<String> = match current {
        Some(Value::Array(items)) => items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        Some(Value::String(text)) => text.split(' ').filter(|s| !s.is_empty()).map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    let mut out: Vec<String> = Vec::new();
    for value in found {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::parse;

    const TOKEN: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6Im9uZSJ9.eyJlbWFpbCI6Im1hZGUtdXAtY2xhaW0ifQ.-_v7-_v7";

    #[test]
    fn printing_a_sign_in_token_never_shows_its_claims_or_signature() {
        let Ok(parsed) = parse(TOKEN) else {
            unreachable!("the made-up token is well formed")
        };
        for printed in [format!("{parsed:?}"), format!("{parsed:#?}")] {
            assert!(
                !printed.contains("made-up-claim") && !printed.contains("251"),
                "{printed}"
            );
        }
    }
}
