wasmtime::component::bindgen!({
    world: "wordperch-plugin",
    path: "../../plugins/wit",
    imports: { default: async | trappable },
    exports: { default: async },
});
