wasmtime::component::bindgen!({
    world: "wordperch-plugin",
    path: "../../plugins/wit",
    imports: {
        "wordperch:plugin/log": trappable,
        "wordperch:plugin/clock": trappable,
        "wordperch:plugin/settings": trappable,
        "wordperch:plugin/storage": trappable,
        "wordperch:plugin/reader-storage": trappable,
        "wordperch:plugin/library": trappable,
        default: async | trappable,
    },
    exports: { default: async },
});

pub mod aloud {
    wasmtime::component::bindgen!({
        world: "reading-aloud-host",
        path: "../../plugins/wit",
        imports: {
            "wordperch:plugin/service.[method]incoming.answer": trappable,
            "wordperch:plugin/service.[drop]incoming": trappable,
            "wordperch:plugin/service.[drop]session": trappable,
            default: async | trappable,
        },
        exports: { default: async },
        with: {
            "wordperch:plugin/service.incoming": wordperch_net::service::Incoming,
            "wordperch:plugin/service.session": wordperch_net::service::Session,
        },
    });
}

pub mod event_chapters {
    wasmtime::component::bindgen!({
        world: "event-chapters-host",
        path: "../../plugins/wit",
        exports: { default: async },
    });
}

pub mod speech_times {
    wasmtime::component::bindgen!({
        world: "speech-times-host",
        path: "../../plugins/wit",
        exports: { default: async },
    });
}

pub mod music {
    wasmtime::component::bindgen!({
        world: "background-music-host",
        path: "../../plugins/wit",
        imports: {
            default: async | trappable,
        },
        exports: { default: async },
        with: {
            "wordperch:plugin/service": super::aloud::wordperch::plugin::service,
        },
    });
}

pub mod music_stream {
    wasmtime::component::bindgen!({
        world: "music-stream-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/music-types": super::music::wordperch::plugin::music_types,
        },
    });
}

pub mod music_artwork {
    wasmtime::component::bindgen!({
        world: "music-artwork-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/music-types": super::music::wordperch::plugin::music_types,
        },
    });
}

pub mod music_metadata {
    wasmtime::component::bindgen!({
        world: "music-metadata-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/music-types": super::music::wordperch::plugin::music_types,
        },
    });
}

pub mod music_control {
    wasmtime::component::bindgen!({
        world: "music-control-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/music-types": super::music::wordperch::plugin::music_types,
        },
    });
}

pub mod music_destinations {
    wasmtime::component::bindgen!({
        world: "music-destinations-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/music-types": super::music::wordperch::plugin::music_types,
        },
    });
}

pub mod video {
    wasmtime::component::bindgen!({
        world: "video-host",
        path: "../../plugins/draft",
        exports: { default: async },
    });
}

pub mod video_file {
    wasmtime::component::bindgen!({
        world: "video-file-host",
        path: "../../plugins/draft",
        exports: { default: async },
        with: {
            "wordperch:draft/video-types": super::video::wordperch::draft::video_types,
        },
    });
}

pub mod video_details {
    wasmtime::component::bindgen!({
        world: "video-details-host",
        path: "../../plugins/draft",
        exports: { default: async },
        with: {
            "wordperch:draft/video-types": super::video::wordperch::draft::video_types,
        },
    });
}

pub mod video_artwork {
    wasmtime::component::bindgen!({
        world: "video-artwork-host",
        path: "../../plugins/draft",
        exports: { default: async },
        with: {
            "wordperch:draft/video-types": super::video::wordperch::draft::video_types,
        },
    });
}

pub mod video_subtitles {
    wasmtime::component::bindgen!({
        world: "video-subtitles-host",
        path: "../../plugins/draft",
        exports: { default: async },
        with: {
            "wordperch:draft/video-types": super::video::wordperch::draft::video_types,
        },
    });
}

pub mod folders {
    wasmtime::component::bindgen!({
        world: "folders-host",
        path: "../../plugins/wit",
        imports: {
            "wordperch:plugin/records.get": trappable,
            "wordperch:plugin/records.page": trappable,
            "wordperch:plugin/folders.chosen": trappable,
            "wordperch:plugin/folders.stat": trappable,
            "wordperch:plugin/folders.report": trappable,
            "wordperch:plugin/folders.[method]listing.skipped": trappable,
            "wordperch:plugin/folders.[drop]listing": trappable,
            "wordperch:plugin/folders.[method]opened.size": trappable,
            "wordperch:plugin/folders.[drop]opened": trappable,
            default: async | trappable,
        },
        with: {
            "wordperch:plugin/folders.listing": crate::folders::Listing,
            "wordperch:plugin/folders.opened": crate::folders::Opened,
        },
    });
}

pub mod backup_storage {
    wasmtime::component::bindgen!({
        world: "backup-storage-host",
        path: "../../plugins/wit",
        imports: {
            "wordperch:plugin/storage-service.[method]content.size": trappable,
            "wordperch:plugin/storage-service.[method]receiver.size": trappable,
            "wordperch:plugin/storage-service.[drop]content": trappable,
            "wordperch:plugin/storage-service.[drop]receiver": trappable,
            default: async | trappable,
        },
        exports: { default: async },
        with: {
            "wordperch:plugin/service": super::aloud::wordperch::plugin::service,
            "wordperch:plugin/storage-service.content": crate::running::Content,
            "wordperch:plugin/storage-service.receiver": crate::running::Receiver,
        },
    });
}

pub mod facts {
    wasmtime::component::bindgen!({
        world: "facts-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/types": super::wordperch::plugin::types,
        },
    });
}
