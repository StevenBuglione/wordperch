use super::{Fact, Sql};

pub(crate) const FACTS: &[Fact] = &[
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
        name: "the places chats depend on",
        since: 104,
        sql: Sql::Same("SELECT * FROM ai_place ORDER BY subject, subject_id, edition_id"),
    },
];
