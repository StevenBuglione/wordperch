use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;

use crate::Error;

pub const API_KEY_PREFIX: &str = "wpk_";
pub const AGENT_TOKEN_PREFIX: &str = "wpa_";
pub const TURN_TOKEN_PREFIX: &str = "wpt_";
pub const WEBHOOK_SECRET_PREFIX: &str = "whsec_";
pub const PAIRING_ALPHABET: &[u8; 28] = b"23456789BCDFGHJKMNPQRSTVWXYZ";
pub const PAIRING_CODE_LENGTH: usize = 8;

pub fn verifier(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub fn verifier_matches(token: &str, stored: &[u8]) -> bool {
    verifier(token).ct_eq(stored).into()
}

pub fn secret_token() -> Result<String, Error> {
    let mut bytes = zeroize::Zeroizing::new([0; 32]);
    crate::random(bytes.as_mut_slice())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

pub fn prefixed_secret(prefix: &str) -> Result<String, Error> {
    Ok(format!("{prefix}{}", secret_token()?))
}

pub fn pairing_code() -> Result<String, Error> {
    let mut code = String::with_capacity(PAIRING_CODE_LENGTH);
    let mut byte = [0];
    while code.len() < PAIRING_CODE_LENGTH {
        crate::random(&mut byte)?;
        let [drawn] = byte;
        if drawn < 252
            && let Some(&letter) = PAIRING_ALPHABET.get(usize::from(drawn % 28))
        {
            code.push(char::from(letter));
        }
    }
    Ok(code)
}

pub fn turn_token_digest(token: &str) -> String {
    to_hex(&verifier(token))
}

pub fn webhook_signature(secret: &[u8], timestamp: &str, body: &str) -> String {
    let mut mac =
        hmac::Hmac::<Sha256>::new_from_slice(secret).unwrap_or_else(|_| unreachable!("HMAC takes a key of any length"));
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    to_hex(&mac.finalize().into_bytes())
}

pub fn same(a: &[u8], b: &[u8]) -> bool {
    bool::from(a.ct_eq(b))
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn automation_folder(principal: &str) -> String {
    let mut name = to_hex(&Sha256::digest(principal.as_bytes()));
    name.truncate(16);
    name
}

pub fn plugin_key_id(public_key: &[u8]) -> String {
    let mut name = to_hex(&Sha256::digest(public_key));
    name.truncate(16);
    name
}

pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        for nibble in [byte >> 4, byte & 0xf] {
            if let Some(&digit) = DIGITS.get(usize::from(nibble)) {
                out.push(char::from(digit));
            }
        }
    }
    out
}
