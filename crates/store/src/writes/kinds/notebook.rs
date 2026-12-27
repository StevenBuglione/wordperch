use super::{Columns, Kind, OutOfSight, Part, kind, part};

pub(super) const KINDS: &[Kind] = &[
    Kind {
        columns: Columns::Except(&["row"]),
        newer: &["updated_at", "revision"],
        removable: true,
        needs_its_book: false,
        parts: &[
            Part {
                except: &["row"],
                ..part("notebook_block", "page_id", &["page_id", "id"])
            },
            part("notebook_link", "page_id", &["page_id", "block_id", "target_id"]),
            part("notebook_source", "page_id", &["page_id", "block_id", "position"]),
        ],
        out_of_sight: Some(OutOfSight::OnceSet("deleted_at")),
        ..kind("Notebook pages", "notebook_page", &["id"])
    },
    Kind {
        newer: &["undone_at"],
        removable: true,
        parts: &[part("notebook_change_page", "change_id", &["change_id", "page_id"])],
        ..kind("changes to the Notebook", "notebook_change", &["id"])
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        needs_its_book: false,
        ..kind("rules for the Notebook", "notebook_rule", &["id"])
    },
    Kind {
        removable: true,
        requires: &[("older_id", "notebook_rule"), ("newer_id", "notebook_rule")],
        ..kind(
            "Notebook rules that disagree",
            "notebook_rule_clash",
            &["older_id", "newer_id"],
        )
    },
    Kind {
        newer: &["updated_at"],
        removable: true,
        ..kind("ways to lay out the Notebook", "notebook_way", &["principal_id"])
    },
    Kind {
        newer: &["created_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("page_id", "notebook_page"), ("rule_id", "notebook_rule")],
        ..kind("Notebook layouts being tried", "notebook_trial", &["principal_id"])
    },
    Kind {
        newer: &["removed_at"],
        removable: true,
        needs_its_book: false,
        requires: &[("page_id", "notebook_page"), ("other_page_id", "notebook_page")],
        out_of_sight: Some(OutOfSight::OnceSet("removed_at")),
        ..kind("notes on two books that belong together", "notebook_pair", &["id"])
    },
    Kind {
        newer: &["answered_at", "shown_at"],
        removable: true,
        needs_its_book: false,
        parts: &[part("notebook_question_settled", "question_id", &["question_id"])],
        ..kind("questions about a chapter", "notebook_question", &["id"])
    },
];
