use crate::operations::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, error, reply,
};
use crate::types as t;

macro_rules! json {
    ($type:ty) => {
        &[Media {
            media_type: "application/json",
            schema: Schema::of::<$type>(),
        }]
    };
}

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

const PLUGIN: Parameter = named("id");
const FOLDER: Parameter = named("folder");

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/plugins/{id}/folders",
        parameters: &[PLUGIN],
        operations: &[
            Operation {
                method: Method::Get,
                id: "getAdminPluginFolders",
                summary: None,
                description: Some("The folders a plugin with `folders:read` may read, and what it found in them."),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply("200", "The plugin's folders", json!(t::PluginFolders)),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Post,
                id: "addAdminPluginFolder",
                summary: None,
                description: Some(
                    "Lets the plugin read a folder inside the shared folder. It can never change anything in it. It is read in the background.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: json!(t::PluginFolderChoice),
                }),
                responses: &[
                    reply("200", "The plugin's folders", json!(t::PluginFolders)),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/plugins/{id}/folders/{folder}",
        parameters: &[PLUGIN, FOLDER],
        operations: &[Operation {
            method: Method::Delete,
            id: "removeAdminPluginFolder",
            summary: None,
            description: Some("Stops the plugin reading the folder at once. The files are kept."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The plugin's folders", json!(t::PluginFolders)),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/plugins/{id}/look",
        parameters: &[PLUGIN],
        operations: &[Operation {
            method: Method::Post,
            id: "lookAdminPluginFolders",
            summary: None,
            description: Some("Asks the plugin to look for changes in its folders now."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply("202", "The plugin was asked", &[]),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
