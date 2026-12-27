use super::{Columns, Kind, kind, part};

pub(super) const COMPARED: &[Kind] = &[
    Kind {
        newer: &["saved_at", "revision"],
        uncompared: &["section_only"],
        ..kind("places", "reading_checkpoint", &["principal_id", "edition_id"])
    },
    Kind {
        newer: &["saved_at", "revision"],
        requires: &[("recording_id", "audiobook_recording")],
        ..kind("audiobook places", "audiobook_place", &["principal_id", "recording_id"])
    },
    Kind {
        newer: &["revision"],
        ..kind("starts of readings", "reading_start", &["principal_id", "edition_id"])
    },
    Kind {
        newer: &["revision"],
        requires: &[("recording_id", "audiobook_recording")],
        ..kind(
            "starts of recordings",
            "audiobook_start",
            &["principal_id", "recording_id"],
        )
    },
    Kind {
        newer: &["end_utf16"],
        ..kind(
            "coverage",
            "confirmed_reading_range",
            &["principal_id", "edition_id", "href", "start_utf16"],
        )
    },
    Kind {
        newer: &["updated_at", "revision"],
        removable: true,
        ..kind("notes", "reader_note", &["id"])
    },
    Kind {
        requires: &[("note_id", "reader_note")],
        ..kind("note revisions", "reader_note_revision", &["note_id", "revision"])
    },
    Kind {
        removable: true,
        ..kind("drafts", "note_draft", &["id"])
    },
    Kind {
        removable: true,
        ..kind("bookmarks", "reader_bookmark", &["id"])
    },
    Kind {
        newer: &["at"],
        removable: true,
        ..kind("book marks", "reader_book_mark", &["principal_id", "book_id", "mark"])
    },
    Kind {
        newer: &["at"],
        removable: true,
        ..kind("ratings", "reader_book_rating", &["principal_id", "book_id"])
    },
    Kind {
        newer: &["at"],
        removable: true,
        ..kind("original covers", "reader_original_cover", &["principal_id", "book_id"])
    },
    Kind {
        removable: true,
        ..kind(
            "finished books",
            "reader_finish_event",
            &["principal_id", "book_id", "at"],
        )
    },
    Kind {
        newer: &["millis", "words"],
        ..kind(
            "reading time",
            "reader_reading_time",
            &["principal_id", "book_id", "hour"],
        )
    },
    Kind {
        newer: &["revision"],
        removable: true,
        ..kind("reading goals", "reader_reading_goal", &["principal_id"])
    },
    Kind {
        parts: &[part("note_search_fts", "note_id", &["note_id"])],
        ..kind("study notes", "saved_study_note", &["id"])
    },
    Kind {
        requires: &[("note_id", "saved_study_note")],
        ..kind("study note revisions", "study_note_revision", &["note_id", "revision"])
    },
    Kind {
        newer: &["revision"],
        ..kind("study", "reader_study", &["principal_id", "book_id"])
    },
    Kind {
        columns: Columns::Except(&["id"]),
        newer: &["revision"],
        requires: &[("note_id", "reader_note")],
        ..kind("card reviews", "ai_card_review", &["note_id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        ..kind(
            "music choices",
            "reader_music",
            &["principal_id", "book_id", "edition_id", "href"],
        )
    },
    Kind {
        newer: &["updated_at"],
        ..kind("music on or off", "reader_music_book", &["principal_id", "book_id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        requires: &[("recording_id", "audiobook_recording")],
        ..kind(
            "music choices for audiobooks",
            "audiobook_music",
            &["principal_id", "recording_id", "chapter"],
        )
    },
    Kind {
        newer: &["updated_at"],
        requires: &[("recording_id", "audiobook_recording")],
        ..kind(
            "audiobook music on or off",
            "audiobook_music_on",
            &["principal_id", "recording_id"],
        )
    },
];

pub(super) const KINDS: &[Kind] = &[
    Kind {
        removable: true,
        requires: &[("note_id", "reader_note")],
        ..kind("where notes are", "reader_note_place", &["note_id", "edition_id"])
    },
    Kind {
        removable: true,
        ..kind("notes put together", "reader_note_absorbed", &["id"])
    },
    Kind {
        newer: &["decided_at"],
        removable: true,
        ..kind("suggestions for notes", "note_suggestion", &["id"])
    },
    kind(
        "answers to suggestions for notes",
        "note_operation",
        &["principal_id", "operation_id"],
    ),
    Kind {
        removable: true,
        ..kind("days of highlights", "highlight_day", &["principal_id", "day"])
    },
    Kind {
        newer: &["completed_at"],
        removable: true,
        ..kind(
            "finished chapters",
            "reader_chapter_completion",
            &["principal_id", "edition_id", "href"],
        )
    },
    Kind {
        newer: &["opened_at"],
        removable: true,
        ..kind(
            "which copy of a book was open",
            "reader_open_edition",
            &["principal_id", "book_id"],
        )
    },
    Kind {
        newer: &["made_at"],
        removable: true,
        ..kind("recaps", "reader_catch_up", &["principal_id", "edition_id"])
    },
    Kind {
        removable: true,
        ..kind("study details", "enrichment_field_revision", &["id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        requires: &[("note_id", "saved_study_note")],
        ..kind(
            "study notes kept in a folder",
            "vault_sync_file",
            &["principal_id", "note_id"],
        )
    },
    Kind {
        newer: &["resolved"],
        removable: true,
        requires: &[("note_id", "saved_study_note")],
        ..kind("study notes changed in two places", "vault_sync_conflict", &["id"])
    },
];
