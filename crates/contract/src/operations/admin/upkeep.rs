use crate::operations::{
    Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Permission, Schema, Scope, error, reply,
};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/backups",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "serverBackups",
            summary: None,
            description: Some(
                "The backups in the server's backup directory, whether one is running, and how the last restore went. An app polls this while the server restores and restarts.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The backups",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerBackups>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/backups/{name}",
        parameters: &[Parameter {
            name: "name",
            location: Location::Path,
            required: Some(true),
            description: Some("A backup from the list, by its exact name"),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[
            Operation {
                method: Method::Get,
                id: "serverBackupEffects",
                summary: None,
                description: Some(
                    "Whose way of signing in would change if this backup were restored now, to show before the owner confirms. It needs the owner's signed-in session; an API key isn't enough.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "What restoring it would change",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::BackupEffects>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteServerBackup",
                summary: None,
                description: Some(
                    "Deletes one backup for good. It needs the owner's signed-in session; an API key isn't enough. The backup being restored can't be deleted.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: None,
                responses: &[
                    reply(
                        "200",
                        "The backups that are left",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::ServerBackups>(),
                        }],
                    ),
                    error("401"),
                    error("403"),
                    error("404"),
                    error("409"),
                ],
                display: Display::No,
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/backups/{name}/restore",
        parameters: &[Parameter {
            name: "name",
            location: Location::Path,
            required: Some(true),
            description: Some("A backup from the list, by its exact name"),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "restoreServerBackup",
            summary: None,
            description: Some(
                "Puts the server back to a backup. It first backs up what is there now, prepares the chosen backup while still serving, then restarts. Everyone stays signed in, and access taken away since the backup, such as a revoked key or a removed passkey, stays away. If any step fails, the server keeps what it had. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "202",
                    "The restore has started; poll the backups until it is done or failed",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerBackups>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/glance",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "serverGlance",
            summary: None,
            description: Some(
                "Everything the first page of a server shows, in one answer: what needs the owner, counts, backups and the server's clock. It names no reader and says nothing about what anyone reads.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The server at a glance",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerGlance>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/alerts",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "serverAlerts",
            summary: None,
            description: Some(
                "What needs the owner: backups that fail, a nearly full disk, a library that doesn't answer, a plugin waiting for approval or a newer server version.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The alerts",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerAlerts>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/alerts/{id}/snooze",
        parameters: &[Parameter {
            name: "id",
            location: Location::Path,
            required: Some(true),
            description: Some("The alert's id"),
            deprecated: false,
            schema: Schema::Json(r#"{"type": "string"}"#),
        }],
        operations: &[Operation {
            method: Method::Post,
            id: "snoozeServerAlert",
            summary: None,
            description: Some("Puts one alert off for three days. A problem that ends and begins again is told anew."),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The alerts that are left",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerAlerts>(),
                    }],
                ),
                error("401"),
                error("403"),
                error("404"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/server-update",
        parameters: &[],
        operations: &[Operation {
            method: Method::Get,
            id: "serverUpdate",
            summary: None,
            description: Some(
                "The version this server runs and the newest one published, as the server last found out.",
            ),
            needs: Needs::Scoped(Permission::ManageServer, Scope::Admin),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The versions",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerUpdate>(),
                    }],
                ),
                error("401"),
                error("403"),
            ],
            display: Display::No,
        }],
    },
];
