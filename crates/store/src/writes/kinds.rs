pub(super) struct Kind {
    pub(super) name: &'static str,
    pub(super) table: &'static str,
    pub(super) key: &'static [&'static str],
    pub(super) columns: &'static [&'static str],
    pub(super) newer: &'static [&'static str],
    pub(super) removable: bool,
    pub(super) requires: &'static [(&'static str, &'static str)],
}

impl Kind {
    pub(super) fn requires(&self) -> impl Iterator<Item = &(&'static str, &'static str)> {
        const ALWAYS: [(&str, &str); 3] = [
            ("principal_id", "library_reader"),
            ("book_id", "library_series"),
            ("edition_id", "reading_edition"),
        ];
        ALWAYS.iter().chain(self.requires)
    }
}

const fn kind(name: &'static str, table: &'static str, key: &'static [&'static str]) -> Kind {
    Kind {
        name,
        table,
        key,
        columns: &[],
        newer: &[],
        removable: false,
        requires: &[],
    }
}

pub(super) const KINDS: [Kind; 21] = [
    Kind {
        columns: &["href", "utf16_offset", "revision", "saved_at", "saved_by"],
        newer: &["saved_at", "revision"],
        ..kind("places", "reading_checkpoint", &["principal_id", "edition_id"])
    },
    Kind {
        columns: &["part", "at_ms", "revision", "saved_at", "saved_by"],
        newer: &["saved_at", "revision"],
        requires: &[("recording_id", "audiobook_recording")],
        ..kind("audiobook places", "audiobook_place", &["principal_id", "recording_id"])
    },
    Kind {
        columns: &["end_utf16"],
        newer: &["end_utf16"],
        ..kind(
            "coverage",
            "confirmed_reading_range",
            &["principal_id", "edition_id", "href", "start_utf16"],
        )
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "created_at",
            "updated_at",
            "placement",
            "revision",
            "author",
        ],
        newer: &["updated_at", "revision"],
        removable: true,
        ..kind("notes", "reader_note", &["id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "reason",
            "absorbed",
            "created_at",
        ],
        requires: &[("note_id", "reader_note")],
        ..kind("note revisions", "reader_note_revision", &["note_id", "revision"])
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "from_device",
            "created_at",
        ],
        removable: true,
        ..kind("drafts", "note_draft", &["id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "utf16_offset",
            "excerpt",
            "chapter",
            "created_at",
        ],
        removable: true,
        ..kind("bookmarks", "reader_bookmark", &["id"])
    },
    Kind {
        columns: &["at"],
        newer: &["at"],
        removable: true,
        ..kind("book marks", "reader_book_mark", &["principal_id", "book_id", "mark"])
    },
    Kind {
        columns: &["rating", "at"],
        newer: &["at"],
        removable: true,
        ..kind("ratings", "reader_book_rating", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["at"],
        newer: &["at"],
        removable: true,
        ..kind("original covers", "reader_original_cover", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["source"],
        removable: true,
        ..kind(
            "finished books",
            "reader_finish_event",
            &["principal_id", "book_id", "at"],
        )
    },
    Kind {
        columns: &["millis", "words"],
        newer: &["millis", "words"],
        ..kind(
            "reading time",
            "reader_reading_time",
            &["principal_id", "book_id", "hour"],
        )
    },
    Kind {
        columns: &["books_per_year", "minutes_per_day", "revision", "updated_at"],
        newer: &["revision"],
        removable: true,
        ..kind("reading goals", "reader_reading_goal", &["principal_id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "edition_id",
            "href",
            "source_job",
            "content",
            "created_at",
            "original_reflection",
        ],
        ..kind("study notes", "saved_study_note", &["id"])
    },
    Kind {
        columns: &["reflection", "operation", "request", "created_at", "undone_from"],
        requires: &[("note_id", "saved_study_note")],
        ..kind("study note revisions", "study_note_revision", &["note_id", "revision"])
    },
    Kind {
        columns: &["edition_id", "revision", "state"],
        newer: &["revision"],
        ..kind("study", "reader_study", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["principal_id", "note_revision", "revision", "streak", "due_at"],
        newer: &["revision"],
        requires: &[("note_id", "reader_note")],
        ..kind("card reviews", "ai_card_review", &["note_id"])
    },
    Kind {
        columns: &["kind", "source", "item", "title", "updated_at"],
        newer: &["updated_at"],
        removable: true,
        ..kind(
            "music choices",
            "reader_music",
            &["principal_id", "book_id", "edition_id", "href"],
        )
    },
    Kind {
        columns: &["switched_on", "updated_at"],
        newer: &["updated_at"],
        ..kind("music on or off", "reader_music_book", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["kind", "source", "item", "title", "updated_at"],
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
        columns: &["switched_on", "updated_at"],
        newer: &["updated_at"],
        requires: &[("recording_id", "audiobook_recording")],
        ..kind(
            "audiobook music on or off",
            "audiobook_music_on",
            &["principal_id", "recording_id"],
        )
    },
];

pub(super) fn thing(table: &str) -> &'static str {
    match table {
        "library_reader" => "reader",
        "library_series" => "book",
        "reading_edition" => "edition",
        "reader_note" => "note",
        "audiobook_recording" => "audiobook",
        _ => "study note",
    }
}
