use crate::operations::{Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

pub(in crate::operations) const PATHS: &[PathItem] = &[
    PathItem {
        path: "/api/v2/admin/backup-storage",
        parameters: &[],
        operations: &[
            Operation {
                method: Method::Put,
                id: "setBackupStorage",
                summary: None,
                description: Some(
                    "Says where encrypted copies of the backups go. The server first writes, reads and deletes a small test file there, and saves nothing if that fails. The first time, the reply holds a new recovery key, and copying starts once the owner confirms it. Later the recovery key stays the same. It needs the owner's signed-in session; an API key isn't enough.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
                parameters: &[],
                body: Some(Body {
                    required: true,
                    content: &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BackupStorageChange>(),
                    }],
                }),
                responses: &[
                    reply(
                        "200",
                        "What was saved, with a new recovery key if there is one",
                        &[Media {
                            media_type: "application/json",
                            schema: Schema::of::<t::BackupStorageSaved>(),
                        }],
                    ),
                    error("400"),
                    error("401"),
                    error("403"),
                    error("422"),
                    error("503"),
                ],
                display: Display::No,
            },
            Operation {
                method: Method::Delete,
                id: "deleteBackupStorage",
                summary: None,
                description: Some(
                    "Stops copying and forgets the storage's key. The copies already there stay, and the recovery key still opens them. It needs the owner's signed-in session; an API key isn't enough.",
                ),
                needs: Needs::Permission(Permission::ManageServer),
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
            },
        ],
    },
    PathItem {
        path: "/api/v2/admin/backup-storage/recovery-key",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "renewRecoveryKey",
            summary: None,
            description: Some(
                "Makes a new recovery key and shows it once. Once the owner confirms it, the next copy sends everything again under the new key. Copies made before still need the old one. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "200",
                    "The new recovery key",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BackupStorageSaved>(),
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
        path: "/api/v2/admin/backup-storage/confirm",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "confirmRecoveryKey",
            summary: None,
            description: Some(
                "Confirms that the owner saved the recovery key, by its last four characters. The first copy starts right away, from a backup of the last day or else a new one. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::RecoveryKeyConfirmation>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The backups",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerBackups>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/backup-storage/copy",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "copyBackupNow",
            summary: None,
            description: Some(
                "Makes a backup now and sends a copy of it. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: None,
            responses: &[
                reply(
                    "202",
                    "The backup has started; poll the backups to follow it and its copy",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerBackups>(),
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
        path: "/api/v2/admin/backup-storage/find",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "findBackupCopies",
            summary: None,
            description: Some(
                "Lists the copies in a storage that a recovery key opens, on this server or on a new, empty one. It changes nothing. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::BackupCopySearch>(),
                }],
            }),
            responses: &[
                reply(
                    "200",
                    "The copies",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::BackupCopies>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
    PathItem {
        path: "/api/v2/admin/backup-storage/restore",
        parameters: &[],
        operations: &[Operation {
            method: Method::Post,
            id: "restoreBackupCopy",
            summary: None,
            description: Some(
                "Fetches a copy, checks it and restores it, on this server or on a new, empty one. The server keeps what it has until the whole copy has arrived and is good, then backs that up and restarts, as when restoring a backup. The old server's encryption key is added to this one's, so its sign-ins can be read. It needs the owner's signed-in session; an API key isn't enough.",
            ),
            needs: Needs::Permission(Permission::ManageServer),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::BackupCopyRestore>(),
                }],
            }),
            responses: &[
                reply(
                    "202",
                    "The server is fetching the copy; poll the backups until the restore is done or failed",
                    &[Media {
                        media_type: "application/json",
                        schema: Schema::of::<t::ServerBackups>(),
                    }],
                ),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("422"),
                error("503"),
            ],
            display: Display::No,
        }],
    },
];
