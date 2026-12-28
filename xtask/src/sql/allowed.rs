use super::scan::{Site, Statement};

#[derive(Debug)]
pub(crate) struct Allowed {
    pub file: &'static str,
    pub function: &'static str,
    pub statement: &'static str,
    pub reason: &'static str,
}

impl Allowed {
    pub(crate) fn matches(&self, site: &Site) -> bool {
        site.file == self.file && site.function == self.function
    }

    pub(crate) fn explained(&self) -> bool {
        !self.reason.trim().is_empty()
    }

    pub(crate) fn matches_statement(&self, statement: &Statement) -> bool {
        self.matches(&statement.site) && statement.sql.trim_start().starts_with(self.statement)
    }
}

const fn allow(file: &'static str, function: &'static str, reason: &'static str) -> Allowed {
    Allowed {
        file,
        function,
        statement: "",
        reason,
    }
}

const fn piece(file: &'static str, function: &'static str, statement: &'static str, reason: &'static str) -> Allowed {
    Allowed {
        file,
        function,
        statement,
        reason,
    }
}

pub(crate) const BUILT: &[Allowed] = &[
    allow(
        "crates/accounts/src/household.rs",
        "count",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/accounts/src/provider_sessions.rs",
        "ids",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/conformance/src/database.rs",
        "dump",
        "one `SELECT *` per table the dump lists from sqlite_master",
    ),
    allow(
        "crates/providers/src/opencode.rs",
        "OpenCodeProvider::attempt",
        "not a database call: a provider route's `prepare`",
    ),
    allow(
        "crates/providers/src/readers.rs",
        "ReaderProviders::complete",
        "not a database call: a sign-in's `prepare`",
    ),
    allow(
        "crates/intelligence/src/tasks/store.rs",
        "Tasks::read",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/intelligence/src/threads.rs",
        "Threads::change",
        "sets the one column its caller names",
    ),
    allow(
        "crates/intelligence/src/threads.rs",
        "Threads::rows",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/jobs/src/control.rs",
        "control",
        "a closure given whole statements: they are checked where they are written",
    ),
    allow(
        "crates/library/src/catalog/query/visible.rs",
        "view_visible_books",
        "the reader's visible-libraries condition and one placeholder per book",
    ),
    allow(
        "crates/library/src/catalog/query/visible.rs",
        "view_whole_books",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/query.rs",
        "view_books",
        "the catalogue query builder: filters, order and paging chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query.rs",
        "view_counts",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query.rs",
        "page_keys",
        "the catalogue query builder: the page's order keys chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query/lettered.rs",
        "lettered",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query.rs",
        "view_series",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query.rs",
        "view_authors_of",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query/genres.rs",
        "view_genres",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/query/credits.rs",
        "Written::kept",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/query/credits.rs",
        "linked",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/query/placements.rs",
        "placements",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/query/groups.rs",
        "view_groups",
        "the catalogue query builder: filters and order chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query/groups.rs",
        "view_ids",
        "the catalogue query builder: filters and order chosen per request",
    ),
    allow(
        "crates/library/src/catalog/query/groups.rs",
        "view_briefs",
        "the reader's visible-libraries condition and one placeholder per book",
    ),
    allow(
        "crates/library/src/catalog/query/groups.rs",
        "view_writers",
        "the reader's visible-libraries condition and one placeholder per book",
    ),
    allow(
        "crates/library/src/catalog/query/groups.rs",
        "preferred_copies",
        "the reader's visible-libraries condition and one placeholder per book",
    ),
    allow(
        "crates/library/src/cover_checks.rs",
        "due",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/cover_checks.rs",
        "due_count",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/cover_checks.rs",
        "ever_seen",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/cover_checks.rs",
        "perhaps_cut",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/fitting/crediting.rs",
        "author_named",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/fitting/placing.rs",
        "writers",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/fitting/placing.rs",
        "shelf",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/fitting/placing.rs",
        "held",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/fitting/placing.rs",
        "author_chosen",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/tidy/authors.rs",
        "written",
        "the whole library's visible-libraries condition",
    ),
    allow(
        "crates/audiobooks/src/places.rs",
        "erase",
        "the names of four fixed tables that keep a reader's own rows",
    ),
    allow(
        "crates/library/src/tidy/decisions.rs",
        "pairs",
        "one of three fixed statements that each give two places",
    ),
    allow(
        "crates/library/src/first_published.rs",
        "first_published",
        "the lookup of one year, from a helper",
    ),
    allow(
        "crates/library/src/first_published.rs",
        "series_published",
        "the reader's visible-libraries condition and the lookup of one year, from a helper",
    ),
    allow(
        "crates/library/src/catalog/states.rs",
        "opened",
        "a limited key's visible-libraries condition, or none",
    ),
    allow(
        "crates/library/src/catalog/states/library_place.rs",
        "all_kept",
        "a limited key's visible-libraries condition, or none",
    ),
    allow(
        "crates/library/src/catalog/states/library_place.rs",
        "kept_of",
        "a limited key's visible-libraries condition, or none",
    ),
    allow(
        "crates/library/src/catalog/states/library_place.rs",
        "kept_for",
        "a limited key's visible-libraries condition, or none",
    ),
    allow(
        "crates/library/src/recordings.rs",
        "heard_in",
        "a limited key's visible-libraries condition, or none",
    ),
    allow(
        "crates/library/src/catalog/query/lookup.rs",
        "series_of",
        "one placeholder per book, from a helper",
    ),
    allow(
        "crates/library/src/catalog/query/lookup.rs",
        "writers_of",
        "one placeholder per book, from a helper",
    ),
    allow(
        "crates/library/src/catalog/search.rs",
        "view_names",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/catalog/sync.rs",
        "finish",
        "the synced libraries' IDs, quoted into the statement",
    ),
    allow(
        "crates/library/src/copies/held.rs",
        "held",
        "the reader's visible-libraries condition beside this file's own conditions",
    ),
    allow(
        "crates/library/src/copies.rs",
        "one",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/library/src/copies.rs",
        "unclaimed",
        "each table and column that holds a work, read from pragma_table_info",
    ),
    allow(
        "crates/library/src/highlights.rs",
        "matching",
        "filters added per request",
    ),
    allow(
        "crates/library/src/home/books.rs",
        "newest_series",
        "the reader's visible-libraries condition and an optional filter",
    ),
    allow(
        "crates/library/src/loans.rs",
        "list",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/library/src/notes/drafts.rs",
        "save_draft",
        "a closure given each note table's name",
    ),
    allow(
        "crates/library/src/recordings.rs",
        "found",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/recordings.rs",
        "with_text",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/library/src/recordings.rs",
        "recorded",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/reading/src/account.rs",
        "count",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/reading/src/forget.rs",
        "delete_where",
        "deletes from the table and column each caller names",
    ),
    allow(
        "crates/store/src/cached.rs",
        "Connection::query_row_cached",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/store/src/compare.rs",
        "without",
        "counts one table from `COMPARED` or `LEFT`, lists in the code, by the columns the database names",
    ),
    allow(
        "crates/store/src/migrate.rs",
        "apply",
        "the migration files, which the migration itself runs",
    ),
    allow(
        "crates/store/src/replace/choices.rs",
        "rows",
        "the fixed statement each rule of the same file passes, or a consent's in `CONSENTS`",
    ),
    allow(
        "crates/store/src/replace/choices.rs",
        "keep_withdrawn",
        "the statements each consent has in `CONSENTS`, a constant of the same file",
    ),
    allow(
        "crates/store/src/replace/admitted.rs",
        "grants",
        "the statement each of the three access lists has in `LISTS`, a constant of the same file",
    ),
    allow(
        "crates/store/src/replace/admitted.rs",
        "keep_list",
        "the statements each of the three access lists has in `LISTS`, a constant of the same file",
    ),
    allow(
        "crates/store/src/replace/carry.rs",
        "today",
        "one `DELETE` per table in `KEPT_TODAY`, a list in the code",
    ),
    allow(
        "crates/store/src/replace/carry.rs",
        "copy",
        "a table from `KEPT_TODAY` and the columns both databases have for it",
    ),
    allow(
        "crates/store/src/replace/closed.rs",
        "drop_what_is_gone",
        "a look and a `DELETE` per table and key in `ONLY_WHILE_STILL_THERE`, a list in the code",
    ),
    allow(
        "crates/store/src/sealed.rs",
        "holds_sealed_data",
        "each table and condition in `SEALED`, a list in the code",
    ),
    allow(
        "crates/store/src/snapshot/reset.rs",
        "leave_out",
        "a look and a `DELETE` per table in `NEVER_COPIED`, a list in the code",
    ),
    allow(
        "crates/store/src/snapshot/reset.rs",
        "reset",
        "one `DELETE` per table in `CLEARED`, a list in the code",
    ),
    allow(
        "crates/store/src/writes/again.rs",
        "Older::refuses",
        "one table as the older database's own schema writes it, read from sqlite_schema and made empty in memory",
    ),
    allow(
        "crates/store/src/writes/back.rs",
        "choices_without_a_place",
        "a table from `KEPT_TODAY`, a list in the code, and the columns only the newer database, attached as `today`, has for it",
    ),
    allow(
        "crates/store/src/writes/back.rs",
        "defaults",
        "a column's default as the database's own schema writes it, read from pragma_table_info",
    ),
    allow(
        "crates/store/src/writes/books.rs",
        "copy",
        "a table, key and condition from `ADDED`, a list in the code, and the columns both databases have for it",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "Replaying::withdraw",
        "deletes from the table by the key columns each kind names",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "Replaying::put_unless_closed",
        "turns off the one switch column its kind names, by that kind's table and key columns",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "Replaying::put_part",
        "reads and deletes by the table, owner and key columns each part of a kind names",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "Replaying::remove",
        "deletes from each kind's table, by its key or by every column this database has of the row in the file",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "insert",
        "a kind's or part's table, and those columns of the row in the file that this database has",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "update",
        "a kind's or part's table and key, and those columns of the row in the file that this database has",
    ),
    allow(
        "crates/store/src/writes/replay.rs",
        "exists",
        "looks in the table and columns a kind, a part or its parent names",
    ),
    allow(
        "crates/store/src/writes/query.rs",
        "columns_of",
        "`PRAGMA table_info` of the server's or the snapshot's table for each kind",
    ),
    allow(
        "crates/store/src/writes/query.rs",
        "rows",
        "a helper given whole statements: export-since's, built from each kind's columns",
    ),
    allow(
        "crates/store/src/writes/query.rs",
        "single",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/study/src/enrichments.rs",
        "revision_row",
        "a fixed query and the ending each caller passes",
    ),
    allow(
        "crates/telemetry/src/records.rs",
        "prepared",
        "crates/telemetry/schema.sql, which this check applies to its own database first",
    ),
    allow(
        "crates/video/src/links.rs",
        "films",
        "a helper given whole statements: its callers' texts are constants of the same file",
    ),
    allow(
        "crates/video/src/links.rs",
        "of",
        "one text of constants: the film's columns and its two counts",
    ),
    allow(
        "crates/video/src/links.rs",
        "works_of",
        "the condition is one of two constants, by whether a book or a series is asked for",
    ),
];

pub(crate) const REPLANNED: &[Allowed] = &[allow(
    "crates/library/src/copies.rs",
    "unclaimed",
    "one statement for each table that names a work, asked only when a copy moves: keeping them would push out the ones \
     requests use",
)];

pub(crate) const UNPREPARED: &[Allowed] = &[
    piece(
        "crates/library/src/catalog/query/groups.rs",
        "view_ids",
        "SELECT b.book_id FROM",
        "the first piece of a statement the catalogue query builder completes",
    ),
    piece(
        "crates/library/src/catalog/query.rs",
        "page_keys",
        "SELECT b.rowid",
        "the first piece of a statement the catalogue query builder completes",
    ),
    piece(
        "crates/library/src/catalog/query.rs",
        "view_books",
        "SELECT count(*) ",
        "the first piece of a statement the catalogue query builder completes",
    ),
    piece(
        "crates/store/src/writes/back.rs",
        "notifications_in_english",
        "SELECT count(*) FROM today.push_device",
        "the newer database, which bring_back attaches as `today`",
    ),
    piece(
        "crates/store/src/writes/back.rs",
        "not_understood",
        "SELECT count(*) FROM today.home_date",
        "the newer database, which bring_back attaches as `today`",
    ),
    piece(
        "crates/store/src/writes/back.rs",
        "not_understood",
        "SELECT count(*) FROM today.home_setting",
        "the newer database, which bring_back attaches as `today`",
    ),
    piece(
        "crates/store/src/writes/export.rs",
        "side_by_side",
        "PRAGMA snap.",
        "the snapshot's database, which side_by_side attaches as `snap`",
    ),
    piece(
        "crates/store/src/writes/export.rs",
        "side_by_side",
        "SELECT id FROM snap.",
        "the snapshot's database, which side_by_side attaches as `snap`",
    ),
];
