//! The associated data each use of the installation key binds its ciphertext to, byte for byte as the Kotlin server
//! builds it. A value encrypted for one use, reader or row does not open for another.
//!
//! The text is UTF-8, as Kotlin's `encodeToByteArray` writes it.

use crate::tokens::to_hex;

/// A reader's wrapped vault data key: `wordperch.vault-key/v1/<principal>` (`CredentialVault.keyContext`).
pub fn vault_key(principal: &str) -> Vec<u8> {
    crate::vault::key_context(principal)
}

/// An automation's webhook signing secret or Readwise token in `automation.secret`:
/// `wordperch.automation-secret/v1/<principal>/<automation id>` (`AutomationService.context`).
pub fn automation_secret(principal: &str, automation: &str) -> Vec<u8> {
    format!("wordperch.automation-secret/v1/{principal}/{automation}").into_bytes()
}

/// The owner's link to another library (#186), sealed in its member row: `wordperch.library-member/v1/<connection>`,
/// where the connection is `member-<key>` (`LibrarySource.memberLinkContext`).
pub fn library_member_link(connection: &str) -> Vec<u8> {
    format!("wordperch.library-member/v1/{connection}").into_bytes()
}

/// An OpenID Connect refresh token kept for a sign-in: `wordperch.oidc-refresh/<sign-in id>`
/// (`ProviderSessions.context`, sealed through `Library`'s `TokenSeal`).
pub fn oidc_refresh_token(sign_in: &str) -> Vec<u8> {
    format!("wordperch.oidc-refresh/{sign_in}").into_bytes()
}

/// The OpenID Connect client secret the owner saved (`IdentitySetup.SECRET_CONTEXT`).
pub const OIDC_CLIENT_SECRET: &[u8] = b"wordperch.server-secret/v1/oidc.client_secret";

/// The Web Push VAPID private key in `server_setting` `push.vapid.private` (`Library.vapidKeys`). The setting holds
/// the ciphertext in standard Base64 with padding; the plaintext is the raw 32-byte P-256 scalar.
pub const PUSH_VAPID_PRIVATE_KEY: &[u8] = b"wordperch.push.vapid";

/// A reader's Kavita key sealed in `library_reader.key_ciphertext` before the vault held it:
/// `<connection id>/<reader id>/<upstream id>` (`Library.scope`; `Library.moveKeysIntoVault` moves these into the
/// vault, and new rows hold random bytes instead).
pub fn kavita_key(connection: &str, reader: &str, upstream: &str) -> Vec<u8> {
    format!("{connection}/{reader}/{upstream}").into_bytes()
}

/// Who a catalog cursor was made for (`Library.cursorContext`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorHolder<'a> {
    /// A reading app's password grant: `app`.
    App,
    /// A signed-in session: the lowercase hex of its token's [`crate::tokens::verifier`].
    Session(&'a [u8]),
    /// A paired display, which has no session verifier: `display`.
    Display,
}

/// A catalog page cursor, encrypted and sent as unpadded Base64url:
/// `catalog/<connection>/<reader>/<holder>/<query>` (`Library.cursorContext`).
pub fn catalog_cursor(connection: &str, reader: &str, holder: CursorHolder<'_>, query: &str) -> Vec<u8> {
    let holder = match holder {
        CursorHolder::App => "app".to_owned(),
        CursorHolder::Session(verifier) => to_hex(verifier),
        CursorHolder::Display => "display".to_owned(),
    };
    format!("catalog/{connection}/{reader}/{holder}/{query}").into_bytes()
}
