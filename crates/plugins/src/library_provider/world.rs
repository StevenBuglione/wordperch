wasmtime::component::bindgen!({
    world: "library-plugin",
    path: "../../plugins/wit",
    imports: {
        "wordperch:plugin/library-upstream.read": trappable,
        default: async | trappable,
    },
    exports: { default: async },
});

pub(super) mod people {
    wasmtime::component::bindgen!({
        world: "library-people-host",
        path: "../../plugins/wit",
        exports: { default: async },
        with: {
            "wordperch:plugin/library-types": super::wordperch::plugin::library_types,
        },
    });
}
