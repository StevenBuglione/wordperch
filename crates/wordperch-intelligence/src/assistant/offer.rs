//! X-Ray's offer to describe someone (Kotlin `XrayOffer`, sealed by `StudyOperations.seal`): the person view offers a
//! description only once the reader's account would write it, and a description is written only for an offer this
//! process made in the same session, about the same person, reading and choice.
//!
//! A seal is base64url without padding of HMAC-SHA256 over the fields as a JSON array. The key is random per
//! process, so an offer never outlives the server (`tests/fixtures/crypto/agents.json` checks it with a fixed key).

use std::sync::LazyLock;

use base64::Engine as _;
use hmac::{KeyInit as _, Mac as _};

/// This process's sealing key.
static KEY: LazyLock<[u8; 32]> = LazyLock::new(|| {
    let mut key = [0u8; 32];
    // Without randomness the key stays zero, and every seal it makes is still this process's own.
    if getrandom::fill(&mut key).is_err() {
        tracing::warn!("no randomness for the X-Ray offer key");
    }
    key
});

/// `seal(key, fields)`.
pub fn seal_with(key: &[u8], fields: &[&str]) -> String {
    let signed = serde_json::to_string(fields).unwrap_or_default();
    let Ok(mut mac) = hmac::Hmac::<sha2::Sha256>::new_from_slice(key) else {
        return String::new();
    };
    mac.update(signed.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// `fields` sealed with this process's key.
pub fn seal(fields: &[&str]) -> String {
    seal_with(KEY.as_slice(), fields)
}

/// `Grant.studySession()`: the reader's session (a reader's or a TV's, by its verifier), sealed.
pub fn session(reader: &str, display: bool, verifier: &[u8]) -> String {
    let verifier = base64::engine::general_purpose::STANDARD.encode(verifier);
    seal(&[reader, if display { "display" } else { "reader" }, &verifier])
}

/// The offer the person view makes (`XrayOffer`): the model that would describe them, and the proof.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub model: String,
    pub proof: String,
}

/// What an offer is bound to.
#[derive(Debug, Clone, Copy)]
pub struct Bound<'a> {
    pub session: &'a str,
    pub book: &'a str,
    pub name: &'a str,
    pub edition: &'a str,
    /// The last passage the reader may read: its href and end.
    pub href: &'a str,
    pub end: i32,
    /// The account's choice, and the settings and book privacy revisions it was resolved under.
    pub profile: &'a str,
    pub preferences: i64,
    pub privacy: i64,
}

/// The offer for `bound`, on `model`.
pub fn offer(model: &str, bound: &Bound<'_>) -> Offer {
    let (end, preferences, privacy) = (
        bound.end.to_string(),
        bound.preferences.to_string(),
        bound.privacy.to_string(),
    );
    let proof = seal(&[
        "xray",
        bound.session,
        bound.book,
        bound.name,
        bound.edition,
        bound.href,
        &end,
        bound.profile,
        // An account's grant revision (`Intelligence.ACCOUNT`): its grant is the reader's own connection.
        "account",
        &preferences,
        &privacy,
    ]);
    Offer {
        model: model.to_owned(),
        proof,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use super::*;

    #[test]
    fn seals_match_kotlins() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../../tests/fixtures/crypto/agents.json")).unwrap();
        let key: Vec<u8> = (0..32)
            .map(|i| u8::from_str_radix(&vectors["sealKey"].as_str().unwrap()[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        let seals = vectors["seals"].as_array().unwrap();
        assert_eq!(seals.len(), 6);
        for case in seals {
            let fields: Vec<&str> = case["fields"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_str().unwrap())
                .collect();
            assert_eq!(
                serde_json::to_string(&fields).unwrap(),
                case["signed"].as_str().unwrap()
            );
            assert_eq!(seal_with(&key, &fields), case["seal"].as_str().unwrap(), "{fields:?}");
        }
    }

    #[test]
    fn an_offer_is_bound_to_what_it_was_made_for() {
        let bound = Bound {
            session: &session("reader-1", false, &[7; 32]),
            book: "book-1",
            name: "Mara",
            edition: "e1",
            href: "c1.xhtml",
            end: 40,
            profile: "account:openrouter",
            preferences: 2,
            privacy: 0,
        };
        let made = offer("synthetic/lantern-small:free", &bound);
        assert_eq!(made, offer("synthetic/lantern-small:free", &bound));
        assert_ne!(
            made,
            offer("synthetic/lantern-small:free", &Bound { name: "Jory", ..bound })
        );
        let tv = session("reader-1", true, &[7; 32]);
        assert_ne!(
            made,
            offer("synthetic/lantern-small:free", &Bound { session: &tv, ..bound })
        );
    }
}
