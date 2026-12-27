use std::collections::BTreeSet;

use crate::readers::facts;

pub(crate) fn checked() -> BTreeSet<String> {
    facts().flat_map(|fact| tables_read_by(fact.sql(u64::MAX))).collect()
}

fn tables_read_by(sql: &str) -> Vec<String> {
    let words: Vec<&str> = sql.split_whitespace().collect();
    words
        .windows(2)
        .filter_map(|pair| match pair {
            [keyword, name] if keyword.eq_ignore_ascii_case("FROM") || keyword.eq_ignore_ascii_case("JOIN") => Some(
                name.chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<String>(),
            ),
            _ => None,
        })
        .filter(|table| !table.is_empty())
        .collect()
}

pub(crate) const NOT_READER_DATA: &[(&str, &[&str])] = &[
    (
        "where the server's encrypted copies go, and the keys for it; no backup holds them",
        &["backup_storage", "backup_storage_former"],
    ),
    (
        "a session or a sign-in in progress; a restore ends them and people sign in again",
        &[
            "admin_session",
            "account_session",
            "account_invitation",
            "bootstrap_challenge",
            "reader_session",
            "oidc_pending",
            "oidc_sign_in",
            "oidc_sign_in_display",
            "oidc_logout_token",
            "session_device",
            "signed_out_session",
        ],
    ),
    (
        "which sign-ins may open administration; a restore ends them and the owner links again",
        &[
            "admin_account",
            "admin_trusted_device",
            "admin_approval",
            "admin_session_device",
        ],
    ),
    (
        "an answer to an AI's vendor, which goes with the sign-in; a restore ends that and the reader is asked again",
        &["reader_ai_answer"],
    ),
    (
        "development mode, which ends by itself within a day; a restore turns it off",
        &["development_mode"],
    ),
    (
        "where the owner sends the server's records; a restore keeps today's, so an old backup never starts sending again",
        &["telemetry_collector"],
    ),
    (
        "what a scan found in the owner's music folders, read again from the files",
        &["music_track", "music_playlist", "music_playlist_entry"],
    ),
    (
        "what the video plugins listed, asked for again",
        &[
            "video_items",
            "video_item_identifiers",
            "video_versions",
            "video_sections",
            "video_descriptions",
            "video_pictures",
            "video_contents",
            "video_subtitles",
            "screen_copies",
        ],
    ),
    (
        "an index a plugin keeps, which it can always make again",
        &["plugin_record"],
    ),
    (
        "the speaker a reader chose; a restore ends it so music never starts there by itself",
        &["music_destination"],
    ),
    ("the schema history the walk itself reads", &["flyway_schema_history"]),
    (
        "text, page starts and chapter numbers taken from the original book, made again from it",
        &[
            "reading_resource",
            "reading_block",
            "reading_page",
            "reading_chapter",
            "reading_chapter_look",
        ],
    ),
    (
        "the notes search index, built from the notes",
        &[
            "note_search_fts",
            "note_search_fts_config",
            "note_search_fts_content",
            "note_search_fts_data",
            "note_search_fts_docsize",
            "note_search_fts_idx",
        ],
    ),
    (
        "the index of what was said in chats, kept from the messages by triggers",
        &[
            "ai_message_search",
            "ai_message_search_config",
            "ai_message_search_data",
            "ai_message_search_docsize",
            "ai_message_search_idx",
        ],
    ),
    (
        "the notebook search indexes, kept from the pages by triggers",
        &[
            "notebook_block_search",
            "notebook_block_search_config",
            "notebook_block_search_data",
            "notebook_block_search_docsize",
            "notebook_block_search_idx",
            "notebook_page_search",
            "notebook_page_search_config",
            "notebook_page_search_data",
            "notebook_page_search_docsize",
            "notebook_page_search_idx",
        ],
    ),
    (
        "a receipt that answers a retried request, not the data it wrote",
        &[
            "reading_checkpoint_receipt",
            "note_operation",
            "metadata_import_receipt",
            "display_command_receipt",
            "shared_reading_receipt",
            "voice_action",
        ],
    ),
    (
        "an offer that expires within minutes",
        &["checkpoint_recovery", "library_replacement_review"],
    ),
    (
        "files no book needs any more, waiting to be deleted",
        &["added_leftover"],
    ),
    (
        "the server's queue of work, which a restore empties; what it made is kept where each job wrote it",
        &["server_job"],
    ),
    (
        "what the server told its owner and the newest version it saw; its next check finds both again",
        &["server_alert", "server_release"],
    ),
    (
        "a live reading or voice session; a restore ends it",
        &[
            "reading_evidence_writer",
            "shared_reading",
            "voice_bookmark_turn",
            "local_provider_grant",
        ],
    ),
    (
        "a paired TV and what it shows now; a restore unpairs TVs",
        &[
            "display_device",
            "display_pairing",
            "display_reader_session",
            "display_now",
            "display_remote_command",
            "display_presentation",
            "audio_ticket",
        ],
    ),
    (
        "work in flight and its record; a restore stops unfinished work, and what a reader keeps becomes a note",
        &[
            "study_prompt_job",
            "dictation_intake",
            "ai_operation",
            "ai_task",
            "assistant_turn",
        ],
    ),
    (
        "a grade a device queued; a restore drops it so it cannot replay",
        &["ai_card_action"],
    ),
    (
        "an automation's queue and its recent results; a restore drops them so old sends cannot replay",
        &["automation_event", "automation_delivery"],
    ),
    (
        "a copy of the library's catalog, fetched again from the library",
        &[
            "catalog_series",
            "catalog_book",
            "catalog_writer",
            "catalog_sync",
            "catalog_search",
            "catalog_search_config",
            "catalog_search_content",
            "catalog_search_data",
            "catalog_search_docsize",
            "catalog_search_idx",
        ],
    ),
    (
        "what the server saw when it looked at the library's covers; it can look again",
        &["cover_check"],
    ),
    (
        "which older highlight Home showed on which day; without it another one is chosen",
        &["highlight_day"],
    ),
    (
        "the year a work first came out, as a source or the library said; it can be asked again",
        &["work_first_published"],
    ),
    (
        "what is known about a writer, for every reader alike: the library's and the sources' words are fetched again, and what an admin chose comes back with the backup",
        &["person_detail", "person_portrait"],
    ),
    (
        "the cover a person chose for a book; a private copy's goes with its owner, and every other one comes back with the backup",
        &["own_cover"],
    ),
    (
        "what a person changed about a book from a connected library and what the library said at the last sync; both come back with the backup, and the name of who changed it goes with the person",
        &["found_detail", "own_detail"],
    ),
    (
        "what each outside source said about a writer or a book, which record a book was matched with and how each source is getting on, asked again when it is missing, what an admin agreed to and the order they chose, which come back with the backup, and the languages an author was opened in, which name no reader",
        &[
            "book_answer",
            "book_lookup",
            "person_record",
            "reader_language",
            "source_agreement",
            "source_order",
            "source_state",
        ],
    ),
    (
        "which prepared originals are on disk and when each was last read, reconciled with the files",
        &["offline_original"],
    ),
    (
        "a day's Home edition, what it featured and the model's tags, made again from the catalog and the calendar",
        &["home_edition", "home_featured", "home_book_tags"],
    ),
    (
        "what was read in the audio files of a folder library and the books they make, read again from the folder; a place saved twice is told apart only while a device repeats it",
        &[
            "audiobook",
            "audiobook_chapter",
            "audiobook_file",
            "audiobook_part",
            "audiobook_place_receipt",
            "audiobook_recording",
        ],
    ),
];
