use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::reading::checkpoint::{Checkpoint, Reading};

use super::{
    BOOK, DAY, EDITION, FIRST, FIRST_LENGTH, MISSING, NOW, OTHER, PREVIOUS, PRIOR_EDITION, READER, SECOND, held, place,
    refused, some,
};
use crate::position::{Position, RecoveryCode, RecoveryPreview, Saved, TvSave};

const CODE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const WRONG_CODE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn written(href: &str, offset: i32, revision: i32, saved_by: Option<&str>) -> Checkpoint {
    Checkpoint {
        href: href.to_owned(),
        offset,
        revision,
        saved_by: saved_by.map(str::to_owned),
        saved_at: None,
    }
}

pub fn a_saved_place_reads_back_and_replays_for_its_operation<D: Db, R: Position<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    assert_eq!(held("no place yet", R::checkpoint(db, READER, EDITION))?, None);
    let request = place(FIRST, 4, Some(" Den TV "));
    let first = held("save", R::save(db, READER, EDITION, "operation-0000001", 0, &request))?;
    assert_eq!(first, Saved::Saved(written(FIRST, 4, 1, Some("Den TV"))));
    let stored = some("read back", held("read back", R::checkpoint(db, READER, EDITION))?)?;
    assert_eq!((stored.href.as_str(), stored.offset, stored.revision), (FIRST, 4, 1));
    assert_eq!(stored.saved_by.as_deref(), Some("Den TV"));
    let again = held("replay", R::save(db, READER, EDITION, "operation-0000001", 0, &request))?;
    assert_eq!(again, Saved::Saved(written(FIRST, 4, 1, None)));
    let moved = place(FIRST, 8, None);
    assert_eq!(
        held(
            "reuse the operation",
            R::save(db, READER, EDITION, "operation-0000001", 0, &moved)
        )?,
        Saved::Conflict
    );
    let stale = held(
        "save from revision 0",
        R::save(db, READER, EDITION, "operation-0000002", 0, &moved),
    )?;
    assert!(
        matches!(&stale, Saved::Stale(Some(current)) if current.revision == 1 && current.offset == 4),
        "{stale:?}"
    );
    refused(
        "save past the end",
        R::save(db, READER, EDITION, "operation-0000003", 1, &place(FIRST, 999, None)),
        "invalid_anchor",
    )?;
    refused(
        "save in a missing section",
        R::save(db, READER, EDITION, "operation-0000004", 1, &place(MISSING, 0, None)),
        "invalid_anchor",
    )?;
    let second = held(
        "save again",
        R::save(db, READER, EDITION, "operation-0000005", 1, &moved),
    )?;
    assert_eq!(second, Saved::Saved(written(FIRST, 8, 2, None)));
    assert_eq!(held("another reader", R::checkpoint(db, OTHER, EDITION))?, None);
    assert_eq!(held("sections", R::section_hrefs(db, EDITION))?, [FIRST, SECOND]);
    assert_eq!(held("book", R::book_of(db, EDITION))?.as_deref(), Some(BOOK));
    assert_eq!(held("missing book", R::book_of(db, "nowhere"))?, None);
    Ok(())
}

pub fn a_tv_place_yields_to_a_newer_save_and_clamps_its_own<D: Db, R: Position<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let (saved, first) = held(
        "tv save",
        R::save_tv(
            db,
            READER,
            EDITION,
            TvSave {
                href: FIRST,
                offset: 500,
                expected_revision: None,
                saved_by: Some("TV"),
                reading: Reading::default(),
            },
        ),
    )?;
    assert!(saved);
    assert_eq!((first.offset, first.revision), (FIRST_LENGTH, 1));
    assert_eq!(first.saved_by.as_deref(), Some("TV"));
    let (saved, kept) = held(
        "tv save at an old revision",
        R::save_tv(
            db,
            READER,
            EDITION,
            TvSave {
                href: FIRST,
                offset: 3,
                expected_revision: Some(7),
                saved_by: Some("TV"),
                reading: Reading::default(),
            },
        ),
    )?;
    assert!(!saved, "another device saved since");
    assert_eq!((kept.offset, kept.revision), (FIRST_LENGTH, 1));
    let (saved, next) = held(
        "tv save at the current revision",
        R::save_tv(
            db,
            READER,
            EDITION,
            TvSave {
                href: SECOND,
                offset: -5,
                expected_revision: Some(1),
                saved_by: None,
                reading: Reading::default(),
            },
        ),
    )?;
    assert!(saved);
    assert_eq!((next.href.as_str(), next.offset, next.revision), (SECOND, 0, 2));
    refused(
        "tv save in a missing section",
        R::save_tv(
            db,
            READER,
            EDITION,
            TvSave {
                href: MISSING,
                offset: 3,
                expected_revision: None,
                saved_by: None,
                reading: Reading::default(),
            },
        ),
        "book_not_found",
    )?;
    let request = place(SECOND, 4, None);
    let stale = held(
        "save behind the tv",
        R::save(db, READER, EDITION, "operation-0000006", 1, &request),
    )?;
    assert!(matches!(stale, Saved::Stale(Some(_))), "{stale:?}");
    Ok(())
}

pub fn a_recovery_code_carries_a_place_to_a_new_server<D: Db, R: Position<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    refused(
        "a code without a place",
        R::export_recovery(db, PREVIOUS, PRIOR_EDITION, CODE, "recovery-op", NOW),
        "checkpoint_recovery_missing",
    )?;
    let request = place(FIRST, 12, None);
    held(
        "save on the old server",
        R::save(db, PREVIOUS, PRIOR_EDITION, "operation-prior-01", 0, &request),
    )?;
    let code = held(
        "export",
        R::export_recovery(db, PREVIOUS, PRIOR_EDITION, CODE, "recovery-op", NOW),
    )?;
    assert_eq!(
        code,
        RecoveryCode {
            code: CODE.to_owned(),
            expires_at: NOW + 30 * DAY,
        }
    );
    refused(
        "preview with a wrong code",
        R::preview_recovery(db, READER, EDITION, WRONG_CODE, NOW),
        "checkpoint_recovery_invalid",
    )?;
    refused(
        "preview once the code ran out",
        R::preview_recovery(db, READER, EDITION, CODE, NOW + 30 * DAY),
        "checkpoint_recovery_invalid",
    )?;
    let preview = held("preview", R::preview_recovery(db, READER, EDITION, CODE, NOW))?;
    assert_eq!(
        preview,
        RecoveryPreview {
            source_generation: 1,
            href: FIRST.to_owned(),
            offset: 12,
        }
    );
    held(
        "another reader's own place",
        R::save(db, OTHER, EDITION, "operation-other-01", 0, &place(SECOND, 4, None)),
    )?;
    refused(
        "preview over a place already here",
        R::preview_recovery(db, OTHER, EDITION, CODE, NOW),
        "checkpoint_recovery_conflict",
    )?;
    let restored = held("restore", R::restore_recovery(db, READER, EDITION, CODE, NOW))?;
    assert_eq!(
        (restored.href.as_str(), restored.offset, restored.revision),
        (FIRST, 12, 1)
    );
    let again = held("restore again", R::restore_recovery(db, READER, EDITION, CODE, NOW + 1))?;
    assert_eq!((again.href.as_str(), again.offset, again.revision), (FIRST, 12, 1));
    refused(
        "restore as another reader",
        R::restore_recovery(db, OTHER, EDITION, CODE, NOW),
        "checkpoint_recovery_invalid",
    )?;
    let stored = some(
        "restored place",
        held("restored place", R::checkpoint(db, READER, EDITION))?,
    )?;
    assert_eq!((stored.href.as_str(), stored.offset), (FIRST, 12));
    Ok(())
}
