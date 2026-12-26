use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::Common;
use crate::grants::Grants;
use crate::jobs::Jobs;
use crate::metadata::{Metadata, Update, Zoned};
use crate::notes::{Change, Notes};
use crate::search::Search;

const READER: &str = "reader";
const OTHER: &str = "other";
const INACTIVE: &str = "inactive";
const SOURCE: &str = "source";
const EDITION: &str = "edition";
const HREF: &str = "c1.xhtml";
const ANSWERED: &str = "answered";
const BEYOND_REACH: &str = "beyond-reach";
const QUEUED: &str = "queued";
const RUNNING: &str = "running";
const PROFILE: &str = "local";
const BATCH: &str = "batch";
const SCHEDULE: &str = "schedule";
const ETAG: &str = "etag";
const QUEUED_METADATA: &str = "metadata-queued";
const FAILED_METADATA: &str = "metadata-failed";
const NOW: i64 = 1_000;

const FIRST_OPERATION: &str = "00000000-0000-4000-8000-000000000001";
const SECOND_OPERATION: &str = "00000000-0000-4000-8000-000000000002";
const THIRD_OPERATION: &str = "00000000-0000-4000-8000-000000000003";

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn refused<T: Debug, E: Debug>(step: &str, result: Result<T, E>, code: &str) -> Result<(), String> {
    match result {
        Ok(value) => Err(format!("{step} was accepted: {value:?}")),
        Err(error) => {
            assert!(format!("{error:?}").contains(code), "{step}: {error:?}");
            Ok(())
        }
    }
}

fn done<T>(step: &str, zoned: Zoned<T>) -> Result<T, String> {
    match zoned {
        Zoned::Done(value) => Ok(value),
        Zoned::Unreadable(message) => Err(format!("{step}: {message}")),
    }
}

const NOTHING: [String; 0] = [];

fn found<D: Db, S: Search<D>, R: crate::reading::Reading<D>>(
    db: &D::Conn,
    principal: &str,
    query: &str,
) -> Result<Vec<String>, String>
where
    D::Failure: Debug,
{
    Ok(held("search", S::search_notes::<R>(db, principal, query, None))?
        .into_iter()
        .map(|hit| hit.note_id)
        .collect())
}

fn reflect(revision: i32, operation: &str, reflection: &str) -> Change {
    Change {
        revision,
        operation_id: operation.to_owned(),
        reflection: Some(reflection.to_owned()),
        restore_revision: None,
    }
}

pub fn a_saved_note_reads_back_and_starts_its_history<D: Db, S: Notes<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let saved = held("save", S::save(db, READER, EDITION, ANSWERED, NOW))?;
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.href, HREF);
    assert_eq!(saved.reflection, "");
    assert!(saved.question.contains("lantern"));
    let again = held("save again", S::save(db, READER, EDITION, ANSWERED, NOW + 1))?;
    assert_eq!(again.id, saved.id);
    let read = held("read", S::read(db, READER, EDITION, &saved.id))?;
    assert_eq!(read.question, saved.question);
    let listed = held("list", S::list(db, READER, EDITION))?;
    assert_eq!(
        listed.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        [saved.id.as_str()]
    );
    let history = held("history", S::history(db, READER, EDITION, &saved.id))?;
    assert_eq!(history.iter().map(|r| r.revision).collect::<Vec<_>>(), [1]);
    assert!(S::markdown(&saved).contains(&saved.question));
    refused(
        "read as another reader",
        S::read(db, OTHER, EDITION, &saved.id),
        "study_note_not_found",
    )?;
    refused(
        "save an unanswered job",
        S::save(db, READER, EDITION, QUEUED, NOW),
        "study_note_needs_result",
    )?;
    Ok(())
}

pub fn an_edit_at_a_stale_revision_is_refused<D: Db, S: Notes<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let saved = held("save", S::save(db, READER, EDITION, ANSWERED, NOW))?;
    let first = reflect(1, FIRST_OPERATION, "  The light is a promise.  ");
    let edited = held("edit", S::change(db, READER, EDITION, &saved.id, &first, NOW + 1))?;
    assert_eq!(edited.revision, 2);
    assert_eq!(edited.reflection, "The light is a promise.");
    refused(
        "edit at the stale revision",
        S::change(
            db,
            READER,
            EDITION,
            &saved.id,
            &reflect(1, SECOND_OPERATION, "Too late."),
            NOW + 2,
        ),
        "study_note_changed",
    )?;
    let replayed = held("replay", S::change(db, READER, EDITION, &saved.id, &first, NOW + 3))?;
    assert_eq!(replayed.revision, 2);
    refused(
        "reuse an operation",
        S::change(
            db,
            READER,
            EDITION,
            &saved.id,
            &reflect(2, FIRST_OPERATION, "Different."),
            NOW + 4,
        ),
        "operation_reused",
    )?;
    let restore = Change {
        revision: 2,
        operation_id: THIRD_OPERATION.to_owned(),
        reflection: None,
        restore_revision: Some(1),
    };
    let restored = held("restore", S::change(db, READER, EDITION, &saved.id, &restore, NOW + 5))?;
    assert_eq!(restored.revision, 3);
    assert_eq!(restored.reflection, "");
    let history = held("history", S::history(db, READER, EDITION, &saved.id))?;
    assert_eq!(history.iter().map(|r| r.revision).collect::<Vec<_>>(), [3, 2, 1]);
    assert_eq!(history.first().and_then(|r| r.restored_from), Some(1));
    Ok(())
}

pub fn a_search_finds_only_the_readers_reached_notes<D: Db, S: Notes<D> + Search<D>, R: crate::reading::Reading<D>>(
    db: &D::Conn,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let reached = held("save", S::save(db, READER, EDITION, ANSWERED, NOW))?;
    held("save beyond reach", S::save(db, READER, EDITION, BEYOND_REACH, NOW))?;
    assert_eq!(
        found::<D, S, R>(db, READER, "lantern")?,
        std::slice::from_ref(&reached.id)
    );
    assert_eq!(found::<D, S, R>(db, READER, "harbour")?, NOTHING);
    assert_eq!(found::<D, S, R>(db, OTHER, "lantern")?, NOTHING);
    assert_eq!(found::<D, S, R>(db, READER, "a")?, NOTHING);
    let edit = reflect(1, FIRST_OPERATION, "Embers remember.");
    held("edit", S::change(db, READER, EDITION, &reached.id, &edit, NOW + 1))?;
    for (editions, total) in [
        (vec![EDITION.to_owned()], 1),
        (vec!["another".to_owned()], 0),
        (Vec::new(), 0),
    ] {
        let within = held(
            "search within some editions",
            S::search_notes::<R>(db, READER, "embers", Some(&editions)),
        )?;
        assert_eq!(within.len(), total, "{editions:?}");
    }
    let found = held(
        "search the reflection",
        S::search_notes::<R>(db, READER, "embers", None),
    )?;
    assert_eq!(found.iter().map(|h| h.revision).collect::<Vec<_>>(), [2]);
    Ok(())
}

pub fn a_curator_grant_appears_among_the_curators<D: Db, S: Grants<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let names = |list: &[crate::grants::Curator]| list.iter().map(|c| (c.id.clone(), c.curator)).collect::<Vec<_>>();
    let before = held("curators", S::curators(db, SOURCE))?;
    assert_eq!(names(&before), [(READER.to_owned(), false), (OTHER.to_owned(), false)]);
    let granted = held("grant", S::set_curator(db, SOURCE, OTHER, true, NOW))?;
    assert!(granted.curator);
    assert_eq!(granted.name, "Bo");
    let after = held("curators after the grant", S::curators(db, SOURCE))?;
    assert_eq!(names(&after), [(READER.to_owned(), false), (OTHER.to_owned(), true)]);
    held("revoke", S::set_curator(db, SOURCE, OTHER, false, NOW + 1))?;
    let revoked = held("curators after the revoke", S::curators(db, SOURCE))?;
    assert_eq!(names(&revoked), names(&before));
    refused(
        "grant an inactive reader",
        S::set_curator(db, SOURCE, INACTIVE, true, NOW),
        "provider_reader_not_found",
    )?;
    assert!(held("curators elsewhere", S::curators(db, "elsewhere"))?.is_empty());
    Ok(())
}

pub fn a_provider_grant_lets_only_its_reader_use_the_profile<D: Db, S: Grants<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    assert!(held("use", S::can_use(db, READER, PROFILE, false))?);
    assert!(!held("schedule", S::can_use(db, READER, PROFILE, true))?);
    assert!(!held("use as another reader", S::can_use(db, OTHER, PROFILE, false))?);
    assert!(!held("use another profile", S::can_use(db, READER, "remote", false))?);
    Ok(())
}

pub fn a_study_job_ends_by_cancel_or_sweep<D: Db, S: Jobs<D> + Common<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let queued = held("job", S::job(db, READER, EDITION, QUEUED, NOW))?;
    assert_eq!(queued.state, "queued");
    assert!(queued.result.is_none());
    let cancelled = held("cancel", S::cancel(db, READER, EDITION, QUEUED, NOW))?;
    assert_eq!(cancelled.state, "cancelled");
    assert_eq!(
        held("job again", S::job(db, READER, EDITION, QUEUED, NOW))?.state,
        "cancelled"
    );
    let answered = held("cancel an answer", S::cancel(db, READER, EDITION, ANSWERED, NOW))?;
    assert_eq!(answered.state, "succeeded");
    assert!(answered.result.is_some());
    refused(
        "job as another reader",
        S::job(db, OTHER, EDITION, QUEUED, NOW),
        "study_job_not_found",
    )?;
    let latest = held("latest", S::latest(db, READER, EDITION, HREF, NOW))?;
    assert_eq!(latest.map(|s| s.id).as_deref(), Some(RUNNING));
    held("sweep", S::sweep(db, NOW))?;
    let swept = held("swept job", S::job(db, READER, EDITION, RUNNING, NOW))?;
    assert_eq!(swept.state, "failed");
    assert_eq!(swept.reason.as_deref(), Some("provider_outcome_unknown"));
    Ok(())
}

pub fn a_scheduled_metadata_batch_is_listed<D: Db, S: Metadata<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let batches = held("batches", S::batches(db, READER))?.batches;
    assert_eq!(batches.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), [BATCH]);
    let batch = held("batch", S::batch(db, READER, BATCH))?;
    assert_eq!(batch.schedule_id.as_deref(), Some(SCHEDULE));
    assert_eq!((batch.pending, batch.failed, batch.jobs.len()), (1, 1, 2));
    assert!(
        held("batches of another reader", S::batches(db, OTHER))?
            .batches
            .is_empty()
    );
    refused(
        "batch as another reader",
        S::batch(db, OTHER, BATCH),
        "metadata_batch_not_found",
    )?;
    let schedules = done("schedules", held("schedules", S::schedules(db, READER))?)?;
    assert_eq!(schedules.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [SCHEDULE]);
    let schedule = done("schedule", held("schedule", S::schedule(db, READER, SCHEDULE))?)?;
    assert_eq!(
        schedule.items.iter().map(|i| i.series_id.as_str()).collect::<Vec<_>>(),
        ["series"]
    );
    assert!(schedule.next_run_local.is_some());
    assert_eq!(held("owner", S::job_owner(db, QUEUED_METADATA))?, READER);
    let admin = held("admin jobs", S::admin_jobs(db))?;
    assert_eq!((admin.queued, admin.running, admin.failed), (1, 0, 1));
    assert_eq!(admin.jobs.len(), 2);
    Ok(())
}

pub fn pausing_a_schedule_cancels_its_queued_jobs<D: Db, S: Metadata<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let pause = |etag: &str| Update {
        etag: etag.to_owned(),
        paused: Some(true),
        local_time: None,
        day_of_week: None,
        zone_id: None,
    };
    refused(
        "pause at a stale etag",
        S::update(db, READER, SCHEDULE, &pause("stale"), NOW),
        "schedule_changed",
    )?;
    let paused = done(
        "pause",
        held("pause", S::update(db, READER, SCHEDULE, &pause(ETAG), NOW))?,
    )?;
    assert!(paused.paused);
    assert_ne!(paused.etag, ETAG);
    assert_eq!(
        held("queued job", S::job(db, READER, QUEUED_METADATA))?.state,
        "cancelled"
    );
    assert_eq!(held("failed job", S::job(db, READER, FAILED_METADATA))?.state, "failed");
    let resume = Update {
        paused: Some(false),
        ..pause(&paused.etag)
    };
    refused(
        "resume without a schedule grant",
        S::update(db, READER, SCHEDULE, &resume, NOW + 1),
        "study_schedule_grant_required",
    )?;
    refused(
        "retry in a paused schedule",
        S::retry(db, READER, FAILED_METADATA, NOW + 1),
        "study_schedule_grant_required",
    )?;
    let cancelled = held("cancel a finished job", S::cancel(db, READER, FAILED_METADATA, NOW + 2))?;
    assert_eq!(cancelled.state, "failed");
    Ok(())
}

#[macro_export]
macro_rules! study_contract {
    ($db:ty, $study:ty, $reading:ty, $fresh:expr) => {
        #[test]
        fn a_saved_note_reads_back_and_starts_its_history() {
            let db = $fresh;
            $crate::contract::a_saved_note_reads_back_and_starts_its_history::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn an_edit_at_a_stale_revision_is_refused() {
            let db = $fresh;
            $crate::contract::an_edit_at_a_stale_revision_is_refused::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn a_search_finds_only_the_readers_reached_notes() {
            let db = $fresh;
            $crate::contract::a_search_finds_only_the_readers_reached_notes::<$db, $study, $reading>(&db).unwrap();
        }

        #[test]
        fn a_curator_grant_appears_among_the_curators() {
            let db = $fresh;
            $crate::contract::a_curator_grant_appears_among_the_curators::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn a_provider_grant_lets_only_its_reader_use_the_profile() {
            let db = $fresh;
            $crate::contract::a_provider_grant_lets_only_its_reader_use_the_profile::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn a_study_job_ends_by_cancel_or_sweep() {
            let db = $fresh;
            $crate::contract::a_study_job_ends_by_cancel_or_sweep::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn a_scheduled_metadata_batch_is_listed() {
            let db = $fresh;
            $crate::contract::a_scheduled_metadata_batch_is_listed::<$db, $study>(&db).unwrap();
        }

        #[test]
        fn pausing_a_schedule_cancels_its_queued_jobs() {
            let db = $fresh;
            $crate::contract::pausing_a_schedule_cancels_its_queued_jobs::<$db, $study>(&db).unwrap();
        }
    };
}
