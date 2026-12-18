//! Short-lived tokens for one chat turn (#215, Kotlin `mcp/TurnTokens.kt`): a harness reaches WordPerch's book tools
//! as one reader, for one book, during one turn alone, within a budget of calls, characters and time. They live in
//! memory only, by digest, so a restart revokes them all.
//!
//! Nothing mints one yet, in either server: chat turns that run agents move later, and mint here. Until then this
//! process holds none, so a `wpt_` token is refused, as Kotlin refuses it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use wordperch_crypto::tokens::{TURN_TOKEN_PREFIX, prefixed_secret, turn_token_digest};

use crate::json::Json;
use crate::tokens::turn_shaped;

/// What one turn may spend (`TurnBudget`): calls, characters sent to the provider, and seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnBudget {
    pub calls: i32,
    pub chars: i32,
    pub seconds: u64,
}

impl Default for TurnBudget {
    fn default() -> Self {
        Self {
            calls: 12,
            chars: 60_000,
            seconds: 90,
        }
    }
}

/// One tool call of a turn as it starts (`running`) and ends (`done` or `failed`) (`AgentToolEvent`). `summary` never
/// holds book text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEvent {
    pub call_id: String,
    pub tool: String,
    pub args: Vec<(String, Json)>,
    pub state: &'static str,
    pub summary: Option<String>,
    pub count: Option<i32>,
    pub chars: i32,
    pub card: Option<Json>,
}

/// Who hears a turn's tool events.
pub type Listener = Box<dyn Fn(ToolEvent) + Send + Sync>;

/// What a turn's token opens (`TurnGrant`).
pub struct TurnGrant {
    pub reader: String,
    pub book: String,
    pub turn: String,
    pub budget: TurnBudget,
    listener: Listener,
    expires: Instant,
    calls: AtomicI32,
    chars: AtomicI32,
    revoked: AtomicBool,
}

impl std::fmt::Debug for TurnGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnGrant")
            .field("turn", &self.turn)
            .finish_non_exhaustive()
    }
}

impl TurnGrant {
    /// Not revoked and not past its time.
    pub fn live(&self) -> bool {
        !self.revoked.load(Ordering::Acquire) && Instant::now() < self.expires
    }

    /// Characters the turn may still send.
    pub fn chars_left(&self) -> i32 {
        (self.budget.chars - self.chars.load(Ordering::Acquire)).max(0)
    }

    /// A new call's ID, or `None` once the turn has used its calls.
    pub fn begin(&self) -> Option<String> {
        let n = self.calls.fetch_add(1, Ordering::AcqRel) + 1;
        (n <= self.budget.calls).then(|| format!("call-{n}"))
    }

    pub fn spend(&self, sent: i32) {
        self.chars.fetch_add(sent, Ordering::AcqRel);
    }

    /// Tells the turn; a listener that fails is ignored, as `runCatching` ignores it.
    pub fn emit(&self, event: ToolEvent) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.listener)(event)));
    }

    pub fn revoke(&self) {
        self.revoked.store(true, Ordering::Release);
    }
}

/// How long after the turn's own seconds a token still opens, for a call already on its way.
const GRACE_SECONDS: u64 = 30;

/// The live turn tokens, by digest (`TurnTokens`).
#[derive(Debug, Default)]
pub struct TurnTokens {
    grants: Mutex<HashMap<String, Arc<TurnGrant>>>,
}

impl TurnTokens {
    fn grants(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<TurnGrant>>> {
        self.grants.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new token for `turn` (`mint`): the secret, shown to the harness alone.
    pub fn mint(
        &self,
        reader: &str,
        book: &str,
        turn: &str,
        budget: TurnBudget,
        listener: Listener,
    ) -> Result<String, wordperch_crypto::Error> {
        assert!(!turn.trim().is_empty() && turn.chars().count() <= 100, "turn");
        let secret = prefixed_secret(TURN_TOKEN_PREFIX)?;
        let grant = TurnGrant {
            reader: reader.to_owned(),
            book: book.to_owned(),
            turn: turn.to_owned(),
            budget,
            listener,
            expires: Instant::now() + Duration::from_secs(budget.seconds + GRACE_SECONDS),
            calls: AtomicI32::new(0),
            chars: AtomicI32::new(0),
            revoked: AtomicBool::new(false),
        };
        let mut grants = self.grants();
        grants.retain(|_, g| g.live());
        grants.insert(turn_token_digest(&secret), Arc::new(grant));
        Ok(secret)
    }

    /// Ends `turn`: every token minted for it stops at once.
    pub fn revoke(&self, turn: &str) {
        self.grants().retain(|_, grant| {
            let ends = grant.turn == turn;
            if ends {
                grant.revoke();
            }
            !ends
        });
    }

    /// The grant a live token opens.
    pub fn grant(&self, secret: &str) -> Option<Arc<TurnGrant>> {
        if !turn_shaped(secret) {
            return None;
        }
        let digest = turn_token_digest(secret);
        let mut grants = self.grants();
        let grant = grants.get(&digest)?.clone();
        if !grant.live() {
            grants.remove(&digest);
            return None;
        }
        Some(grant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_token_opens_its_grant_until_revoked() {
        let tokens = TurnTokens::default();
        let secret = tokens
            .mint("r", "b", "t", TurnBudget::default(), Box::new(|_| {}))
            .unwrap();
        let grant = tokens.grant(&secret).expect("a live grant");
        assert_eq!((grant.reader.as_str(), grant.book.as_str()), ("r", "b"));
        assert!(tokens.grant(&format!("wpt_{}", "A".repeat(43))).is_none());
        tokens.revoke("t");
        assert!(tokens.grant(&secret).is_none());
        assert!(!grant.live());
    }

    #[test]
    fn a_turn_spends_its_calls() {
        let tokens = TurnTokens::default();
        let budget = TurnBudget {
            calls: 2,
            ..TurnBudget::default()
        };
        let secret = tokens.mint("r", "b", "t", budget, Box::new(|_| {})).unwrap();
        let grant = tokens.grant(&secret).unwrap();
        assert_eq!(grant.begin().as_deref(), Some("call-1"));
        assert_eq!(grant.begin().as_deref(), Some("call-2"));
        assert_eq!(grant.begin(), None);
        grant.spend(59_000);
        assert_eq!(grant.chars_left(), 1_000);
    }
}
