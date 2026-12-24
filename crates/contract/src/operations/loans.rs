use super::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/loans/{loan}/renew",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "readerRenewLoan",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "loan",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 36, "maxLength": 36}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "200",
                    "Renewed once, for 21 more days",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BorrowedLoan>(),
                    }],
                ),
                error("401"),
                error("404"),
                error("409"),
                error("503"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/loans/{loan}",
        parameters: &[],
        operations: &[Operation {
            method: Method::Delete,
            id: "readerEndLoan",
            summary: None,
            description: None,
            needs: Needs::Permission(Permission::ChangeOwn),
            parameters: &[Parameter {
                name: "loan",
                location: Location::Path,
                required: Some(true),
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "minLength": 36, "maxLength": 36}"#),
            }],
            body: None,
            responses: &[
                reply("204", "Given back by the borrower, or recalled by the lender", &[]),
                error("401"),
                error("404"),
                error("503"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
];
