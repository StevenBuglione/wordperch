use rusqlite::{Connection, Transaction, params};
use wordperch_accounts_api::vault::{EVENTS_KEPT_IN_VIEW, Event, Noted};
use wordperch_store::Result;

const KIND: &str = "intelligence";

pub(super) fn noted(tx: &Transaction<'_>, principal: &str, provider: &str, what: Noted, now: i64) -> Result<()> {
    let (action, actor) = match what {
        Noted::SignedIn => ("linked", "reader"),
        Noted::SignedOut => ("removed", "reader"),
        Noted::Refused => ("needs_relink", "server"),
    };
    super::audit(tx, principal, provider, (KIND, provider), (action, actor), now)
}

pub(super) fn of(db: &Connection, principal: &str) -> Result<Vec<Event>> {
    let mut statement = db.prepare_cached(
        "SELECT provider,action,occurred_at FROM (
             SELECT id,provider,action,occurred_at,row_number() OVER (PARTITION BY provider ORDER BY id DESC) AS place
             FROM credential_audit
             WHERE principal_id=? AND kind=? AND NOT (action='replaced' AND actor='server')
         ) WHERE place<=? ORDER BY id DESC",
    )?;
    let rows = statement.query_map(params![principal, KIND, EVENTS_KEPT_IN_VIEW], |row| {
        let action: String = row.get(1)?;
        Ok(Event {
            provider: row.get(0)?,
            what: match action.as_str() {
                "removed" => Noted::SignedOut,
                "needs_relink" => Noted::Refused,
                _ => Noted::SignedIn,
            },
            at: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::super::tests::database;
    use super::super::{CODEX, Swap, link, needs_relink, remove, replace_if, statuses};
    use super::*;

    fn seen(db: &Connection, reader: &str, provider: &str) -> Vec<(Noted, i64)> {
        let events = of(db, reader).unwrap().into_iter();
        events
            .filter(|event| event.provider == provider)
            .map(|event| (event.what, event.at))
            .collect()
    }

    #[test]
    fn a_reader_sees_their_own_latest_sign_ins_and_no_refresh() {
        let mut db = database();
        let aead = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let tx = db.transaction().unwrap();
        link(&tx, &aead, "ann", CODEX, "first", 10).unwrap();
        let swap = Swap {
            expected: "first",
            secret: "second",
        };
        assert!(replace_if(&tx, &aead, "ann", CODEX, swap, 11).unwrap());
        needs_relink(&tx, "ann", CODEX, 12).unwrap();
        let handle = statuses(&tx, "ann", 12).unwrap().remove(0).handle;
        remove(&tx, "ann", &handle, 13).unwrap();
        assert_eq!(
            seen(&tx, "ann", "codex"),
            [(Noted::SignedOut, 13), (Noted::Refused, 12), (Noted::SignedIn, 10)]
        );
        for at in 20..30 {
            noted(&tx, "ann", "claude", Noted::SignedIn, at).unwrap();
        }
        let claude = seen(&tx, "ann", "claude");
        assert_eq!(claude.len(), 6, "only the latest are listed");
        assert_eq!(claude.first(), Some(&(Noted::SignedIn, 29)));
        assert_eq!(seen(&tx, "ann", "codex").len(), 3, "another account keeps its own");
        assert_eq!(of(&tx, "bob").unwrap(), []);
    }
}
