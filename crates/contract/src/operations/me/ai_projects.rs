use super::NOT_ACCEPTABLE;
use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

const PROJECT: Parameter = Parameter {
    name: "id",
    location: Location::Path,
    required: Some(true),
    description: Some("The project's id."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
};

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/ai/projects",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Get,
                id: "listReaderAiProjects",
                summary: Some("The reader's projects across books (#324), the newest used first."),
                description: None,
                needs: Needs::Permission(Permission::ReadOwn),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "Projects",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiProjects>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    reply("406", NOT_ACCEPTABLE, &[]),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "createReaderAiProject",
                summary: Some("Makes a project from up to 20 books the reader may open."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::NewAiProject>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The new project",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiProject>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply("406", NOT_ACCEPTABLE, &[]),
                    error("409"),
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
        path: "/api/v2/me/ai/projects/{id}",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Patch,
                id: "changeReaderAiProject",
                summary: Some("Renames a project, changes its goal, or gives it a new list of books."),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[PROJECT],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiProjectChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The project",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AiProject>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply("406", NOT_ACCEPTABLE, &[]),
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
                id: "deleteReaderAiProject",
                summary: Some(
                    "Deletes a project. Its chats go back to their books' pages, or are deleted with it. Books, notes and highlights stay.",
                ),
                description: None,
                needs: Needs::Permission(Permission::ChangeOwn),
                parameters: &[
                    PROJECT,
                    Parameter {
                        name: "chats",
                        location: Location::Query,
                        required: Some(false),
                        description: Some("keep, which is also what leaving it out means, or delete."),
                        deprecated: false,
                        schema: Schema::Json(r#"{"type": "string"}"#),
                    },
                ],
                body: None,
                responses: &[
                    reply("204", "Deleted", &[]),
                    error("401"),
                    error("403"),
                    error("404"),
                    reply("406", NOT_ACCEPTABLE, &[]),
                    error("409"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/ai/projects/{id}/space",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerAiProjectSpace",
            summary: Some("One project's page in a single read: its books, its chats and what they have settled."),
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: &[PROJECT],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The project's space",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AiProjectSpace>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/me/ai/projects/{id}/known",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "forgetReaderAiProject",
            summary: Some(
                "Forgets everything a project's chats have settled. The chats stay; what they say so far is never learned from or read by another chat again.",
            ),
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[PROJECT],
            body: None,
            responses: &[
                reply("204", "Forgotten", &[]),
                error("401"),
                error("403"),
                error("404"),
                reply("406", NOT_ACCEPTABLE, &[]),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
