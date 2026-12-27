use super::{Columns, Kind, OF_A_SOURCE, OutOfSight, kind, part};

const LINKED_OR_WATCHED: &str = "id IN (WITH RECURSIVE wanted(work) AS (
    SELECT k.work FROM screen_links k WHERE k.decided_by IS NOT NULL OR k.said_by='admin'
    UNION SELECT p.work FROM watch_places p
    UNION SELECT h.work FROM watch_history h
    UNION SELECT o.work FROM watch_off_tv o
    UNION SELECT s.parent FROM screen_works s JOIN wanted ON s.id=wanted.work WHERE s.parent IS NOT NULL)
    SELECT work FROM wanted)";

const BY_A_PERSON: &str = "step IN (SELECT t.id FROM tidy_step t WHERE t.itself=0)";

pub(super) const KINDS: &[Kind] = &[
    Kind {
        newer: &["corrected_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("recording_id", "audiobook_recording")],
        ..kind(
            "corrected audiobook chapters",
            "audiobook_chapter_correction",
            &["recording_id", "step"],
        )
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        ..kind("shelves", "reader_shelf", &["id"])
    },
    Kind {
        newer: &["added_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("shelf_id", "reader_shelf")],
        ..kind("books on shelves", "reader_shelf_book", &["shelf_id", "book_id"])
    },
    Kind {
        newer: &["ended_at", "due_at"],
        removable: true,
        needs_its_book: false,
        only_changes: Some(&["ended_at", "ended_reason"]),
        ..kind("loans", "book_loan", &["id"])
    },
    Kind {
        newer: &["changed_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("reader_id", "library_reader")],
        ..kind("added books", "added_book", &["id"])
    },
    Kind {
        newer: &["chosen_at"],
        removable: true,
        requires: &[("copy_id", "library_copy")],
        ..kind("own covers", "own_cover", &["copy_id"])
    },
    Kind {
        newer: &["edited_at"],
        removable: true,
        requires: &[("copy_id", "library_copy")],
        ..kind("own book details", "own_detail", &["copy_id", "field"])
    },
    Kind {
        newer: &["edited_at"],
        removable: true,
        ..kind("edited book details", "book_edit", &["connection_id", "book", "field"])
    },
    Kind {
        columns: Columns::Only(&["correction"]),
        requires: &[("id", "folder_entry")],
        only: "correction IS NOT NULL OR id IN (SELECT f.id FROM snap.folder_entry f)",
        ..kind("corrected book details", "folder_entry", &["id"])
    },
    Kind {
        newer: &["asked_at"],
        only: "chosen=1",
        requires: &[OF_A_SOURCE],
        ..kind(
            "chosen book details",
            "book_answer",
            &["connection_id", "book", "source"],
        )
    },
    Kind {
        newer: &["asked"],
        only: "asked=1 OR state='left'",
        ..kind(
            "answers about which book it is",
            "book_lookup",
            &["connection_id", "book"],
        )
    },
    Kind {
        only: "version IN (SELECT d.version FROM person_detail d WHERE d.origin='admin')",
        ..kind("portraits of authors", "person_portrait", &["version"])
    },
    Kind {
        newer: &["checked_at"],
        removable: true,
        only: "origin='admin'",
        out_of_sight: Some(OutOfSight::Unless("outcome", "value")),
        ..kind(
            "edited details of authors",
            "person_detail",
            &["connection_id", "person_id", "field", "origin"],
        )
    },
    Kind {
        newer: &["decided_at"],
        removable: true,
        requires: &[("work_a", "library_series"), ("work_b", "library_series")],
        ..kind(
            "answers about copies of a book",
            "work_link_decision",
            &["work_a", "work_b"],
        )
    },
    Kind {
        removable: true,
        requires: &[("copy_id", "library_copy")],
        ..kind("books kept apart", "copy_apart", &["copy_id", "about", "target"])
    },
    Kind {
        newer: &["answered_at", "undone_at", "fitted_at"],
        removable: true,
        requires: &[("copy_id", "library_copy")],
        only: "undone_at IS NOT NULL OR answered_at IS NOT NULL",
        ..kind("where books belong", "copy_fit", &["copy_id"])
    },
    Kind {
        newer: &["at"],
        removable: true,
        only: "itself=0",
        ..kind("tidied authors and series", "tidy_step", &["id"])
    },
    Kind {
        removable: true,
        only: BY_A_PERSON,
        ..kind(
            "authors and series put together",
            "tidy_joined",
            &["about", "connection_id", "upstream_id"],
        )
    },
    Kind {
        removable: true,
        only: BY_A_PERSON,
        ..kind(
            "authors and series kept apart",
            "tidy_apart",
            &["about", "one_connection", "one_id", "other_connection", "other_id"],
        )
    },
    Kind {
        only: LINKED_OR_WATCHED,
        follows: &["filed"],
        requires: &[("parent", "screen_works")],
        parts: &[part("screen_identifiers", "work", &["work", "kind", "value"])],
        ..kind("films linked to books or watched", "screen_works", &["id"])
    },
    Kind {
        newer: &["changed_at"],
        removable: true,
        requires: &[("work", "screen_works")],
        ..kind("places in films", "watch_places", &["principal_id", "work"])
    },
    Kind {
        newer: &["ended_at"],
        removable: true,
        requires: &[("work", "screen_works")],
        ..kind("films watched", "watch_history", &["id"])
    },
    Kind {
        removable: true,
        requires: &[("work", "screen_works")],
        ..kind(
            "films kept off shared screens",
            "watch_off_tv",
            &["principal_id", "work"],
        )
    },
    Kind {
        newer: &["decided_at"],
        removable: true,
        only: "decided_by IS NOT NULL OR said_by='admin'",
        requires: &[("work", "screen_works"), ("book_work", "library_series")],
        ..kind("links between books and films", "screen_links", &["id"])
    },
    kind("the home page", "home_setting", &["id"]),
    Kind {
        newer: &["created_at"],
        removable: true,
        ..kind("dates on the home page", "home_date", &["id"])
    },
];
