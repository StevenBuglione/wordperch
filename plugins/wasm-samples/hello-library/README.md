# Hello Library in WebAssembly

The [Hello Library sample](../../samples/hello-library) ported to Rust and compiled to a WebAssembly core module, for the Wasm plugin
runtime spike (#94). Read the decision in [WebAssembly plugin runtime](../../../docs/v2.0/platform/wasm-runtime.md).

- `wit/library.wit` describes what the guest exports and the three functions the host grants it.
- `guest/` is the Rust source: the same provider logic as `HelloLibraryProvider`, with no crates.
- `hello_library.wasm` is the built module, committed so that no normal build needs Rust.
- `build` rebuilds it with a pinned toolchain (rustc, cargo and LLD from one nixpkgs revision) inside `nix shell`. The
  output is reproducible: rebuilding unchanged source gives the same bytes.

The server runs it through `WasmLibraryProvider` in `services/plugin-host`, only when `PluginHost.Options.wasmPlugins` is
set. Nothing sets it outside the tests, and nothing loads a `.wasm` from the plugins folder. The tests in
`services/plugin-host/src/test/kotlin/wordperch/plugin/host/wasm` run the library contract against this module.

After changing `guest/`, run `./build` and commit the new `hello_library.wasm` with the source.
