use super::{Fact, Sql};

pub(crate) const EDITION_FACTS: &[Fact] = &[
    Fact {
        name: "places of notes in other editions",
        since: 100,
        sql: Sql::Same("SELECT * FROM reader_note_place ORDER BY 1, 2"),
    },
    Fact {
        name: "editions opened last",
        since: 100,
        sql: Sql::Same("SELECT * FROM reader_open_edition ORDER BY 1, 2"),
    },
    Fact {
        name: "places matched by section",
        since: 100,
        sql: Sql::Same("SELECT principal_id, edition_id, section_only FROM reading_checkpoint ORDER BY 1, 2"),
    },
];
