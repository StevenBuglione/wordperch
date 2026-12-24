use super::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};

pub(super) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/plugins/{id}/api/{path}",
    parameters: &[],
    operations: &[
        Operation {
            method: Method::Get,
            id: "pluginEndpointGet",
            summary: None,
            description: Some(
                "An endpoint a plugin declares. What it takes and returns is the plugin's own; the server checks the caller, the plugin's access rule and, for writes, the origin.",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "path",
                    location: Location::Path,
                    required: Some(true),
                    description: Some("The rest of the path, one or more segments"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The plugin's answer",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json("{}"),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::Same,
        },
        Operation {
            method: Method::Post,
            id: "pluginEndpointPost",
            summary: None,
            description: Some(
                "An endpoint a plugin declares. What it takes and returns is the plugin's own; the server checks the caller, the plugin's access rule and, for writes, the origin.",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "path",
                    location: Location::Path,
                    required: Some(true),
                    description: Some("The rest of the path, one or more segments"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: Some(Body {
                required: false,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::Json("{}"),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugin's answer",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json("{}"),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::Same,
        },
        Operation {
            method: Method::Put,
            id: "pluginEndpointPut",
            summary: None,
            description: Some(
                "An endpoint a plugin declares. What it takes and returns is the plugin's own; the server checks the caller, the plugin's access rule and, for writes, the origin.",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "path",
                    location: Location::Path,
                    required: Some(true),
                    description: Some("The rest of the path, one or more segments"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: Some(Body {
                required: false,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::Json("{}"),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The plugin's answer",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json("{}"),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::Same,
        },
        Operation {
            method: Method::Delete,
            id: "pluginEndpointDelete",
            summary: None,
            description: Some(
                "An endpoint a plugin declares. What it takes and returns is the plugin's own; the server checks the caller, the plugin's access rule and, for writes, the origin.",
            ),
            needs: Needs::Permission(Permission::UsePlugins),
            parameters: &[
                Parameter {
                    name: "id",
                    location: Location::Path,
                    required: Some(true),
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "path",
                    location: Location::Path,
                    required: Some(true),
                    description: Some("The rest of the path, one or more segments"),
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The plugin's answer",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::Json("{}"),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::Same,
        },
    ],
}];
