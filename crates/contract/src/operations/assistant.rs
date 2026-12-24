use super::{Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/assistant/turns",
    parameters: &[],
    operations: &[Operation {
        method: Method::Post,
        id: "postAssistantTurns",
        summary: None,
        description: None,
        needs: Needs::Permission(Permission::UseAi),
        parameters: &[],
        body: Some(Body {
            required: true,
            content: &[Media {
                media_type: "application/json",
                schema: Schema::of::<t::AssistantTurnRequest>(),
            }],
        }),
        responses: &[
            reply(
                "200",
                "OK",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AssistantTurnResponse>(),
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
        ],
        display: Display::No,
    }],
}];
