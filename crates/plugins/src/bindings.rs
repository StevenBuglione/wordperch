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
