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
