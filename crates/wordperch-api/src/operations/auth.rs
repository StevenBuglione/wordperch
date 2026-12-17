//! The `auth` routes.

use super::{Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Schema, error, reply};
use crate::types as t;

pub(super) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/auth/kavita",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "signInKavita",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SignInRequest>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "Reader profile and HttpOnly session cookie",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::Reader>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("409"),
                error("413"),
                error("415"),
                error("422"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/auth/logout",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "signOut",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[reply("204", "Session removed", &[]), error("403")],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/auth/methods",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "signInMethods",
            summary: None,
            description: None,
            public: false,
            parameters: &[],
            body: None,
            responses: &[reply(
                "200",
                "The sign-in methods this server offers: Kavita always, and the owner's identity provider when configured",
                &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::SignInMethods>(),
                }],
            )],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/auth/oidc/start",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "startOidcSignIn",
            summary: None,
            description: Some(
                "Browser navigation only. Starts an authorization-code flow with PKCE at the identity provider and binds it to this browser with a short-lived cookie. intent=link links the provider account to the signed-in reader.",
            ),
            public: false,
            parameters: &[Parameter {
                name: "intent",
                location: Location::Query,
                required: None,
                description: None,
                deprecated: false,
                schema: Schema::Json(r#"{"type": "string", "enum": ["sign-in", "link"]}"#),
            }],
            body: None,
            responses: &[
                reply(
                    "302",
                    "To the identity provider, or back to the reader app with ?signin=<result> when the flow cannot start",
                    &[],
                ),
                error("400"),
                error("404"),
                error("429"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/auth/oidc/callback",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "finishOidcSignIn",
            summary: None,
            description: Some(
                "Where the identity provider returns the browser. Checks the state, browser binding, PKCE code exchange and ID token, then ends on the reader app with ?signin=signed_in, owner_signed_in, oidc_linked or a failure code. No token is put in the address.",
            ),
            public: false,
            parameters: &[
                Parameter {
                    name: "state",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "code",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
                Parameter {
                    name: "error",
                    location: Location::Query,
                    required: None,
                    description: None,
                    deprecated: false,
                    schema: Schema::Json(r#"{"type": "string"}"#),
                },
            ],
            body: None,
            responses: &[
                reply(
                    "302",
                    "Back to the reader app, with a session cookie when signed in",
                    &[],
                ),
                error("404"),
                error("429"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/auth/oidc/backchannel-logout",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "receiveOidcBackChannelLogout",
            summary: None,
            description: Some(
                "The identity provider's back-channel logout (OpenID Connect Back-Channel Logout 1.0). The provider posts a signed logout token from its own server, with no cookie. WordPerch ends every sign-in the token names by account (sub) or provider session (sid), with the reader and owner sessions and TVs paired from them. A token is acted on once.",
            ),
            public: false,
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/x-www-form-urlencoded",
                    schema: Schema::Json(
                        r#"{"type": "object", "required": ["logout_token"], "properties": {"logout_token": {"type": "string", "description": "A JWT the provider signed for this client"}}}"#,
                    ),
                }],
            }),
            responses: &[
                reply("200", "Accepted; the named sign-ins have ended", &[]),
                error("400"),
                error("404"),
                error("413"),
                error("415"),
                error("429"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
