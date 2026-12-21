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
