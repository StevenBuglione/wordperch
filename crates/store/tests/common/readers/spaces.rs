use super::{Fact, Sql};

pub(crate) const FACTS: &[Fact] = &[
    Fact {
        name: "which agent added a note",
        since: 115,
        sql: Sql::Same("SELECT id, author FROM reader_note ORDER BY id"),
    },
    Fact {
        name: "books kept private from AI, and since when",
        since: 109,
        sql: Sql::Same("SELECT principal_id, book_id, since > 0 FROM ai_book_hidden ORDER BY 1, 2"),
    },
    Fact {
        name: "what a book's chats settled",
        since: 104,
        sql: Sql::Same("SELECT * FROM ai_memory ORDER BY id"),
    },
    Fact {
        name: "where a chat's item came from",
        since: 104,
        sql: Sql::Same("SELECT * FROM ai_memory_source ORDER BY memory_id, message_id"),
    },
    Fact {
        name: "what a reader forgot",
        since: 104,
        sql: Sql::Same("SELECT * FROM ai_forgotten ORDER BY principal_id, subject, subject_id"),
    },
    Fact {
        name: "the places chats depend on",
        since: 104,
        sql: Sql::Same("SELECT * FROM ai_place ORDER BY subject, subject_id, edition_id"),
    },
];
