use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, Scope,
    error, reply,
};
use crate::types as t;

const NEEDS: Needs = Needs::Scoped(Permission::ManageLibraries, Scope::Admin);

const AS_IT_IS: Response = reply(
    "200",
    "The suggestions and decisions as they are now",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::AdminTidy>(),
    }],
);

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/tidy",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "adminTidy",
            summary: Some("Authors and series that look like they are in the library twice, and what was decided."),
            description: Some(
                "Names are compared on the server and nobody is asked. Books only one person can see are left out.",
            ),
            needs: NEEDS,
            parameters: &[],
            body: None,
            responses: &[AS_IT_IS, error("401"), error("403"), error("503")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/tidy/join",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "adminTidyJoin",
            summary: Some("Shows the sides of each suggestion as one."),
            description: Some(
                "Only what WordPerch shows changes. The files and the connected libraries stay as they are. With 409 one of the suggestions has changed, and none is followed.",
            ),
            needs: NEEDS,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::TidyJoin>(),
                }],
            }),
            responses: &[
                AS_IT_IS,
                error("400"),
                error("401"),
                error("403"),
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
        path: "/api/v2/admin/tidy/suggestions/{id}/apart",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The id of the suggestion."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "adminTidyKeepApart",
            summary: Some("Keeps the sides apart. They are never suggested again."),
            description: None,
            needs: NEEDS,
            parameters: &[],
            body: None,
            responses: &[AS_IT_IS, error("401"), error("403"), error("409"), error("503")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/tidy/steps/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The id of the decision."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Delete,
            id: "adminTidyUndo",
            summary: Some("Takes a decision back, so that everything it was about is shown as before."),
            description: None,
            needs: NEEDS,
            parameters: &[],
            body: None,
            responses: &[AS_IT_IS, error("401"), error("403"), error("404"), error("503")],
            display: Display::No,
        }],
    },
];
