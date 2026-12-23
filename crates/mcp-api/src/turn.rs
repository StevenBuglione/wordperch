use crate::json::Json;
use crate::tokens::turn_shaped;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicI32;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::time::Instant;
use wordperch_crypto::tokens::TURN_TOKEN_PREFIX;
use wordperch_crypto::tokens::prefixed_secret;
use wordperch_crypto::tokens::turn_token_digest;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnBudget {
    pub calls: i32,
    pub chars: i32,
    pub seconds: u64,
}

impl Default for TurnBudget {
    fn default() -> Self {
        Self {
            calls: 24,
            chars: 200_000,
            seconds: 180,
        }
    }
}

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

pub type Listener = Box<dyn Fn(ToolEvent) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFor {
    pub reader: String,
    pub book: Option<String>,
    pub thread: Option<String>,
    pub turn: String,
    pub passage: Option<String>,
    pub spoken: bool,
    pub acts: bool,
}

pub struct TurnGrant {
    pub reader: String,
    pub book: Option<String>,
    pub thread: Option<String>,
    pub turn: String,
    pub passage: Option<String>,
    pub spoken: bool,
    pub acts: bool,
    pub budget: TurnBudget,
    pub listener: Listener,
    pub expires: Instant,
    pub calls: AtomicI32,
    pub chars: AtomicI32,
    pub revoked: AtomicBool,
}

impl std::fmt::Debug for TurnGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnGrant")
            .field("turn", &self.turn)
            .finish_non_exhaustive()
    }
}

impl TurnGrant {
    pub fn live(&self) -> bool {
        !self.revoked.load(Ordering::Acquire) && Instant::now() < self.expires
    }

    pub fn chars_left(&self) -> i32 {
        (self.budget.chars - self.chars.load(Ordering::Acquire)).max(0)
    }

    pub fn begin(&self) -> Option<String> {
        let n = self.calls.fetch_add(1, Ordering::AcqRel) + 1;
        (n <= self.budget.calls).then(|| format!("call-{n}"))
    }

    pub fn spend(&self, sent: i32) {
        self.chars.fetch_add(sent, Ordering::AcqRel);
    }

    pub fn afford(&self, sent: i32) -> bool {
        let before = self.chars.fetch_add(sent, Ordering::AcqRel);
        let fits = before.saturating_add(sent) <= self.budget.chars;
        if !fits {
            self.chars.fetch_sub(sent, Ordering::AcqRel);
        }
        fits
    }

    pub fn emit(&self, event: ToolEvent) {
        drop(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (self.listener)(event);
        })));
    }

    pub fn revoke(&self) {
        self.revoked.store(true, Ordering::Release);
    }
}

pub const GRACE_SECONDS: u64 = 30;

#[derive(Debug, Default)]
pub struct TurnTokens {
    pub grants: Mutex<HashMap<String, Arc<TurnGrant>>>,
}

impl TurnTokens {
    pub fn grants(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<TurnGrant>>> {
        self.grants.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn mint(
        &self,
        turn: TurnFor,
        budget: TurnBudget,
        listener: Listener,
    ) -> Result<String, wordperch_crypto::Error> {
        let TurnFor {
            reader,
            book,
            thread,
            turn,
            passage,
            spoken,
            acts,
        } = turn;
        assert!(!turn.trim().is_empty() && turn.chars().count() <= 100, "turn");
        let secret = prefixed_secret(TURN_TOKEN_PREFIX)?;
        let grant = TurnGrant {
            reader,
            book,
            thread,
            turn,
            passage,
            spoken,
            acts,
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

    pub fn revoke(&self, turn: &str) {
        self.grants().retain(|_, grant| {
            let ends = grant.turn == turn;
            if ends {
                grant.revoke();
            }
            !ends
        });
    }

    pub fn grant(&self, secret: &str) -> Option<Arc<TurnGrant>> {
        if !turn_shaped(secret) {
            return None;
        }
        let digest = turn_token_digest(secret);
        let mut grants = self.grants();
        let grant = Arc::clone(grants.get(&digest)?);
        if !grant.live() {
            grants.remove(&digest);
            return None;
        }
        Some(grant)
    }
}
