//! The job kinds, with what Kotlin's `JobKind`s say about them: how many run at once, whether a running one can
//! pause, and the advice for each failure (S14, risk R3).
//!
//! Kotlin registered some kinds only while it served a library, which changes what Admin → Jobs shows for their
//! rows: an unregistered kind's running job offers no pause and its failures get the shared advice. [`Registered`]
//! says which kinds the queue has (those only once the server serves a library), so the server lists and controls
//! jobs exactly as Kotlin did.

/// One kind of job (Kotlin's `JobKind`).
#[derive(Debug)]
pub struct Kind {
    /// Stored in each row.
    pub id: &'static str,
    /// How many of its jobs run at once.
    pub lanes: usize,
    /// Whether a running job can stop and continue later. A waiting one can always be held back.
    pub pausable: bool,
    /// The advice for this kind's own reasons; any other gets [`advice`].
    reasons: &'static [(&'static str, &'static str)],
}

impl Kind {
    /// What the owner can do about `reason` (`JobKind.advice`).
    pub fn advice(&self, reason: &str) -> &'static str {
        self.reasons
            .iter()
            .find(|(r, _)| *r == reason)
            .map_or_else(|| advice(reason), |(_, advice)| advice)
    }
}

/// Advice for the reasons every kind shares (`Jobs.advice`).
pub fn advice(reason: &str) -> &'static str {
    match reason {
        "interrupted_repeatedly" => {
            "The server stopped during this job 5 times. Check the server's log and free disk space, then try again."
        }
        "unexpected_error" => {
            "Something unexpected stopped it. The server's log has the details; try again, and report it if it fails again."
        }
        _ => "Try again. If it fails again, the server's log has the details.",
    }
}

/// Catalogue syncs (Kotlin `CatalogSyncKind`); the subject is `<connection>/<principal>`.
pub const CATALOG_SYNC: Kind = Kind {
    id: "catalog_sync",
    lanes: 8,
    pausable: true,
    reasons: &[
        (
            "reader_signed_out",
            "This reader isn't signed in any more, so the server can't reach Kavita for them. Their next sync starts by itself when they open WordPerch again.",
        ),
        (
            "upstream_key_rejected",
            "Kavita refused this reader's key. They sign in with Kavita again in Settings, and their next sync starts by itself.",
        ),
        (
            "library_changed",
            "The library this sync was for has been replaced or removed. Nothing to do: the current library syncs when its readers open it.",
        ),
        (
            "library_unreachable",
            "The library didn't answer. Check that Kavita is running and that the server can reach it, then try again.",
        ),
    ],
};

/// Drawing a book's pages ahead of the reader (Kotlin `Library.pdfPages`); the subject is `<digest>/<width>`.
pub const PDF_PAGES: Kind = Kind {
    id: "pdf_pages",
    lanes: 1,
    pausable: true,
    reasons: &[(
        "original_missing",
        "The book's file is no longer on the server. Its pages are drawn again the next time a reader opens it.",
    )],
};

/// A backup the owner starts (Kotlin `BackupJobKind`); the subject is `server`.
pub const BACKUP: Kind = Kind {
    id: "backup",
    lanes: 1,
    pausable: false,
    reasons: &[
        (
            "backup_write_failed",
            "The server couldn't write the backup. Check that the backup folder has free space and the server may write to it, then try again.",
        ),
        (
            "backup_check_failed",
            "The backup didn't match what it copied, so it was thrown away. A book's original may be missing or changing; try again, and check the server's log if it fails again.",
        ),
    ],
};

/// Every kind there is.
pub const KINDS: [&Kind; 3] = [&CATALOG_SYNC, &PDF_PAGES, &BACKUP];

/// The kinds the queue has registered, which decide what a job of each kind offers and advises, and which kinds run.
#[derive(Debug, Clone, Copy)]
pub struct Registered {
    /// A library is served: `pdf_pages` is registered, and `catalog_sync` unless catalogue syncs are off.
    pub library: bool,
    /// The server runs catalogue syncs at all (Kotlin's `Catalog.syncs`).
    pub catalog_syncs: bool,
}

impl Registered {
    /// The kind `id` as the queue knows it, or `None` while it has no such kind.
    pub fn kind(self, id: &str) -> Option<&'static Kind> {
        match id {
            "backup" => Some(&BACKUP),
            "pdf_pages" if self.library => Some(&PDF_PAGES),
            "catalog_sync" if self.library && self.catalog_syncs => Some(&CATALOG_SYNC),
            _ => None,
        }
    }

    /// Whether a running job of `id` can pause.
    pub fn pausable(self, id: &str) -> bool {
        self.kind(id).is_some_and(|k| k.pausable)
    }

    /// The advice for a job of `id` that failed for `reason`.
    pub fn advice(self, id: &str, reason: &str) -> &'static str {
        self.kind(id).map_or_else(|| advice(reason), |k| k.advice(reason))
    }
}
