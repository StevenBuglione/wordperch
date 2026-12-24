use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

macro_rules! json {
    ($type:ty) => {
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<$type>(),
        }]
    };
}

macro_rules! body {
    ($type:ty) => {
        Some(Body {
            required: true,
            content: json!($type),
        })
    };
}

const RULE: Parameter = Parameter {
    name: "rule",
    location: Location::Path,
    required: Some(true),
    description: Some("The rule's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "maxLength": 64}"#),
};

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/notebook/way",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "readerNotebookWay",
                summary: Some("How the reader likes their notes kept, with one of their pages to show it on."),
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply("200", "How notes are kept", json!(t::NotebookWay)),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Put,
                id: "chooseNotebookLayout",
                summary: Some(
                    "Chooses how every page is laid out. No page changes, and choosing the earlier layout again puts everything back.",
                ),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: body!(t::NotebookLayoutInput),
                responses: &[
                    reply("200", "How notes are kept now", json!(t::NotebookWay)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/way/rules",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "addNoteRule",
            summary: Some(
                "Adds a rule in the reader's own words. The next notes follow it; the ones already there stay as they are.",
            ),
            description: Some(
                "A rule only says how notes are written. It can't make a private book readable, tell what comes later in a book, spend more or let the agent do more.",
            ),
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: body!(t::NoteRuleInput),
            responses: &[
                reply("201", "How notes are kept now", json!(t::NotebookWay)),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/notebook/way/rules/{rule}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "changeNoteRule",
                summary: Some("Changes a rule's words and the book it is about. It becomes the newest one."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[RULE],
                body: body!(t::NoteRuleInput),
                responses: &[
                    reply("200", "How notes are kept now", json!(t::NotebookWay)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "removeNoteRule",
                summary: Some("Removes a rule. One that was set aside for it is followed again."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[RULE],
                body: None,
                responses: &[
                    reply("200", "How notes are kept now", json!(t::NotebookWay)),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/way/trial",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Post,
                id: "tryNotebookWay",
                summary: Some("Shows what one page would become with a rule or a layout, without changing it."),
                description: Some(
                    "The reader's chosen model works it out as a task they can follow and stop. The answer is then in trial of the notebook's way. Only lines the reader didn't write can change.",
                ),
                needs: Needs::Permission(Permission::UseAi),
                parameters: &[],
                body: body!(t::NoteTrialRequest),
                responses: &[
                    reply("200", "The task", json!(t::AiTask)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "leaveNotebookTrial",
                summary: Some("Leaves the page as it is."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply("200", "How notes are kept now", json!(t::NotebookWay)),
                    error("401"),
                    error("403"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/notebook/way/trial/keep",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "keepNotebookTrial",
            summary: Some(
                "Changes the page the way it was shown, as one change that can be undone, and no other page.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "How notes are kept now, and the change to undo",
                    json!(t::NoteTrialKept),
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
