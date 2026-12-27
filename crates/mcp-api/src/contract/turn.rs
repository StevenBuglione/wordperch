use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use wordperch_core::db::Db;
use wordperch_crypto::tokens::turn_token_digest;

use super::{held, some};
use crate::json::Json;
use crate::tokens::{Tokens, turn_shaped};
use crate::turn::{GRACE_SECONDS, Listener, ToolEvent, TurnBudget, TurnFor, TurnGrant, TurnTokens};

const READER: &str = "reader";
const BOOK: &str = "book-lantern";
const THREAD: &str = "thread-1";
const TURN: &str = "turn-1";
const OTHER_TURN: &str = "turn-2";
const STRANGER: &str = "wpt_ContractStrangerTurnToken000000000000000000";

fn asked(turn: &str) -> TurnFor {
    TurnFor {
        reader: READER.to_owned(),
        book: Some(BOOK.to_owned()),
        project: None,
        thread: Some(THREAD.to_owned()),
        turn: turn.to_owned(),
        live: None,
        drawing: None,
        passage: None,
        spoken: false,
        acts: false,
        chats: false,
        helpers: false,
        result_bytes: None,
    }
}

fn quiet() -> Listener {
    Box::new(|_| {})
}

fn event(call_id: &str, chars: i32) -> ToolEvent {
    ToolEvent {
        call_id: call_id.to_owned(),
        tool: "get_chapter".to_owned(),
        args: vec![("chapter".to_owned(), Json::Literal("2".to_owned()))],
        numbered: true,
        state: "done",
        summary: Some("Read a chapter".to_owned()),
        count: None,
        chars,
        spent: None,
        card: None,
    }
}

pub fn a_turn_token_opens_its_grant_until_revoked_or_expired<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Tokens<D>,
{
    let tokens = TurnTokens::default();
    let secret = held("mint", tokens.mint(asked(TURN), TurnBudget::default(), quiet()))?;
    assert!(turn_shaped(&secret));
    assert_eq!(M::turn_bearer(&format!("Bearer {secret}")), Some(secret.as_str()));
    assert_eq!(M::agent_bearer(&format!("Bearer {secret}")), None);
    let grant = some("a live grant", tokens.grant(&secret))?;
    assert_eq!(
        (grant.reader.as_str(), grant.book.as_deref(), grant.turn.as_str()),
        (READER, Some(BOOK), TURN)
    );
    assert_eq!(grant.thread.as_deref(), Some(THREAD));
    assert!(grant.live());
    let horizon = Instant::now() + std::time::Duration::from_secs(TurnBudget::default().seconds + GRACE_SECONDS);
    assert!(grant.expires <= horizon);
    assert!(tokens.grant(STRANGER).is_none());
    assert!(tokens.grant("not a token").is_none());
    let second = held(
        "mint another",
        tokens.mint(asked(OTHER_TURN), TurnBudget::default(), quiet()),
    )?;
    assert_ne!(second, secret);
    tokens.revoke(TURN);
    assert!(tokens.grant(&secret).is_none());
    assert!(!grant.live());
    assert!(tokens.grant(&second).is_some());
    let expired = "wpt_ContractExpiredTurnToken0000000000000000000";
    let lapsed = Arc::new(TurnGrant {
        reader: READER.to_owned(),
        book: Some(BOOK.to_owned()),
        project: None,
        thread: None,
        turn: "turn-lapsed".to_owned(),
        live: None,
        drawing: None,
        passage: None,
        spoken: false,
        acts: false,
        chats: false,
        helpers: false,
        result_bytes: None,
        budget: TurnBudget::default(),
        listener: quiet(),
        expires: Instant::now(),
        calls: AtomicI32::new(0),
        whole: AtomicI32::new(0),
        chars: AtomicI32::new(0),
        whole_chars: AtomicI32::new(0),
        revoked: AtomicBool::new(false),
        desk: Mutex::default(),
    });
    tokens.grants().insert(turn_token_digest(expired), Arc::clone(&lapsed));
    assert!(!lapsed.live());
    assert!(tokens.grant(expired).is_none());
    assert!(!tokens.grants().contains_key(&turn_token_digest(expired)));
    tokens.grants().insert(turn_token_digest(expired), lapsed);
    held(
        "mint a third",
        tokens.mint(asked("turn-3"), TurnBudget::default(), quiet()),
    )?;
    assert!(!tokens.grants().contains_key(&turn_token_digest(expired)));
    assert_eq!(tokens.grants().len(), 2);
    Ok(())
}

pub fn a_turn_spends_its_budget_and_reports_its_events<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Tokens<D>,
{
    let tokens = TurnTokens::default();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let ear = Arc::clone(&heard);
    let budget = TurnBudget {
        calls: 2,
        chars: 1_000,
        seconds: 5,
        whole: 3,
        whole_chars: 2_000,
    };
    let listener: Listener = Box::new(move |event: ToolEvent| {
        ear.lock().unwrap_or_else(PoisonError::into_inner).push(event);
    });
    let secret = held("mint", tokens.mint(asked(TURN), budget, listener))?;
    let grant = some("the grant", tokens.grant(&secret))?;
    assert_eq!(grant.budget, budget);
    assert_eq!(grant.begin().as_deref(), Some("call-1"));
    assert_eq!(grant.begin().as_deref(), Some("call-2"));
    assert_eq!(grant.begin(), None);
    assert_eq!(grant.chars_left(), 1_000);
    grant.spend(400);
    assert_eq!(grant.chars_left(), 600);
    assert!(!grant.afford(601));
    assert!(grant.afford(100));
    assert_eq!(grant.chars_left(), 500);
    grant.spend(900);
    assert_eq!(grant.chars_left(), 0);
    grant.emit(event("call-1", 400));
    grant.emit(event("call-2", 900));
    let events = heard.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(events, [event("call-1", 400), event("call-2", 900)]);
    grant.renew();
    assert_eq!(
        grant.chars_left(),
        600,
        "the characters of every turn count toward the whole"
    );
    assert!(!grant.afford(601) && grant.afford(600));
    grant.renew();
    assert_eq!(grant.chars_left(), 0);
    assert_eq!(grant.begin(), None, "a new turn still counts toward the whole");
    let loud = held(
        "mint a turn whose listener fails",
        tokens.mint(asked(OTHER_TURN), TurnBudget::default(), Box::new(panicking_listener)),
    )?;
    let failing = some("the failing grant", tokens.grant(&loud))?;
    failing.emit(event("call-1", 0));
    assert!(failing.live());
    assert_eq!(
        TurnBudget::default(),
        TurnBudget {
            calls: 24,
            chars: 200_000,
            seconds: 180,
            whole: 24,
            whole_chars: 200_000
        }
    );
    Ok(())
}

#[expect(
    clippy::panic,
    reason = "the listener panics so the check can show that emit catches it and the turn stays live"
)]
fn panicking_listener<T>(_: T) {
    panic!("listener");
}
