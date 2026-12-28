use std::fmt::Debug;

use serde_json::Value;
use wordperch_core::db::Db;

use super::{DAY, FEED, FINISHED_EVENT, HIGHLIGHT_EVENT, KEEPER, NOW, OTHER, QUIET, held, refused, some, strings};
use crate::automations::{Automations, Change, Delivery, Due, Outcome};

fn only<D, N>(db: &D::Conn, now: i64) -> Result<Due, String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let due = held("due", N::due(db, now, 10, true))?;
    assert_eq!(due.len(), 1, "{due:?}");
    some("the due delivery", due.into_iter().next())
}

fn history<D, N>(db: &D::Conn) -> Result<Vec<Delivery>, String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    held("deliveries", N::deliveries(db, KEEPER, FEED))
}

fn of(deliveries: &[Delivery], event: &str) -> Result<Delivery, String> {
    some(event, deliveries.iter().find(|d| d.event == event).cloned())
}

pub fn a_delivery_backs_off_in_order_then_gives_up<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let first = only::<D, N>(db, NOW)?;
    assert_eq!(
        (first.automation.as_str(), first.event.as_str(), first.attempts),
        (FEED, FINISHED_EVENT, 0)
    );
    assert_eq!(held("due without hooks", N::due(db, NOW, 10, false))?.len(), 1);
    let row = some("event", held("event row", N::event_row(db, FINISHED_EVENT))?)?;
    assert_eq!(
        (row.principal.as_str(), row.kind.as_str(), row.book.as_str(), row.at),
        (KEEPER, "book.finished", "book-lantern", 500)
    );
    assert_eq!(row.data.get("bookId"), Some(&Value::String("book-lantern".to_owned())));
    assert!(held("missing event", N::event_row(db, "event-missing"))?.is_none());
    held(
        "retry later",
        N::finish(db, &first, &Outcome::Retry("busy".to_owned(), None), NOW, 0.0),
    )?;
    let deliveries = history::<D, N>(db)?;
    let events: Vec<&str> = deliveries.iter().map(|d| d.event.as_str()).collect();
    assert_eq!(events, [HIGHLIGHT_EVENT, FINISHED_EVENT]);
    let waiting = of(&deliveries, FINISHED_EVENT)?;
    assert_eq!(
        (waiting.state.as_str(), waiting.attempts, waiting.next_at),
        ("pending", 1, Some(NOW + 30))
    );
    assert_eq!((waiting.detail.as_deref(), waiting.finished_at), (Some("busy"), None));
    let view = held("view", N::view(db, KEEPER, FEED))?;
    let last = some("last", view.last)?;
    assert_eq!((last.state.as_str(), last.at, view.waiting), ("retrying", NOW, 2));
    assert!(held("nothing due yet", N::due(db, NOW + 29, 10, true))?.is_empty());
    let again = only::<D, N>(db, NOW + 30)?;
    assert_eq!((again.seq, again.attempts), (first.seq, 1));
    held(
        "retry when asked",
        N::finish(db, &again, &Outcome::Retry("slow".to_owned(), Some(600)), NOW + 30, 0.0),
    )?;
    assert_eq!(of(&history::<D, N>(db)?, FINISHED_EVENT)?.next_at, Some(NOW + 630));
    let last_try = Due { attempts: 9, ..again };
    held(
        "give up",
        N::finish(db, &last_try, &Outcome::Retry("busy".to_owned(), None), NOW + 700, 0.0),
    )?;
    let given_up = of(&history::<D, N>(db)?, FINISHED_EVENT)?;
    assert_eq!((given_up.state.as_str(), given_up.attempts), ("failed", 10));
    assert_eq!(given_up.detail.as_deref(), Some("busy Gave up after 10 tries."));
    assert_eq!((given_up.finished_at, given_up.next_at), (Some(NOW + 700), None));
    let next = only::<D, N>(db, NOW + 700)?;
    assert_eq!(next.event, HIGHLIGHT_EVENT);
    held(
        "deliver",
        N::finish(db, &next, &Outcome::Delivered(Some("Sent.".to_owned())), NOW + 700, 0.0),
    )?;
    let delivered = of(&history::<D, N>(db)?, HIGHLIGHT_EVENT)?;
    assert_eq!(
        (delivered.state.as_str(), delivered.detail.as_deref()),
        ("delivered", Some("Sent."))
    );
    let view = held("view after delivery", N::view(db, KEEPER, FEED))?;
    assert_eq!(
        (some("last", view.last)?.state.as_str(), view.waiting),
        ("delivered", 0)
    );
    assert!(held("a paused automation waits", N::due(db, NOW + DAY, 10, true))?.is_empty());
    refused(
        "another reader's deliveries",
        N::deliveries(db, OTHER, FEED),
        "automation_not_found",
    )?;
    Ok(())
}

pub fn a_waiting_delivery_never_gives_up_and_goes_before_later_ones_of_its_book<D, N>(
    db: &D::Conn,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let waits = Outcome::Waits("not yet".to_owned());
    let mut at = NOW;
    for _ in 0..20 {
        let due = held("due", N::due(db, at, 10, true))?;
        let first = some("the waiting delivery", due.into_iter().next())?;
        assert_eq!((first.event.as_str(), first.attempts), (FINISHED_EVENT, 0));
        held("wait", N::finish(db, &first, &waits, at, 0.0))?;
        let waiting = of(&history::<D, N>(db)?, FINISHED_EVENT)?;
        assert_eq!(
            (waiting.state.as_str(), waiting.next_at, waiting.detail.as_deref()),
            ("pending", Some(at + 300), Some("not yet"))
        );
        let last = some("last", held("view", N::view(db, KEEPER, FEED))?.last)?;
        assert_eq!(last.state, "retrying");
        assert!(held("the same book waits", N::due(db, at + 299, 10, true))?.is_empty());
        at += 300;
    }
    let first = only::<D, N>(db, at)?;
    assert_eq!(first.event, FINISHED_EVENT);
    held("deliver", N::finish(db, &first, &Outcome::Delivered(None), at, 0.0))?;
    assert_eq!(only::<D, N>(db, at)?.event, HIGHLIGHT_EVENT);
    Ok(())
}

pub fn a_failed_delivery_is_retried_skipped_and_dropped_with_its_automation<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let first = only::<D, N>(db, NOW)?;
    held(
        "refuse",
        N::finish(db, &first, &Outcome::Failed("refused".to_owned()), NOW, 0.0),
    )?;
    let failed = of(&history::<D, N>(db)?, FINISHED_EVENT)?;
    assert_eq!(
        (failed.state.as_str(), failed.attempts, failed.detail.as_deref()),
        ("failed", 1, Some("refused"))
    );
    refused(
        "another reader's retry",
        N::retry(db, OTHER, FEED, NOW),
        "automation_not_found",
    )?;
    held("retry", N::retry(db, KEEPER, FEED, NOW + 10))?;
    let retried = of(&history::<D, N>(db)?, FINISHED_EVENT)?;
    assert_eq!((retried.state.as_str(), retried.attempts), ("pending", 0));
    assert_eq!((retried.next_at, retried.finished_at), (Some(NOW + 10), None));
    let feed = held("feed", N::own(db, KEEPER, FEED))?;
    let fewer = Change {
        paused: None,
        label: None,
        events: Some(strings(&["highlight.created"])),
    };
    held("choose fewer events", N::change(db, &feed, &fewer, &[], NOW + 20))?;
    let deliveries = history::<D, N>(db)?;
    let skipped = of(&deliveries, FINISHED_EVENT)?;
    assert_eq!(
        (skipped.state.as_str(), skipped.detail.as_deref()),
        ("skipped", Some("No longer chosen"))
    );
    assert_eq!(skipped.finished_at, Some(NOW + 20));
    assert_eq!(of(&deliveries, HIGHLIGHT_EVENT)?.state, "pending");
    held("prune", N::prune(db))?;
    assert!(held("kept event", N::event_row(db, HIGHLIGHT_EVENT))?.is_some());
    held("delete", N::delete(db, KEEPER, FEED))?;
    refused(
        "deleted deliveries",
        N::deliveries(db, KEEPER, FEED),
        "automation_not_found",
    )?;
    assert!(held("dropped event", N::event_row(db, HIGHLIGHT_EVENT))?.is_none());
    assert!(held("shared event", N::event_row(db, FINISHED_EVENT))?.is_some());
    let quiet = held("quiet", N::own(db, KEEPER, QUIET))?;
    assert!(quiet.paused);
    let resume = Change {
        paused: Some(false),
        label: None,
        events: None,
    };
    held("resume", N::change(db, &quiet, &resume, &[], NOW + 30))?;
    let resumed = only::<D, N>(db, NOW + 30)?;
    assert_eq!(
        (resumed.automation.as_str(), resumed.event.as_str()),
        (QUIET, FINISHED_EVENT)
    );
    Ok(())
}
