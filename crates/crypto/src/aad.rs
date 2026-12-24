use crate::tokens::to_hex;

pub fn vault_key(principal: &str) -> Vec<u8> {
    crate::vault::key_context(principal)
}

pub fn automation_secret(principal: &str, automation: &str) -> Vec<u8> {
    format!("wordperch.automation-secret/v1/{principal}/{automation}").into_bytes()
}

pub fn library_member_link(connection: &str) -> Vec<u8> {
    format!("wordperch.library-member/v1/{connection}").into_bytes()
}

pub fn oidc_refresh_token(sign_in: &str) -> Vec<u8> {
    format!("wordperch.oidc-refresh/{sign_in}").into_bytes()
}

pub const OIDC_CLIENT_SECRET: &[u8] = b"wordperch.server-secret/v1/oidc.client_secret";

pub const SPEECH_SERVICE_KEY: &[u8] = b"wordperch.server-secret/v1/speech.key";

pub const VOICE_SERVICE_KEY: &[u8] = b"wordperch.server-secret/v1/voice.key";

pub const TELEMETRY_COLLECTOR_KEY: &[u8] = b"wordperch.server-secret/v1/telemetry.collector";

pub const ADDRESS_PROGRAM_STATE: &[u8] = b"wordperch.server-secret/v1/address.program";

pub const BACKUP_STORAGE_SECRET: &[u8] = b"wordperch.backup-storage/v1/secret";

pub const BACKUP_STORAGE_END: &[u8] = b"wordperch.backup-storage/v1/recovery-end";

pub fn backup_storage_set(set: &str) -> Vec<u8> {
    format!("wordperch.backup-storage/v1/set/{set}").into_bytes()
}

pub const PUSH_VAPID_PRIVATE_KEY: &[u8] = b"wordperch.push.vapid";

pub fn kavita_key(connection: &str, reader: &str, upstream: &str) -> Vec<u8> {
    format!("{connection}/{reader}/{upstream}").into_bytes()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorHolder<'a> {
    App,
    Session(&'a [u8]),
    Display,
}

pub fn catalog_cursor(connection: &str, reader: &str, holder: CursorHolder<'_>, query: &str) -> Vec<u8> {
    let holder = match holder {
        CursorHolder::App => "app".to_owned(),
        CursorHolder::Session(verifier) => to_hex(verifier),
        CursorHolder::Display => "display".to_owned(),
    };
    format!("catalog/{connection}/{reader}/{holder}/{query}").into_bytes()
}
