use serde_json::{Value, json};
use wordperch_mcp_api::tools::Tool;

use super::pages::{PAGE, writes};
use super::{Prop, schema, tool};

const RULE: &str = "The rule's key, such as r4k2, from read_note_rules.";

fn lines() -> Value {
    json!({
        "type": "array",
        "description": "Only the lines that change. Lines the reader wrote never do.",
        "maxItems": 40,
        "items": {
            "type": "object",
            "properties": {
                "line": {"type": "string", "description": "The line's key from read_note_rules or read_page.", "maxLength": 12},
                "text": {"type": "string", "description": "For a rule: the line's new words, saying only what it already says. Empty to take the line away.", "maxLength": 600},
                "question": {"type": "string", "description": "For questions and cards: the question the line answers, without giving the answer away.", "maxLength": 120},
                "name": {"type": "string", "description": "For cards: what the line is about, in two to five words.", "maxLength": 60},
            },
            "required": ["line"],
            "additionalProperties": false,
        },
    })
}

pub(super) fn rule_tools() -> [Tool; 4] {
    use Prop::{Flag, Made, Text};
    [
        tool(
            "read_note_rules",
            "See how your notes are kept",
            "How the reader likes their notes kept: their rules, oldest first, the layout of their pages, one of their own pages to show a change on, and a short guide to ways of taking notes and how to help someone choose. Where two rules clash the newer one is followed, and the older one says so.",
            false,
            schema(&[], Vec::new()),
        ),
        writes(tool(
            "change_note_rules",
            "Change how your notes are kept",
            "Adds, changes or removes one of the reader's rules, only when they ask for it or say yes to your suggestion. The next notes follow it. Notes that are already there stay as they are: use try_note_rules for those. The answer says when it goes against an older rule: tell the reader that in plain words.",
            true,
            schema(
                &["do"],
                vec![
                    Text(
                        "do",
                        "What to do with the rule.",
                        Some(10),
                        &["add", "change", "remove"],
                    ),
                    Text("rule", RULE, Some(12), &[]),
                    Text(
                        "words",
                        "The rule as one short, plain sentence, close to how the reader said it.",
                        Some(240),
                        &[],
                    ),
                    Flag(
                        "only_this_book",
                        "True when it is only about the open book. A changed rule stays about the same books when this is left out.",
                    ),
                    Text(
                        "instead_of",
                        "The key of an older rule that can't be followed together with the added one.",
                        Some(12),
                        &[],
                    ),
                ],
            ),
        )),
        writes(tool(
            "try_note_rules",
            "Try it on one of your pages",
            "Shows what one page would become with a rule or a layout, and changes nothing. You write the new lines yourself, from the lines that are there. The answer gives the page as it would be. Tell the reader how it differs, and ask whether they want it.",
            true,
            schema(
                &[],
                vec![
                    Text("page", PAGE, Some(12), &[]),
                    Text("rule", RULE, Some(12), &[]),
                    Text(
                        "layout",
                        "A layout to show, when it isn't a rule.",
                        Some(20),
                        &["plain", "questions", "cards"],
                    ),
                    Made("lines", lines()),
                ],
            ),
        )),
        writes(tool(
            "keep_note_trial",
            "Keep what was tried",
            "Ends what try_note_rules showed. With keep true the page becomes what was shown, and a layout goes for every page; it can be undone. Only after the reader has heard what would change and then said yes. With keep false the page stays as it is.",
            true,
            schema(
                &["keep"],
                vec![Flag("keep", "True to keep it, false to leave everything as it is.")],
            ),
        )),
    ]
}
