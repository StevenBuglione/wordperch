use super::{Fact, Sql};

pub(crate) const FACTS: &[Fact] = &[
    Fact {
        name: "what a kept message is about",
        since: super::NEWS_IN_EVERY_LANGUAGE,
        sql: Sql::Same("SELECT id, facts FROM reader_inbox_item ORDER BY id"),
    },
    Fact {
        name: "the language a device gets its notifications in",
        since: super::NEWS_IN_EVERY_LANGUAGE,
        sql: Sql::Same("SELECT device_id, language FROM push_device ORDER BY device_id"),
    },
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
        sql: Sql::Changed {
            at: super::PROJECTS,
            before: "SELECT * FROM ai_place ORDER BY subject, subject_id, edition_id",
            after: "SELECT subject, subject_id, edition_id, section, utf16_offset, own FROM ai_place ORDER BY subject, subject_id, edition_id",
        },
    },
    Fact {
        name: "the book each of those places is in",
        since: super::PROJECTS,
        sql: Sql::Same("SELECT subject, subject_id, edition_id, book_id FROM ai_place ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "projects",
        since: super::PROJECTS,
        sql: Sql::Same("SELECT * FROM ai_project ORDER BY id"),
    },
    Fact {
        name: "the books of a project",
        since: super::PROJECTS,
        sql: Sql::Same("SELECT * FROM ai_project_book ORDER BY project_id, position"),
    },
    Fact {
        name: "the chats of a project",
        since: super::PROJECTS,
        sql: Sql::Same("SELECT id, project_id FROM ai_thread WHERE project_id IS NOT NULL ORDER BY id"),
    },
    Fact {
        name: "the books a chat in a project could draw on",
        since: super::PROJECTS,
        sql: Sql::Same("SELECT * FROM ai_chat_book ORDER BY thread_id, book_id"),
    },
    Fact {
        name: "notebook pages",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_page ORDER BY id"),
    },
    Fact {
        name: "what notebook pages say",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_block ORDER BY page_id, id"),
    },
    Fact {
        name: "links between notebook pages",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_link ORDER BY page_id, block_id, target_id"),
    },
    Fact {
        name: "where a notebook block came from",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_source ORDER BY page_id, block_id, position"),
    },
    Fact {
        name: "changes to the notebook",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_change ORDER BY id"),
    },
    Fact {
        name: "how to undo each change to the notebook",
        since: 125,
        sql: Sql::Same("SELECT * FROM notebook_change_page ORDER BY change_id, page_id"),
    },
    Fact {
        name: "libraries people add books to",
        since: super::ADDED_BOOKS,
        sql: Sql::Same("SELECT * FROM added_library ORDER BY connection_id"),
    },
    Fact {
        name: "files people added",
        since: super::ADDED_BOOKS,
        sql: Sql::Same("SELECT * FROM added_book ORDER BY id"),
    },
    Fact {
        name: "what each source said about a book",
        since: super::ADDED_BOOKS,
        sql: Sql::Same(
            "SELECT id,connection_id,book,source,source_version,reference,shape,fetched_at,fields FROM book_record ORDER BY id",
        ),
    },
    Fact {
        name: "a book's identifiers",
        since: super::ADDED_BOOKS,
        sql: Sql::Same("SELECT * FROM book_identifier ORDER BY record_id, level, kind, value"),
    },
    Fact {
        name: "what people changed about a book",
        since: super::ADDED_BOOKS,
        sql: Sql::Same("SELECT * FROM book_edit ORDER BY connection_id, book, field"),
    },
    Fact {
        name: "covers kept as they are",
        since: 130,
        sql: Sql::Same("SELECT * FROM reader_original_cover ORDER BY 1, 2"),
    },
    Fact {
        name: "how a reader lays out their notes",
        since: 131,
        sql: Sql::Same("SELECT * FROM notebook_way ORDER BY principal_id"),
    },
    Fact {
        name: "a reader's rules for their notes",
        since: 131,
        sql: Sql::Same("SELECT * FROM notebook_rule ORDER BY id"),
    },
    Fact {
        name: "rules that are set aside for a newer one",
        since: 131,
        sql: Sql::Same("SELECT * FROM notebook_rule_clash ORDER BY older_id, newer_id"),
    },
    Fact {
        name: "what one page would look like with a rule",
        since: 131,
        sql: Sql::Same("SELECT * FROM notebook_trial ORDER BY principal_id"),
    },
    Fact {
        name: "quiet questions about finished chapters and how they were answered",
        since: super::CHAPTER_QUESTION,
        sql: Sql::Same("SELECT * FROM notebook_question ORDER BY id"),
    },
    Fact {
        name: "what the book says since about an answered question",
        since: super::CHAPTER_QUESTION,
        sql: Sql::Same("SELECT * FROM notebook_question_settled ORDER BY question_id"),
    },
    Fact {
        name: "what a helper waits for",
        since: super::HELPER_EVENTS,
        sql: Sql::Same("SELECT * FROM helper_waits ORDER BY helper_id, rule, kind"),
    },
    Fact {
        name: "what a helper still has to be told",
        since: super::HELPER_EVENTS,
        sql: Sql::Same("SELECT * FROM helper_event ORDER BY seq"),
    },
    Fact {
        name: "lines in the notes on two books that belong together",
        since: super::NOTE_PAIRS,
        sql: Sql::Same("SELECT * FROM notebook_pair ORDER BY id"),
    },
    Fact {
        name: "the helpers a reader keeps",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper ORDER BY id"),
    },
    Fact {
        name: "what a helper said each time it was kept",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_version ORDER BY helper_id, version"),
    },
    Fact {
        name: "when a helper is next due",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_due ORDER BY helper_id, rule, nth"),
    },
    Fact {
        name: "what a helper has collected",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_row ORDER BY helper_id, list, position"),
    },
    Fact {
        name: "each time a helper ran",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_run ORDER BY id"),
    },
    Fact {
        name: "the rows a run changed",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_run_row ORDER BY run_id, position"),
    },
    Fact {
        name: "the books a run put in a collection",
        since: super::HELPER_EVENTS,
        sql: Sql::Same("SELECT * FROM helper_run_shelf ORDER BY run_id, shelf_id, book_id"),
    },
    Fact {
        name: "where a reader's clock is",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_reader ORDER BY principal_id"),
    },
    Fact {
        name: "whether helpers are off for everybody",
        since: super::HELPERS,
        sql: Sql::Same("SELECT * FROM helper_server ORDER BY id"),
    },
    Fact {
        name: "the series a book is shown in",
        since: super::FITTED_BOOKS,
        sql: Sql::Same("SELECT * FROM copy_series ORDER BY copy_id"),
    },
    Fact {
        name: "the author a book is shown under",
        since: super::FITTED_BOOKS,
        sql: Sql::Same("SELECT * FROM copy_writer ORDER BY copy_id, person_id"),
    },
    Fact {
        name: "what an admin decided about names that are there twice",
        since: super::TIDIED_UP,
        sql: Sql::Same("SELECT id,about,outcome,name,names,at FROM tidy_step ORDER BY id"),
    },
    Fact {
        name: "the names that are shown as another",
        since: super::TIDIED_UP,
        sql: Sql::Same("SELECT * FROM tidy_joined ORDER BY about, connection_id, upstream_id"),
    },
    Fact {
        name: "the names that are kept apart",
        since: super::TIDIED_UP,
        sql: Sql::Same("SELECT * FROM tidy_apart ORDER BY about, one_connection, one_id"),
    },
    Fact {
        name: "where an added book was placed",
        since: super::FITTED_BOOKS,
        sql: Sql::Same("SELECT * FROM copy_fit ORDER BY copy_id"),
    },
    Fact {
        name: "what a book was kept apart from",
        since: super::FITTED_BOOKS,
        sql: Sql::Same("SELECT * FROM copy_apart ORDER BY copy_id, about, target"),
    },
    Fact {
        name: "what was written to bring a reader back into a book",
        since: super::CAUGHT_UP,
        sql: Sql::Same("SELECT * FROM reader_catch_up ORDER BY principal_id, edition_id"),
    },
    Fact {
        name: "the films an admin named",
        since: super::FILMS,
        sql: Sql::Same(
            "SELECT id, kind, parent, number, title, name, year, minimum_age, added_at FROM screen_works ORDER BY id",
        ),
    },
    Fact {
        name: "what a film is recognised by",
        since: super::FILMS,
        sql: Sql::Same("SELECT * FROM screen_identifiers ORDER BY work, kind, value"),
    },
    Fact {
        name: "the films linked to books",
        since: super::FILMS,
        sql: Sql::Same("SELECT * FROM screen_links ORDER BY id"),
    },
    Fact {
        name: "the video plugins that were asked",
        since: super::FILMS,
        sql: Sql::Same("SELECT source, first_at FROM video_sources ORDER BY source"),
    },
    Fact {
        name: "who may watch",
        since: super::FILMS,
        sql: Sql::Same("SELECT * FROM video_access ORDER BY principal_id, source, section"),
    },
    Fact {
        name: "where a reader is in an audiobook",
        since: super::AUDIOBOOKS,
        sql: Sql::Same("SELECT * FROM audiobook_place ORDER BY principal_id, recording_id"),
    },
    Fact {
        name: "where a reader's current reading of a text began",
        since: super::READING_STARTS,
        sql: Sql::Same("SELECT * FROM reading_start ORDER BY principal_id, edition_id"),
    },
    Fact {
        name: "where a reader's current reading of a recording began",
        since: super::READING_STARTS,
        sql: Sql::Same("SELECT * FROM audiobook_start ORDER BY principal_id, recording_id"),
    },
    Fact {
        name: "the music a reader chose under an audiobook",
        since: super::AUDIOBOOKS,
        sql: Sql::Same("SELECT * FROM audiobook_music ORDER BY principal_id, recording_id, chapter"),
    },
    Fact {
        name: "whether music is on under an audiobook",
        since: super::AUDIOBOOKS,
        sql: Sql::Same("SELECT * FROM audiobook_music_on ORDER BY principal_id, recording_id"),
    },
    Fact {
        name: "the chapters an admin corrected",
        since: super::CORRECTED_CHAPTERS,
        sql: Sql::Same("SELECT * FROM audiobook_chapter_correction ORDER BY recording_id, step"),
    },
    Fact {
        name: "where a reader is in a film",
        since: super::WATCHING,
        sql: Sql::Same("SELECT * FROM watch_places ORDER BY principal_id, work"),
    },
    Fact {
        name: "what a reader watched",
        since: super::WATCHING,
        sql: Sql::Same("SELECT * FROM watch_history ORDER BY id"),
    },
    Fact {
        name: "what a reader keeps off shared screens",
        since: super::WATCHING,
        sql: Sql::Same("SELECT * FROM watch_off_tv ORDER BY principal_id, work"),
    },
];
