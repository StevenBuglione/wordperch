use super::{Kind, kind, part};

pub(super) const KINDS: &[Kind] = &[
    Kind {
        newer: &["changed_at"],
        removable: true,
        parts: &[
            part("helper_version", "helper_id", &["helper_id", "version"]),
            part("helper_row", "helper_id", &["helper_id", "list", "position"]),
            part("helper_due", "helper_id", &["helper_id", "rule", "nth"]),
            part("helper_waits", "helper_id", &["helper_id", "rule", "kind"]),
        ],
        ..kind("helpers", "helper", &["id"])
    },
    Kind {
        newer: &["undone_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("helper_id", "helper")],
        parts: &[part("helper_run_row", "run_id", &["run_id", "position"])],
        ..kind("what helpers did", "helper_run", &["id"])
    },
    Kind {
        removable: true,
        needs_its_book: false,
        requires: &[("run_id", "helper_run"), ("shelf_id", "reader_shelf")],
        ..kind(
            "what helpers put in collections",
            "helper_run_shelf",
            &["run_id", "shelf_id", "book_id"],
        )
    },
    Kind {
        closes: Some("off"),
        ..kind("readers' settings for helpers", "helper_reader", &["principal_id"])
    },
    Kind {
        closes: Some("off"),
        ..kind("whether anybody may use helpers", "helper_server", &["id"])
    },
];
