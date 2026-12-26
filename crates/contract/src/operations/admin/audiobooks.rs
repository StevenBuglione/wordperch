use crate::operations::audiobooks::AUDIOBOOK;
use crate::operations::{Body, Display, Media, Method, Needs, Operation, PathItem, Permission, Schema, error, reply};
use crate::types as t;

const CHAPTERS: &[Media] = &[Media {
    media_type: "application/json",
    schema: Schema::of::<t::CorrectedChapters>(),
}];

pub(in crate::operations) const PATHS: &[PathItem] = &[PathItem {
    path: "/api/v2/admin/audiobooks/{audiobook}/chapters",
    parameters: &[AUDIOBOOK],
    operations: &[
        Operation {
            method: Method::Get,
            id: "getCorrectedChapters",
            summary: Some("An audiobook's chapters as they are shown, and how often they were corrected."),
            description: None,
            needs: Needs::Permission(Permission::ManageLibraries),
            parameters: &[],
            body: None,
            responses: &[
                reply("200", "The chapters", CHAPTERS),
                error("401"),
                error("403"),
                error("404"),
                error("503"),
            ],
            display: Display::No,
        },
        Operation {
            method: Method::Post,
            id: "correctChapter",
            summary: Some("Renames a chapter, moves its start, removes it or takes back the last correction."),
            description: Some(
                "The audio files are never changed. A removed chapter becomes part of the one before it, or of the next one when it is the first of its file. The first chapter of a file can't start later and the only one can't be removed: invalid_chapter_correction.",
            ),
            needs: Needs::Permission(Permission::ManageLibraries),
            parameters: &[],
            body: Some(Body {
                required: true,
                content: &[Media {
                    media_type: "application/json",
                    schema: Schema::of::<t::ChapterCorrection>(),
                }],
            }),
            responses: &[
                reply("200", "The chapters after it", CHAPTERS),
                error("400"),
                error("401"),
                error("403"),
                error("404"),
                error("409"),
                error("413"),
                error("415"),
                error("503"),
            ],
            display: Display::No,
        },
    ],
}];
