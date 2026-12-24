use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Response, Schema, error,
    reply,
};
use crate::types as t;

const RECIPES: Response = reply(
    "200",
    "The recipes now in use. A new check has started, and its result shows in the status.",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::AgentRecipes>(),
    }],
);

const REFUSED: Response = reply(
    "422",
    "Refused, with a reason the owner can act on",
    &[Media {
        media_type: "application/json",
        schema: Schema::of::<t::AgentRecipeProblem>(),
    }],
);

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/agent-runtime/recipe-registry",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "adminSetAgentRecipeRegistry",
                summary: None,
                description: Some(
                    "Chooses the registry that signed recipes for agent programs come from, with the cosign public keys to accept. Each program's recipe is at the address, a slash and the program's id. None is set by default.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::AgentRecipeRegistryInput>(),
                    }],
                }),
                responses: &[RECIPES, error("400"), error("403"), error("413"), error("415"), REFUSED],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "adminForgetAgentRecipeRegistry",
                summary: None,
                description: Some(
                    "Forgets the registry, its keys and its recipes. The bundled recipes are used again.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[RECIPES, error("403"), REFUSED],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/agent-runtime/{program}/downloads",
        parameters: &[Parameter {
            name: "program",
            location: Location::Path,
            required: Some(true),
            description: None,
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string", "pattern": "^[a-z][a-z0-9-]{0,31}$"}"#),
        }],
        operations: &[Operation {
            method: Method::Put,
            id: "adminApproveAgentDownload",
            summary: None,
            description: Some(
                "Approves or stops downloading a program from its vendor's official address. Approving records the vendor's terms address and the time. Stopping deletes the downloaded files and keeps an image already built.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::AgentDownloadApproval>(),
                }],
            }),
            responses: &[
                RECIPES,
                error("400"),
                error("403"),
                error("404"),
                error("413"),
                error("415"),
                REFUSED,
            ],
            display: Display::No,
        }],
    },
];
