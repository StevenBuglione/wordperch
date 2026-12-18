//! Token verifiers, digests, HMAC signatures and random tokens, each as the Kotlin server derives it.
//!
//! Every bearer secret the server keeps (session tokens, API keys, agent tokens, display pairing codes and proofs,
//! invitation and recovery codes, reading app passwords, OpenID Connect state) is stored only as its [`verifier`]: the
//! SHA-256 of the token's UTF-8 bytes. The tokens are long and random, so a slow hash would add nothing.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;

use crate::Error;

/// The prefix of a script's API key (`ApiKeys.PREFIX`).
pub const API_KEY_PREFIX: &str = "wpk_";
/// The prefix of an agent token for `/mcp` (`AgentTokens.PREFIX`).
pub const AGENT_TOKEN_PREFIX: &str = "wpa_";
/// The prefix of a turn token, valid for one AI turn (`TurnTokens.PREFIX`).
pub const TURN_TOKEN_PREFIX: &str = "wpt_";
/// The prefix of a webhook signing secret (`AutomationService`, `Automations.WEBHOOK`).
pub const WEBHOOK_SECRET_PREFIX: &str = "whsec_";
/// The characters of a display pairing code (`DisplayPairing.alphabet`): no vowels, no 0, 1, A, E, I, L, O or U.
pub const PAIRING_ALPHABET: &[u8; 28] = b"23456789BCDFGHJKMNPQRSTVWXYZ";
/// The length of a display pairing code.
pub const PAIRING_CODE_LENGTH: usize = 8;

/// The stored verifier of a bearer token: SHA-256 of its UTF-8 bytes (`install/Installation.kt` `verifier`).
///
/// Used for `reader_session`, `admin_session`, `display_pairing` codes and proofs, `display_device` tokens,
/// `api_key`, `agent_token`, `reading_app_password`, reader invitations, checkpoint recovery codes, the OpenID Connect
/// state and binding, and owner claim tokens.
pub fn verifier(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// Whether `token` matches a stored verifier, compared in constant time as Kotlin's `MessageDigest.isEqual` does.
pub fn verifier_matches(token: &str, stored: &[u8]) -> bool {
    verifier(token).ct_eq(stored).into()
}

/// A new random bearer token: 32 random bytes in unpadded Base64url, 43 characters (`Installation.secretToken`).
/// Session tokens, display proofs and tokens, owner claim tokens and OpenID Connect state, nonce and PKCE verifier.
pub fn secret_token() -> Result<String, Error> {
    let mut bytes = zeroize::Zeroizing::new([0; 32]);
    crate::random(bytes.as_mut_slice())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

/// A new prefixed bearer token: `prefix` followed by a [`secret_token`], as `ApiKeys.create`, `AgentTokens.create`,
/// `TurnTokens.mint` and the webhook secret in `AutomationService.create` make them.
pub fn prefixed_secret(prefix: &str) -> Result<String, Error> {
    Ok(format!("{prefix}{}", secret_token()?))
}

/// A new display pairing code: eight characters drawn uniformly from [`PAIRING_ALPHABET`] (`DisplayPairing.newDisplay`).
pub fn pairing_code() -> Result<String, Error> {
    let mut code = String::with_capacity(PAIRING_CODE_LENGTH);
    let mut byte = [0];
    while code.len() < PAIRING_CODE_LENGTH {
        crate::random(&mut byte)?;
        // 252 is the largest multiple of 28 below 256, so the draw stays uniform.
        if byte[0] < 252 {
            code.push(char::from(PAIRING_ALPHABET[usize::from(byte[0] % 28)]));
        }
    }
    Ok(code)
}

/// The in-memory key of a live turn token: the lowercase hex of its [`verifier`] (`TurnTokens.digest`). Turn tokens
/// are never stored, so this matters only within one process.
pub fn turn_token_digest(token: &str) -> String {
    to_hex(&verifier(token))
}

/// A webhook's `X-WordPerch-Signature` value after `sha256=`: the lowercase hex HMAC-SHA256, keyed with the UTF-8
/// bytes of the webhook's secret, over `<timestamp>.<body>` (`WebhookTarget.signature`).
pub fn webhook_signature(secret: &[u8], timestamp: &str, body: &str) -> String {
    let mut mac =
        hmac::Hmac::<Sha256>::new_from_slice(secret).unwrap_or_else(|_| unreachable!("HMAC takes a key of any length"));
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    to_hex(&mac.finalize().into_bytes())
}

/// A study seal (`StudyOperations.seal`): unpadded Base64url of the HMAC-SHA256, keyed with the process's random key,
/// over `signed`, the sealed fields as a compact JSON array.
pub fn study_seal(key: &[u8], signed: &str) -> String {
    let mut mac =
        hmac::Hmac::<Sha256>::new_from_slice(key).unwrap_or_else(|_| unreachable!("HMAC takes a key of any length"));
    mac.update(signed.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// Whether two secrets are the same, in time that doesn't depend on where they differ (`MessageDigest.isEqual`).
pub fn same(a: &[u8], b: &[u8]) -> bool {
    bool::from(a.ct_eq(b))
}

/// The PKCE `S256` code challenge for an OpenID Connect sign-in: unpadded Base64url of the SHA-256 of the verifier's
/// ASCII bytes (`OpenIdConnect.authorization`, RFC 7636).
pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The name of a reader's own folder under the Markdown automation root: the first 16 lowercase hex characters of the
/// SHA-256 of their principal ID (`MarkdownTarget.folder` in `Targets.kt`).
pub fn automation_folder(principal: &str) -> String {
    let mut name = to_hex(&Sha256::digest(principal.as_bytes()));
    name.truncate(16);
    name
}

/// A plugin registry key's short name in `plugin_registry_install.key_id`: the first 16 lowercase hex characters of
/// the SHA-256 of the raw 32-byte ed25519 public key (`PluginSignatures.keyId`).
pub fn plugin_key_id(public_key: &[u8]) -> String {
    let mut name = to_hex(&Sha256::digest(public_key));
    name.truncate(16);
    name
}

/// Lowercase hex, as Kotlin's `toHexString()` and `HexFormat.of().formatHex` write it.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0xf)]));
    }
    out
}
