use crate::desk::PageDesk;
use crate::json::Json;
use crate::tokens::turn_shaped;
use crate::tools::Tool;
use serde_json::Value;
use std::collections::HashMap;
use std::pin::Pin;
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
    pub whole: i32,
    pub whole_chars: i32,
}

impl Default for TurnBudget {
    fn default() -> Self {
        Self {
            calls: 24,
            chars: 200_000,
            seconds: 180,
            whole: 24,
            whole_chars: 200_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub kind: &'static str,
    pub id: String,
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEvent {
    pub call_id: String,
    pub tool: String,
    pub args: Vec<(String, Json)>,
    pub numbered: bool,
    pub state: &'static str,
    pub summary: Option<String>,
    pub count: Option<i32>,
    pub chars: i32,
    pub spent: Option<Limit>,
    pub card: Option<Card>,
}

pub type Listener = Box<dyn Fn(ToolEvent) + Send + Sync>;

pub type LiveCall = Arc<dyn Fn(&str, &str) -> Result<String, Unmet> + Send + Sync>;

pub type LiveQuestion = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Option<Asked>> + Send>> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub thread: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmet {
    pub reason: &'static str,
    pub words: String,
}

pub type Soon<T> = Pin<Box<dyn Future<Output = T> + Send>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenPage {
    pub page: String,
    pub line: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrote {
    pub page: String,
    pub change: String,
    pub revision: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub now: String,
    pub before: String,
    pub question: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sight {
    #[default]
    Unknown,
    Showing,
    Above,
    Below,
}

pub trait LivePages: Send + Sync {
    fn open(&self) -> Option<OpenPage>;
    fn said(&self) -> Soon<Said>;
    fn wrote(&self, wrote: Wrote) -> Soon<Sight>;
    fn picture(&self, name: &str) -> Option<String>;
}

#[derive(Clone)]
pub struct Live {
    pub tools: Vec<Tool>,
    pub call: LiveCall,
    pub question: LiveQuestion,
    pub pages: Arc<dyn LivePages>,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Live({})", self.tools.len())
    }
}

#[derive(Clone)]
pub struct Drawing {
    pub tools: Vec<Tool>,
    pub call: LiveCall,
}

impl std::fmt::Debug for Drawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Drawing({})", self.tools.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnBook {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnProject {
    pub id: String,
    pub books: Vec<TurnBook>,
}

impl TurnProject {
    pub fn holds(&self, book: &str) -> bool {
        self.books.iter().any(|known| known.id == book)
    }
}

#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "each is one thing an answer may do")]
pub struct TurnFor {
    pub reader: String,
    pub book: Option<String>,
    pub project: Option<TurnProject>,
    pub thread: Option<String>,
    pub turn: String,
    pub live: Option<Live>,
    pub drawing: Option<Drawing>,
    pub passage: Option<String>,
    pub spoken: bool,
    pub acts: bool,
    pub chats: bool,
    pub helpers: bool,
    pub result_bytes: Option<u32>,
}

#[expect(clippy::struct_excessive_bools, reason = "each is one thing an answer may do")]
pub struct TurnGrant {
    pub reader: String,
    pub book: Option<String>,
    pub project: Option<TurnProject>,
    pub thread: Option<String>,
    pub turn: String,
    pub live: Option<Live>,
    pub drawing: Option<Drawing>,
    pub passage: Option<String>,
    pub spoken: bool,
    pub acts: bool,
    pub chats: bool,
    pub helpers: bool,
    pub result_bytes: Option<u32>,
    pub budget: TurnBudget,
    pub listener: Listener,
    pub expires: Instant,
    pub calls: AtomicI32,
    pub whole: AtomicI32,
    pub chars: AtomicI32,
    pub whole_chars: AtomicI32,
    pub revoked: AtomicBool,
    pub desk: Mutex<PageDesk>,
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
        let turn = self.budget.chars.saturating_sub(self.chars.load(Ordering::Acquire));
        let whole = self
            .budget
            .whole_chars
            .saturating_sub(self.whole_chars.load(Ordering::Acquire));
        turn.min(whole).max(0)
    }

    pub fn begin(&self) -> Option<String> {
        let turn = self.calls.fetch_add(1, Ordering::AcqRel) + 1;
        let n = self.whole.fetch_add(1, Ordering::AcqRel) + 1;
        (turn <= self.budget.calls && n <= self.budget.whole).then(|| format!("call-{n}"))
    }

    pub fn desk(&self) -> std::sync::MutexGuard<'_, PageDesk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn renew(&self) {
        self.calls.store(0, Ordering::Release);
        self.chars.store(0, Ordering::Release);
    }

    pub fn live_tools(&self) -> &[Tool] {
        let drawing = self.drawing.as_ref().map(|drawing| drawing.tools.as_slice());
        let live = self.live.as_ref().map(|live| live.tools.as_slice());
        live.or(drawing).unwrap_or_default()
    }

    pub fn spend(&self, sent: i32) {
        self.chars.fetch_add(sent, Ordering::AcqRel);
        self.whole_chars.fetch_add(sent, Ordering::AcqRel);
    }

    pub fn afford(&self, sent: i32) -> bool {
        let turn = self.chars.fetch_add(sent, Ordering::AcqRel);
        let whole = self.whole_chars.fetch_add(sent, Ordering::AcqRel);
        let fits =
            turn.saturating_add(sent) <= self.budget.chars && whole.saturating_add(sent) <= self.budget.whole_chars;
        if !fits {
            self.chars.fetch_sub(sent, Ordering::AcqRel);
            self.whole_chars.fetch_sub(sent, Ordering::AcqRel);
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
            project,
            thread,
            turn,
            live,
            drawing,
            passage,
            spoken,
            acts,
            chats,
            helpers,
            result_bytes,
        } = turn;
        assert!(!turn.trim().is_empty() && turn.chars().count() <= 100, "turn");
        let secret = prefixed_secret(TURN_TOKEN_PREFIX)?;
        let grant = TurnGrant {
            reader,
            book,
            project,
            thread,
            turn,
            live,
            drawing,
            passage,
            spoken,
            acts,
            chats,
            helpers,
            result_bytes,
            budget,
            listener,
            expires: Instant::now() + Duration::from_secs(budget.seconds + GRACE_SECONDS),
            calls: AtomicI32::new(0),
            whole: AtomicI32::new(0),
            chars: AtomicI32::new(0),
            whole_chars: AtomicI32::new(0),
            revoked: AtomicBool::new(false),
            desk: Mutex::default(),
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
