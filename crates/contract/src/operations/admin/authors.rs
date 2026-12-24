use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error,
    reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/authors/{id}",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The author's id, as the list of authors gives it."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Get,
            id: "adminAuthor",
            summary: Some("What is shown about an author, and what an admin chose."),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The author as readers see them now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAuthor>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/authors/{id}/biography",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The author's id, as the list of authors gives it."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Put,
                id: "adminAuthorBiographyReplace",
                summary: Some("Shows an admin's own text instead of what the library and the sources say."),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AuthorBiographyText>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The author as readers see them now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminAuthor>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "adminAuthorBiographyRemove",
                summary: Some("Shows no biography. Nothing found later brings one back."),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The author as readers see them now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminAuthor>(),
                        }],
                    ),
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
        path: "/api/v2/admin/authors/{id}/biography/found",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The author's id, as the list of authors gives it."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "adminAuthorBiographyFound",
            summary: Some("Forgets the admin's choice and shows what the library and the sources say."),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The author as readers see them now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAuthor>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/authors/{id}/portrait",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The author's id, as the list of authors gives it."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Put,
                id: "adminAuthorPortraitReplace",
                summary: Some(
                    "Shows an admin's own picture instead of what the library and the sources have. At most 10 MB.",
                ),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/octet-stream",
                        schema: Schema::Json(r#"{"type": "string", "format": "binary"}"#),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "The author as readers see them now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminAuthor>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("413"),
                    error("415"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "adminAuthorPortraitRemove",
                summary: Some("Shows no portrait. Nothing found later brings one back."),
                description: None,
                needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The author as readers see them now",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::AdminAuthor>(),
                        }],
                    ),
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
        path: "/api/v2/admin/authors/{id}/portrait/found",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The author's id, as the list of authors gives it."),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "adminAuthorPortraitFound",
            summary: Some("Forgets the admin's choice and shows what the library and the sources have."),
            description: None,
            needs: Needs::Scoped(Permission::ManageLibraries, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The author as readers see them now",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AdminAuthor>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
