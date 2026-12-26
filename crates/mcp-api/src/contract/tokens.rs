use std::cell::Cell;
use std::fmt::Debug;

use wordperch_core::db::Db;

use super::{
    HARBOUR, LANTERN, NOW, OTHER, OTHER_KEY, OTHER_TOKEN, READER, READER_KEY, READER_TOKEN, RECENT, REVOKED_TOKEN,
    SCRIPT_TOKEN, STALE, UNKNOWN_TOKEN, UNUSED_KEY, UNUSED_TOKEN, held, some,
};
use crate::tokens::{Activity, AgentAccess, Holder, Tokens, shaped, turn_shaped};

const TURN_TOKEN: &str = "wpt_ContractTurnToken00000000000000000000000000";

fn activity<'a>(tool: &'a str, book: Option<&'a str>, summary: &'a str, chars: i32) -> Activity<'a> {
    Activity {
        tool,
        book,
        summary,
        chars,
    }
}

fn access(principal: &str, token: &str) -> AgentAccess {
    AgentAccess {
        principal: principal.to_owned(),
        token: token.to_owned(),
        allow_changes: false,
        label: "Synthetic agent".to_owned(),
        permitted: true,
    }
}

pub fn bearers_are_read_only_in_their_shape<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Tokens<D>,
{
    assert!(shaped(READER_TOKEN, "wpa_"));
    assert!(!shaped(READER_TOKEN, "wpt_"));
    assert!(turn_shaped(TURN_TOKEN));
    assert!(!turn_shaped(&format!("{TURN_TOKEN}0")));
    assert!(!turn_shaped("wpt_short"));
    assert_eq!(M::agent_bearer(&format!("Bearer {READER_TOKEN}")), Some(READER_TOKEN));
    assert_eq!(M::agent_bearer(&format!("bearer  {READER_TOKEN} ")), Some(READER_TOKEN));
    assert_eq!(M::agent_bearer(&format!("BEARER {READER_TOKEN}")), Some(READER_TOKEN));
    assert_eq!(M::agent_bearer(&format!("Bearer {READER_TOKEN}x")), None);
    assert_eq!(M::agent_bearer(&format!("Basic {READER_TOKEN}")), None);
    assert_eq!(M::agent_bearer(READER_TOKEN), None);
    assert_eq!(M::agent_bearer(&format!("Bearer {TURN_TOKEN}")), None);
    assert_eq!(
        M::agent_bearer(&format!("Bearer {READER_TOKEN}{}", " ".repeat(200))),
        None
    );
    let dotted = format!("Bearer wpa_{}", ".".repeat(43));
    assert_eq!(M::agent_bearer(&dotted), None);
    assert_eq!(M::agent_bearer(""), None);
    assert_eq!(M::agent_bearer("Bearer"), None);
    assert_eq!(M::turn_bearer(&format!("Bearer {TURN_TOKEN}")), Some(TURN_TOKEN));
    assert_eq!(M::turn_bearer(&format!("Bearer {READER_TOKEN}")), None);
    assert_eq!(M::turn_bearer(&format!("Token {TURN_TOKEN}")), None);
    Ok(())
}

pub fn an_agent_token_authenticates_its_reader<D, M>(
    db: &D::Conn,
    used: impl Fn(&D::Conn, &str) -> Option<i64>,
) -> Result<(), String>
where
    D: Db,
    M: Tokens<D>,
    D::Failure: Debug,
{
    assert_eq!(used(db, READER_KEY), Some(STALE));
    let asked = Cell::new(None);
    let reader = held(
        "authenticate the reader",
        M::authenticate(db, READER_TOKEN, NOW, |principal| {
            asked.set(Some(principal.to_owned()));
            Ok(Holder::Allowed)
        }),
    )?;
    let reader = some("the reader's access", reader)?;
    assert_eq!(asked.take().as_deref(), Some(READER));
    assert_eq!(
        reader,
        AgentAccess {
            principal: READER.to_owned(),
            token: READER_KEY.to_owned(),
            allow_changes: true,
            label: "Lab agent".to_owned(),
            permitted: true,
        }
    );
    assert_eq!(used(db, READER_KEY), Some(NOW));
    let other = held(
        "authenticate a reader without AI",
        M::authenticate(db, OTHER_TOKEN, NOW, |_| Ok(Holder::WithoutAi)),
    )?;
    let other = some("the other reader's access", other)?;
    assert_eq!((other.principal.as_str(), other.token.as_str()), (OTHER, OTHER_KEY));
    assert!(!other.allow_changes);
    assert!(!other.permitted);
    assert_eq!(used(db, OTHER_KEY), Some(RECENT));
    let unused = held(
        "authenticate a token never used",
        M::authenticate(db, UNUSED_TOKEN, NOW, |_| Ok(Holder::Allowed)),
    )?;
    assert_eq!(some("the unused token's access", unused)?.token, UNUSED_KEY);
    assert_eq!(used(db, UNUSED_KEY), Some(NOW));
    for (step, token) in [
        ("an unknown token", UNKNOWN_TOKEN),
        ("a revoked token", REVOKED_TOKEN),
        ("a script's key", SCRIPT_TOKEN),
    ] {
        let refused = held(
            step,
            M::authenticate(db, token, NOW + 1, |principal| {
                asked.set(Some(principal.to_owned()));
                Ok(Holder::Allowed)
            }),
        )?;
        assert_eq!(refused, None, "{step}");
        assert_eq!(asked.take(), None, "{step}");
    }
    let gone = held(
        "authenticate for a reader who is gone",
        M::authenticate(db, READER_TOKEN, NOW + 120, |_| Ok(Holder::Gone)),
    )?;
    assert_eq!(gone, None);
    assert_eq!(used(db, READER_KEY), Some(NOW), "a refused token isn't used");
    let later = NOW + 59;
    let again = held(
        "authenticate within the minute",
        M::authenticate(db, READER_TOKEN, later, |_| Ok(Holder::Allowed)),
    )?;
    assert!(again.is_some());
    assert_eq!(used(db, READER_KEY), Some(NOW));
    let after = NOW + 60;
    held(
        "authenticate a minute later",
        M::authenticate(db, READER_TOKEN, after, |_| Ok(Holder::Allowed)),
    )?;
    assert_eq!(used(db, READER_KEY), Some(after));
    Ok(())
}

pub fn activity_is_logged_and_counted_per_book<D, M>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Tokens<D>,
    D::Failure: Debug,
{
    assert_eq!(held("quoted so far", M::quoted(db, READER_KEY, LANTERN, 0))?, 800);
    assert_eq!(held("quoted since", M::quoted(db, READER_KEY, LANTERN, 150))?, 500);
    assert_eq!(held("quoted lately", M::quoted(db, READER_KEY, LANTERN, NOW))?, 0);
    assert_eq!(held("another book", M::quoted(db, READER_KEY, HARBOUR, 0))?, 50);
    assert_eq!(held("another token", M::quoted(db, OTHER_KEY, LANTERN, 0))?, 70);
    assert_eq!(
        held("an unknown book", M::quoted(db, READER_KEY, "book-missing", 0))?,
        0
    );
    let reader = access(READER, READER_KEY);
    held(
        "log a passage",
        M::log(
            db,
            &reader,
            activity("get_passage", Some(LANTERN), "Quoted a passage", 700),
            NOW,
        ),
    )?;
    let long = "x".repeat(1_000);
    held(
        "log a long summary",
        M::log(db, &reader, activity("get_passage", Some(LANTERN), &long, 25), NOW + 1),
    )?;
    held(
        "log a change without a book",
        M::log(db, &reader, activity("create_note", None, "Saved a note", 900), NOW + 2),
    )?;
    assert_eq!(held("quoted after", M::quoted(db, READER_KEY, LANTERN, 0))?, 1_525);
    assert_eq!(held("quoted today", M::quoted(db, READER_KEY, LANTERN, NOW))?, 725);
    assert_eq!(
        held("quoted at the end", M::quoted(db, READER_KEY, LANTERN, NOW + 1))?,
        25
    );
    assert_eq!(held("the other book after", M::quoted(db, READER_KEY, HARBOUR, 0))?, 50);
    assert_eq!(held("the other token after", M::quoted(db, OTHER_KEY, LANTERN, 0))?, 70);
    let other = access(OTHER, OTHER_KEY);
    held(
        "log for the other reader",
        M::log(db, &other, activity("get_passage", Some(HARBOUR), "Quoted", 11), NOW),
    )?;
    assert_eq!(
        held("the other reader's book", M::quoted(db, OTHER_KEY, HARBOUR, 0))?,
        11
    );
    assert_eq!(held("the reader's book", M::quoted(db, READER_KEY, HARBOUR, 0))?, 50);
    Ok(())
}
