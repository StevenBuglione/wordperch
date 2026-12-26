use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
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

const BOOK: &[Parameter] = &[named("id")];
const QUESTION: &[Parameter] = &[named("id"), named("question")];

const FOUND: &[Response] = &[
    reply(
        "200",
        "One quiet question about a finished chapter, or what became of an earlier one, or neither. Never asks an AI.",
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<t::ChapterQuestions>(),
        }],
    ),
    error("401"),
    error("403"),
    error("404"),
    error("409"),
    error("503"),
];

const KEPT: &[Response] = &[
    reply("204", "Kept", &[]),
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

const ANSWER: Option<Body> = Some(Body {
    required: true,
    content: &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::ChapterQuestionAnswer>(),
    }],
});

const SHOWN: Option<Body> = Some(Body {
    required: true,
    content: &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::ChapterQuestionShown>(),
    }],
});

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/books/{id}/question",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "readerChapterQuestion",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ReadOwn),
            parameters: BOOK,
            body: None,
            responses: FOUND,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/books/{id}/question/{question}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerAnswerChapterQuestion",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: QUESTION,
            body: ANSWER,
            responses: KEPT,
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/books/{id}/question/{question}/shown",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerSawChapterQuestion",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: QUESTION,
            body: SHOWN,
            responses: KEPT,
            display: Display::No,
        }],
    },
];
