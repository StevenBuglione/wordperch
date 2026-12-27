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
        name: "what a reader agreed to before connecting an AI program",
        since: 103,
        sql: Sql::Same("SELECT * FROM reader_ai_agreement ORDER BY principal_id, provider"),
    },
    Fact {
        name: "AI access a reader still has to end",
        since: super::AI_ACCESS_LEFT_OPEN,
        sql: Sql::Same("SELECT * FROM reader_ai_unresolved ORDER BY principal_id, provider"),
    },
    Fact {
        name: "the owner's music folders",
        since: 110,
        sql: Sql::Same("SELECT * FROM music_folder ORDER BY id"),
    },
    Fact {
        name: "who may listen to which music",
        since: 110,
        sql: Sql::Changed {
            at: 124,
            before: "SELECT principal_id, replace(source, 'server', 'wordperch-music-files'), given_at FROM music_access ORDER BY 1, 2",
            after: "SELECT principal_id, source, given_at FROM music_access ORDER BY 1, 2",
        },
    },
    Fact {
        name: "the music a reader chose for a book and its chapters",
        since: 110,
        sql: Sql::Changed {
            at: 124,
            before: "SELECT principal_id, book_id, edition_id, href, kind, replace(source, 'server', 'wordperch-music-files'), item, title, updated_at FROM reader_music ORDER BY 1, 2, 3, 4",
            after: "SELECT principal_id, book_id, edition_id, href, kind, source, item, title, updated_at FROM reader_music ORDER BY 1, 2, 3, 4",
        },
    },
    Fact {
        name: "the books with music switched on",
        since: 110,
        sql: Sql::Same("SELECT * FROM reader_music_book ORDER BY 1, 2"),
    },
    Fact {
        name: "the folders the owner lets a plugin read",
        since: 124,
        sql: Sql::Same("SELECT * FROM plugin_folder ORDER BY id"),
    },
    Fact {
        name: "plugin packages in OCI registries",
        since: 89,
        sql: Sql::Same("SELECT plugin_id, manifest_digest FROM plugin_registry_install ORDER BY 1"),
    },
    Fact {
        name: "reviewed plugins and the developer setting",
        since: 90,
        sql: Sql::Same(
            "SELECT id, reviewed_sha256, (SELECT value FROM server_setting WHERE name='plugins.developer') FROM plugin_installation ORDER BY 1",
        ),
    },
];
