pub use wordperch_mcp_api::turn::{Listener, ToolEvent, TurnBudget, TurnFor, TurnGrant, TurnTokens};

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> TurnFor {
        TurnFor {
            reader: "r".into(),
            book: Some("b".into()),
            project: None,
            thread: None,
            turn: "t".into(),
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

    #[test]
    fn a_turn_token_opens_its_grant_until_revoked() {
        let tokens = TurnTokens::default();
        let secret = tokens.mint(asked(), TurnBudget::default(), Box::new(|_| {})).unwrap();
        let grant = tokens.grant(&secret).expect("a live grant");
        assert_eq!((grant.reader.as_str(), grant.book.as_deref()), ("r", Some("b")));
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
        let secret = tokens.mint(asked(), budget, Box::new(|_| {})).unwrap();
        let grant = tokens.grant(&secret).unwrap();
        assert_eq!(grant.begin().as_deref(), Some("call-1"));
        assert_eq!(grant.begin().as_deref(), Some("call-2"));
        assert_eq!(grant.begin(), None);
        grant.spend(199_000);
        assert_eq!(grant.chars_left(), 1_000);
    }
}
