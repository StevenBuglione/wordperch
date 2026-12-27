use super::{Columns, Kind, kind};

const fn decision(name: &'static str, table: &'static str, key: &'static [&'static str]) -> Kind {
    Kind {
        removable: true,
        only_withdrawn: true,
        ..kind(name, table, key)
    }
}

pub(super) const KINDS: &[Kind] = &[
    Kind {
        newer: &["updated_at"],
        removable: true,
        ..kind("settings", "reader_preference", &["principal_id", "name"])
    },
    Kind {
        newer: &["revision"],
        removable: true,
        ..kind("Intelligence settings", "ai_preference", &["principal_id"])
    },
    Kind {
        newer: &["revision"],
        removable: true,
        ..kind(
            "books kept from Intelligence",
            "ai_book_policy",
            &["principal_id", "book_id"],
        )
    },
    Kind {
        newer: &["since"],
        removable: true,
        ..kind(
            "AI accounts that may still be open at their provider",
            "reader_ai_unresolved",
            &["principal_id", "provider"],
        )
    },
    Kind {
        newer: &["since"],
        removable: true,
        ..kind(
            "when books were kept from Intelligence",
            "ai_book_hidden",
            &["principal_id", "book_id"],
        )
    },
    Kind {
        newer: &["chosen_at"],
        removable: true,
        ..kind("voices", "voice_choice", &["principal_id"])
    },
    decision(
        "agreements with an AI service",
        "reader_ai_agreement",
        &["principal_id", "provider"],
    ),
    decision(
        "answers about training",
        "reader_ai_answer",
        &["principal_id", "provider"],
    ),
    decision("spending limits", "reader_spend_consent", &["principal_id", "provider"]),
    decision(
        "agreements about reading aloud",
        "speech_consent",
        &["principal_id", "speaker"],
    ),
    decision("agreements about talking", "voice_consent", &["principal_id", "agent"]),
    decision(
        "plugins a reader uses",
        "plugin_reader_choice",
        &["principal_id", "plugin_id"],
    ),
    decision("who may use music", "music_access", &["principal_id", "source"]),
    decision(
        "who may see films",
        "video_access",
        &["principal_id", "source", "section"],
    ),
    decision(
        "who may correct study details",
        "enrichment_curator_grant",
        &["principal_id"],
    ),
    Kind {
        newer: &["updated_at"],
        removable: true,
        ..kind("messages to the admin", "reader_feedback", &["id"])
    },
    Kind {
        removable: true,
        needs_its_book: false,
        ..kind("inbox messages", "reader_inbox_item", &["id"])
    },
    Kind {
        columns: Columns::Except(&["secret", "last_state", "last_at", "last_detail"]),
        newer: &["updated_at"],
        removable: true,
        only_changes: Some(&["label", "paused", "updated_at"]),
        ..kind("automations", "automation", &["id"])
    },
    Kind {
        newer: &["created_at"],
        removable: true,
        ..kind("fonts", "reader_font", &["id"])
    },
];
