use super::scan::{Site, Statement};

#[derive(Debug)]
pub(crate) struct Allowed {
    pub file: &'static str,
    pub function: &'static str,
    pub statement: &'static str,
    #[expect(dead_code, reason = "read by people: why the entry is here")]
    pub reason: &'static str,
}

impl Allowed {
    pub(crate) fn matches(&self, site: &Site) -> bool {
        site.file == self.file && site.function == self.function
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
        "crates/wordperch-accounts/src/household.rs",
        "count",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-accounts/src/provider_sessions.rs",
        "ids",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-conformance/src/database.rs",
        "dump",
        "one `SELECT *` per table the dump lists from sqlite_master",
    ),
    allow(
        "crates/wordperch-http/src/api/edition.rs",
        "principal",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-intelligence/src/providers/opencode.rs",
        "OpenCodeProvider::attempt",
        "not a database call: a provider route's `prepare`",
    ),
    allow(
        "crates/wordperch-intelligence/src/providers/readers.rs",
        "ReaderProviders::complete",
        "not a database call: a sign-in's `prepare`",
    ),
    allow(
        "crates/wordperch-intelligence/src/tasks/store.rs",
        "Tasks::read",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/wordperch-intelligence/src/threads.rs",
        "Threads::change",
        "sets the one column its caller names",
    ),
    allow(
        "crates/wordperch-intelligence/src/threads.rs",
        "Threads::read",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/wordperch-jobs/src/control.rs",
        "control",
        "a closure given whole statements: they are checked where they are written",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::visible_books",
        "the reader's visible-libraries condition and one placeholder per book",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::books",
        "the catalogue query builder: filters, order and paging chosen per request",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::counts",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "page_keys",
        "the catalogue query builder: the page's order keys chosen per request",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::series",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::authors_of",
        "the catalogue query builder: filters chosen per request",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "series_of",
        "one placeholder per book, from a helper",
    ),
    allow(
        "crates/wordperch-library/src/catalog/query.rs",
        "writers_of",
        "one placeholder per book, from a helper",
    ),
    allow(
        "crates/wordperch-library/src/catalog/search.rs",
        "View::names",
        "the reader's visible-libraries condition",
    ),
    allow(
        "crates/wordperch-library/src/catalog/sync.rs",
        "finish",
        "the synced libraries' IDs, quoted into the statement",
    ),
    allow(
        "crates/wordperch-library/src/copies.rs",
        "one",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-library/src/copies.rs",
        "join",
        "each table and column that holds a work, read from pragma_table_info",
    ),
    allow(
        "crates/wordperch-library/src/highlights.rs",
        "matching",
        "filters added per request",
    ),
    allow(
        "crates/wordperch-library/src/home/books.rs",
        "newest_series",
        "the reader's visible-libraries condition and an optional filter",
    ),
    allow(
        "crates/wordperch-library/src/loans.rs",
        "list",
        "a fixed query around the condition each caller passes",
    ),
    allow(
        "crates/wordperch-library/src/notes.rs",
        "save_draft",
        "a closure given each note table's name",
    ),
    allow(
        "crates/wordperch-reading/src/account.rs",
        "count",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-reading/src/forget.rs",
        "delete_where",
        "deletes from the table and column each caller names",
    ),
    allow(
        "crates/wordperch-store/src/migrate.rs",
        "apply",
        "the migration files, which the migration itself runs",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "columns_of",
        "`PRAGMA table_info` of the server's or the snapshot's table for each kind",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "exists",
        "checks the parent table and key columns each kind names",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "replay",
        "each kind's table, key and order columns, and the columns the writes file holds for it",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "replay_removed",
        "deletes the row the writes file holds, column by column",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "rows",
        "a helper given whole statements: export-since's, built from each kind's columns",
    ),
    allow(
        "crates/wordperch-store/src/writes.rs",
        "single",
        "a helper given whole statements: its callers' literals are checked where they are written",
    ),
    allow(
        "crates/wordperch-study/src/enrichments.rs",
        "revision_row",
        "a fixed query and the ending each caller passes",
    ),
];

pub(crate) const UNPREPARED: &[Allowed] = &[
    piece(
        "crates/wordperch-library/src/catalog/query.rs",
        "page_keys",
        "SELECT b.rowid",
        "the first piece of a statement the catalogue query builder completes",
    ),
    piece(
        "crates/wordperch-library/src/catalog/query.rs",
        "View::books",
        "SELECT count(*) ",
        "the first piece of a statement the catalogue query builder completes",
    ),
    piece(
        "crates/wordperch-store/src/writes.rs",
        "read_writes",
        "PRAGMA snap.",
        "the snapshot's database, which export-since attaches as `snap`",
    ),
    piece(
        "crates/wordperch-store/src/writes.rs",
        "read_writes",
        "SELECT id FROM snap.",
        "the snapshot's database, which export-since attaches as `snap`",
    ),
];
