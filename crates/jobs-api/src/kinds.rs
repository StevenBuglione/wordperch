#[derive(Debug)]
pub struct Kind {
    pub id: &'static str,
    pub lanes: usize,
    pub pausable: bool,
    reasons: &'static [(&'static str, &'static str)],
}

impl Kind {
    pub fn advice(&self, reason: &str) -> &'static str {
        self.reasons
            .iter()
            .find(|(r, _)| *r == reason)
            .map_or_else(|| advice(reason), |(_, advice)| advice)
    }
}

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
            "Kavita refused this reader's key. They connect Kavita again in Settings, and their next sync starts by itself.",
        ),
        (
            "library_changed",
            "The library this sync was for has been replaced or removed. Nothing to do: the current library syncs when its readers open it.",
        ),
        (
            "library_plugin_off",
            "This library's plugin isn't running. Open Plugins to turn it on or install it, then try again.",
        ),
        (
            "library_unreachable",
            "The library didn't answer. Check that Kavita is running and that the server can reach it, then try again.",
        ),
    ],
};

pub const PDF_PAGES: Kind = Kind {
    id: "pdf_pages",
    lanes: 1,
    pausable: true,
    reasons: &[(
        "original_missing",
        "The book's file is no longer on the server. Its pages are drawn again the next time a reader opens it.",
    )],
};

pub const COVER_CHECK: Kind = Kind {
    id: "cover_check",
    lanes: 1,
    pausable: true,
    reasons: &[
        (
            "reader_signed_out",
            "The reader whose library this was isn't signed in any more. The covers left over are checked after the next library sync.",
        ),
        (
            "library_unreachable",
            "The library didn't answer. The covers left over are checked after the next library sync. Until then they are shown as they are.",
        ),
    ],
};

pub const WHOLE_COVERS: Kind = Kind {
    id: "whole_covers",
    lanes: 1,
    pausable: true,
    reasons: &[
        (
            "reader_signed_out",
            "The reader whose library this was isn't signed in any more. The covers left over are fetched after the next library sync.",
        ),
        (
            "library_unreachable",
            "The library didn't answer. The covers left over are fetched after the next library sync. Until then they are shown as the library sends them.",
        ),
    ],
};

pub const BACKUP: Kind = Kind {
    id: "backup",
    lanes: 1,
    pausable: false,
    reasons: &[
        (
            "backup_no_space",
            "There isn't enough free space for another backup. Free some space on the server, or delete a backup you no longer need, then try again.",
        ),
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

pub const NOTEBOOK_TIDY: Kind = Kind {
    id: "notebook_tidy",
    lanes: 1,
    pausable: false,
    reasons: &[],
};

pub const NOTEBOOK_WHOLE: Kind = Kind {
    id: "notebook_whole",
    lanes: 1,
    pausable: false,
    reasons: &[],
};

pub const KINDS: [&Kind; 7] = [
    &CATALOG_SYNC,
    &PDF_PAGES,
    &COVER_CHECK,
    &WHOLE_COVERS,
    &BACKUP,
    &NOTEBOOK_TIDY,
    &NOTEBOOK_WHOLE,
];

#[derive(Debug, Clone, Copy)]
pub struct Registered {
    pub library: bool,
    pub catalog_syncs: bool,
}

impl Registered {
    pub fn kind(self, id: &str) -> Option<&'static Kind> {
        match id {
            "backup" => Some(&BACKUP),
            "notebook_tidy" => Some(&NOTEBOOK_TIDY),
            "notebook_whole" => Some(&NOTEBOOK_WHOLE),
            "pdf_pages" if self.library => Some(&PDF_PAGES),
            "cover_check" if self.library => Some(&COVER_CHECK),
            "whole_covers" if self.library => Some(&WHOLE_COVERS),
            "catalog_sync" if self.library && self.catalog_syncs => Some(&CATALOG_SYNC),
            _ => None,
        }
    }

    pub fn pausable(self, id: &str) -> bool {
        self.kind(id).is_some_and(|k| k.pausable)
    }

    pub fn advice(self, id: &str, reason: &str) -> &'static str {
        self.kind(id).map_or_else(|| advice(reason), |k| k.advice(reason))
    }
}
