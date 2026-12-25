use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
};
use crate::types as t;

const BOOK: &[Parameter] = &[Parameter {
    name: "id",
    location: Location::Path,
    required: Some(true),
    description: None,
    deprecated: false,
    schema: Schema::Json(r#"{"type": "string"}"#),
}];

const ROUND: &[Response] = &[
    reply(
        "200",
        "A few questions about what the reader has read, made from the book and what is already written about it. Never asks an AI.",
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<t::TestRound>(),
        }],
    ),
    error("401"),
    error("403"),
    error("404"),
    error("409"),
    error("503"),
];

const SAID: Option<Body> = Some(Body {
    required: true,
    content: &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::TestJudge>(),
    }],
});

const JUDGED: &[Response] = &[
    reply(
        "200",
        "One or two TestJudged lines. The first comes at once. When its state is making, a second one follows with what the answer covered and left out, or with failed.",
        &[Media {
            media_type: "application/x-ndjson",
            schema: Schema::of::<t::TestJudged>(),
        }],
    ),
    error("400"),
    error("401"),
    error("403"),
    error("404"),
    error("409"),
    error("413"),
    error("415"),
    error("422"),
    error("503"),
];

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/books/{id}/test-me",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerTestMe",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: BOOK,
            body: None,
            responses: ROUND,
            display: Display::Twin("displayTestMe"),
        }],
    },
    PathItem {
        path: "/api/v2/books/{id}/test-me/words",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerJudgeTestMe",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::UseAi),
            parameters: BOOK,
            body: SAID,
            responses: JUDGED,
            display: Display::Twin("displayJudgeTestMe"),
        }],
    },
    PathItem {
        path: "/api/v2/display/books/{id}/test-me",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "displayTestMe",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: BOOK,
            body: None,
            responses: ROUND,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/display/books/{id}/test-me/words",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "displayJudgeTestMe",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::UseAi),
            parameters: BOOK,
            body: SAID,
            responses: JUDGED,
            display: Display::No,
        }],
    },
];
