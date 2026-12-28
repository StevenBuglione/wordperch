use super::{Kind, kind, part};

pub(super) const KINDS: &[Kind] = &[
    Kind {
        newer: &["updated_at"],
        removable: true,
        parts: &[part("ai_project_book", "project_id", &["project_id", "book_id"])],
        ..kind("projects", "ai_project", &["id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("project_id", "ai_project")],
        parts: &[part("ai_chat_book", "thread_id", &["thread_id", "book_id"])],
        ..kind("chats", "ai_thread", &["id"])
    },
    Kind {
        removable: true,
        requires: &[("thread_id", "ai_thread")],
        ..kind("chat messages", "ai_message", &["id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        parts: &[part("ai_memory_source", "memory_id", &["memory_id", "message_id"])],
        ..kind("what chats remember", "ai_memory", &["id"])
    },
    Kind {
        removable: true,
        needs_its_book: false,
        requires: &[("edition_id", "reading_edition")],
        ..kind("places in chats", "ai_place", &["subject", "subject_id", "edition_id"])
    },
    Kind {
        newer: &["finished_at"],
        removable: true,
        needs_its_book: false,
        ..kind("Intelligence activity", "ai_task", &["id"])
    },
    Kind {
        newer: &["finished_at"],
        removable: true,
        ..kind("Intelligence use", "ai_operation", &["principal_id", "id"])
    },
    Kind {
        newer: &["last_at", "characters"],
        removable: true,
        ..kind("receipts for reading aloud", "speech_receipt", &["principal_id", "id"])
    },
    Kind {
        removable: true,
        ..kind("spoken questions", "assistant_turn", &["id"])
    },
    Kind {
        removable: true,
        needs_its_book: false,
        ..kind("questions about a book", "ask_history", &["id"])
    },
];
