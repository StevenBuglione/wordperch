use wordperch_core::db::Db;
use wordperch_crypto::tink::Aead;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CredentialSlot<'a> {
    pub kind: &'static str,
    pub provider: &'a str,
    pub method: &'static str,
    pub title: &'static str,
    pub reader_linked: bool,
}

#[derive(Clone, Copy)]
pub struct Entry<'a> {
    pub slot: CredentialSlot<'a>,
    pub secret: &'a str,
    pub label: Option<&'a str>,
}

impl std::fmt::Debug for Entry<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
pub struct Swap<'a> {
    pub expected: &'a str,
    pub secret: &'a str,
}

impl std::fmt::Debug for Swap<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Swap").finish_non_exhaustive()
    }
}

pub type Slot = CredentialSlot<'static>;
pub const KAVITA: Slot = Slot {
    kind: "library",
    provider: "kavita",
    method: "api_key",
    title: "Kavita account",
    reader_linked: true,
};

pub const OPENROUTER: Slot = Slot {
    kind: "intelligence",
    provider: "openrouter",
    method: "api_key",
    title: "OpenRouter API key",
    reader_linked: true,
};

pub const OPENAI: Slot = Slot {
    kind: "intelligence",
    provider: "openai",
    method: "api_key",
    title: "OpenAI API key",
    reader_linked: true,
};

pub const CODEX: Slot = Slot {
    kind: "intelligence",
    provider: "codex",
    method: "oauth",
    title: "ChatGPT sign-in",
    reader_linked: false,
};

pub const SLOTS: [Slot; 4] = [KAVITA, OPENROUTER, OPENAI, CODEX];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub handle: String,
    pub kind: String,
    pub provider: String,
    pub method: String,
    pub title: String,
    pub label: Option<String>,
    pub state: String,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noted {
    SignedIn,
    SignedOut,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub provider: String,
    pub what: Noted,
    pub at: i64,
}

pub const EVENTS_KEPT_IN_VIEW: i64 = 6;

pub trait Vault<D: Db> {
    fn fixed(kind: &str, provider: &str) -> Option<Slot>;
    fn checked<'a>(
        slot: Slot,
        secret: &'a str,
        label: Option<&'a str>,
    ) -> Result<(&'a str, Option<&'a str>), D::Failure>;
    fn link(
        tx: &D::Tx<'_>,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        secret: &str,
        now: i64,
    ) -> Result<String, D::Failure>;
    fn link_labelled(
        tx: &D::Tx<'_>,
        aead: &Aead,
        principal: &str,
        entry: Entry<'_>,
        now: i64,
    ) -> Result<String, D::Failure>;
    fn replace_if(
        tx: &D::Tx<'_>,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        swap: Swap<'_>,
        now: i64,
    ) -> Result<bool, D::Failure>;
    fn statuses(db: &D::Conn, principal: &str, now: i64) -> Result<Vec<Status>, D::Failure>;
    fn providers(db: &D::Conn, kind: &str) -> Result<Vec<String>, D::Failure>;
    fn slot_of(db: &D::Conn, principal: &str, handle: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn remove(tx: &D::Tx<'_>, principal: &str, handle: &str, now: i64) -> Result<(), D::Failure>;
    fn remove_every(tx: &D::Tx<'_>, kind: &str, provider: &str, now: i64) -> Result<usize, D::Failure>;
    fn needs_relink(tx: &D::Tx<'_>, principal: &str, slot: Slot, now: i64) -> Result<(), D::Failure>;
    fn noted(tx: &D::Tx<'_>, principal: &str, provider: &str, what: Noted, now: i64) -> Result<(), D::Failure>;
    fn history(db: &D::Conn, principal: &str) -> Result<Vec<Event>, D::Failure>;
    fn opened(
        db: &D::Conn,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        now: i64,
    ) -> Result<Option<(Zeroizing<String>, bool)>, D::Failure>;
    fn mark_used(tx: &D::Tx<'_>, principal: &str, slot: Slot, now: i64) -> Result<(), D::Failure>;
}
