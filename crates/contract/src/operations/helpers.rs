use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, Scope,
    error, reply,
};
use crate::types as t;

const fn named(name: &'static str) -> Parameter {
    Parameter {
        name,
        location: Location::Path,
        required: Some(true),
        description: None,
        deprecated: false,
        schema: Schema::Json(r#"{"type": "string"}"#),
    }
}

const LANGUAGE: Parameter = Parameter {
    name: "language",
    location: Location::Query,
    required: None,
    description: Some("The language the app is in. The words come back in it. English when left out."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string", "enum": ["en", "es"]}"#),
};

const PACE: Parameter = Parameter {
    name: "wpm",
    location: Location::Query,
    required: None,
    description: Some("How many words a minute this reader reads."),
    deprecated: false,
    schema: Schema::Json(r#"{"type": "integer", "minimum": 60, "maximum": 2400}"#),
};

const WORDS: &[Parameter] = &[LANGUAGE, PACE];
const ONE: &[Parameter] = &[named("id"), LANGUAGE, PACE];
const RUN: &[Parameter] = &[named("id"), named("run"), LANGUAGE, PACE];
const JUST: &[Parameter] = &[named("id")];

const fn json(schema: Schema) -> [Media; 1] {
    [Media {
        media_type: "application/json",
        schema,
    }]
}

const LIST: &[Media] = &json(Schema::of::<t::Helpers>());
const PREVIEW: &[Media] = &json(Schema::of::<t::HelperPreview>());
const HELPER: &[Media] = &json(Schema::of::<t::Helper>());
const HISTORY: &[Media] = &json(Schema::of::<t::HelperHistory>());
const ADMIN: &[Media] = &json(Schema::of::<t::AdminHelpers>());

const fn given(content: &'static [Media]) -> Body {
    Body {
        required: true,
        content,
    }
}

const TRY: Option<Body> = Some(given(&json(Schema::of::<t::HelperTry>())));
const KEEP: Option<Body> = Some(given(&json(Schema::of::<t::HelperKeep>())));
const EDIT: Option<Body> = Some(given(&json(Schema::of::<t::HelperEdit>())));
const PRESSED: Option<Body> = Some(given(&json(Schema::of::<t::HelperPressed>())));
const CLOCK: Option<Body> = Some(given(&json(Schema::of::<t::HelperClock>())));
const TURN: Option<Body> = Some(given(&json(Schema::of::<t::AdminHelpersChange>())));

const fn read(description: &'static str, content: &'static [Media]) -> [Response; 6] {
    [
        reply("200", description, content),
        error("401"),
        error("403"),
        error("404"),
        error("502"),
        error("503"),
    ]
}

const fn written(status: &'static str, description: &'static str, content: &'static [Media]) -> [Response; 11] {
    [
        reply(status, description, content),
        error("400"),
        error("401"),
        error("403"),
        error("404"),
        error("409"),
        error("413"),
        error("415"),
        error("422"),
        error("502"),
        error("503"),
    ]
}

const fn operation(
    method: Method,
    id: &'static str,
    description: &'static str,
    permission: Permission,
    responses: &'static [Response],
) -> Operation {
    Operation {
        method,
        id,
        summary: None,
        description: Some(description),
        needs: Needs::Permission(permission),
        parameters: ONE,
        body: None,
        responses,
        display: Display::No,
    }
}

const NONE: &[Response] = &written("204", "Done", &[]);
const PAGE: &[Response] = &written("200", "The helper as it is now", HELPER);

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/me/helpers",
        parameters: &[],
        operations: &[
            Operation {
                parameters: WORDS,
                ..operation(
                    Method::Get,
                    "readerHelpers",
                    "The reader's helpers and the ones to start from. Refused with `helpers_off` where an admin turned them off.",
                    Permission::ReadOwn,
                    &read("Helpers", LIST),
                )
            },
            Operation {
                parameters: WORDS,
                body: KEEP,
                ..operation(
                    Method::Post,
                    "keepHelper",
                    "Keeps a helper as it was previewed. Refused with `helper_changed` when the preview no longer matches.",
                    Permission::ChangeOwn,
                    PAGE,
                )
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/helpers/preview",
        parameters: &[],
        operations: &[Operation {
            parameters: WORDS,
            body: TRY,
            ..operation(
                Method::Post,
                "previewHelper",
                "What a helper would do with the reader's own books. Keeps and changes nothing.",
                Permission::ReadOwn,
                &written("200", "What it would do", PREVIEW),
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/helpers/clock",
        parameters: &[],
        operations: &[Operation {
            parameters: WORDS,
            body: CLOCK,
            ..operation(
                Method::Put,
                "setHelperClock",
                "The time zone the reader's helpers go by, and the language and reading pace they write messages with.",
                Permission::ChangeOwn,
                NONE,
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/helpers/offer",
        parameters: &[],
        operations: &[Operation {
            parameters: &[],
            ..operation(
                Method::Delete,
                "closeHelperOffer",
                "Closes the offer of a first helper on Home, for good.",
                Permission::ChangeOwn,
                NONE,
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/helpers/{id}",
        parameters: &[],
        operations: &[
            operation(
                Method::Get,
                "readerHelper",
                "One helper: what it shows, what it does, and when it runs next.",
                Permission::ReadOwn,
                &read("The helper", HELPER),
            ),
            Operation {
                body: EDIT,
                ..operation(
                    Method::Patch,
                    "changeHelper",
                    "Changes one thing about a helper. What it did stays.",
                    Permission::ChangeOwn,
                    PAGE,
                )
            },
            Operation {
                parameters: JUST,
                ..operation(
                    Method::Delete,
                    "removeHelper",
                    "Removes a helper with everything it kept.",
                    Permission::ChangeOwn,
                    NONE,
                )
            },
        ],
    },
    PathItem {
        path: "/api/v2/me/helpers/{id}/history",
        parameters: &[],
        operations: &[operation(
            Method::Get,
            "readerHelperHistory",
            "What the helper did in the last 90 days and how it was changed.",
            Permission::ReadOwn,
            &read("The history", HISTORY),
        )],
    },
    PathItem {
        path: "/api/v2/me/helpers/{id}/press",
        parameters: &[],
        operations: &[Operation {
            body: PRESSED,
            display: Display::Twin("displayPressHelper"),
            ..operation(
                Method::Post,
                "pressHelper",
                "Presses the helper's button, such as \"Pick another\". A TV can only press a helper its reader shows there.",
                Permission::ChangeOwn,
                PAGE,
            )
        }],
    },
    PathItem {
        path: "/api/v2/display/me/helpers/{id}/press",
        parameters: &[],
        operations: &[Operation {
            body: PRESSED,
            ..operation(
                Method::Post,
                "displayPressHelper",
                "Presses the button of a helper its reader shows on this paired display.",
                Permission::ChangeOwn,
                PAGE,
            )
        }],
    },
    PathItem {
        path: "/api/v2/me/helpers/{id}/runs/{run}/undo",
        parameters: &[],
        operations: &[Operation {
            parameters: RUN,
            ..operation(
                Method::Post,
                "undoHelperRun",
                "Takes back what one run put in the helper's lists. A message that was sent stays sent.",
                Permission::ChangeOwn,
                PAGE,
            )
        }],
    },
    PathItem {
        path: "/api/v2/admin/helpers",
        parameters: &[],
        operations: &[
            Operation {
                needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
                parameters: &[],
                ..operation(
                    Method::Get,
                    "adminHelpers",
                    "Whether readers can have helpers and what they cost the server.",
                    Permission::ManageServer,
                    &[
                        reply("200", "Helpers on this server", ADMIN),
                        error("401"),
                        error("403"),
                    ],
                )
            },
            Operation {
                parameters: &[],
                body: TURN,
                ..operation(
                    Method::Put,
                    "turnHelpers",
                    "Turns helpers on or off for everybody or for one reader. Off keeps them and runs none.",
                    Permission::ManageServer,
                    &[
                        reply("200", "Helpers on this server", ADMIN),
                        error("400"),
                        error("401"),
                        error("403"),
                        error("404"),
                        error("413"),
                        error("415"),
                        error("422"),
                    ],
                )
            },
        ],
    },
];
