use super::{Fact, Sql};

pub(crate) const PLUGIN_FACTS: &[Fact] = &[
    Fact {
        name: "the version Go back returns to",
        since: 97,
        sql: Sql::Same("SELECT * FROM plugin_previous ORDER BY plugin_id"),
    },
    Fact {
        name: "versions the owner turned down",
        since: 97,
        sql: Sql::Same("SELECT * FROM plugin_version_choice ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "recent plugin updates",
        since: 97,
        sql: Sql::Same("SELECT * FROM plugin_change ORDER BY id"),
    },
    Fact {
        name: "AI installs under way",
        since: 97,
        sql: Sql::Same("SELECT * FROM plugin_setup ORDER BY plugin_id"),
    },
    Fact {
        name: "block lists already seen",
        since: 98,
        sql: Sql::Same("SELECT * FROM plugin_block_list ORDER BY source"),
    },
    Fact {
        name: "the newest signed plugin lists",
        since: 120,
        sql: Sql::Same("SELECT * FROM plugin_signed_list ORDER BY kind, source"),
    },
    Fact {
        name: "what a reader agreed to before connecting an AI program",
        since: 103,
        sql: Sql::Same("SELECT * FROM reader_ai_agreement ORDER BY principal_id, provider"),
    },
    Fact {
        name: "the owner's music folders",
        since: 110,
        sql: Sql::Same("SELECT * FROM music_folder ORDER BY id"),
    },
    Fact {
        name: "who may listen to which music",
        since: 110,
        sql: Sql::Same("SELECT * FROM music_access ORDER BY principal_id, source"),
    },
    Fact {
        name: "the music a reader chose for a book and its chapters",
        since: 110,
        sql: Sql::Same("SELECT * FROM reader_music ORDER BY 1, 2, 3, 4"),
    },
    Fact {
        name: "the books with music switched on",
        since: 110,
        sql: Sql::Same("SELECT * FROM reader_music_book ORDER BY 1, 2"),
    },
];
