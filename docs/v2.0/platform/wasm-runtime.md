# WebAssembly plugin runtime

**Decision record for [#94](https://github.com/StevenBuglione/wordperch/issues/94), built in [#269](https://github.com/StevenBuglione/wordperch/issues/269).**

The [core boundary record](core-boundary.md) decided that code from third parties runs as WebAssembly, behind the signed
[registry](plugin-registry.md). This page describes the host that runs it. Plugin authors build on the
`wordperch-plugin` SDK with the [plugin kit](plugin-kit.md) and publish as [Publishing a plugin](plugin-publishing.md)
says. The reasons for components are in [Plugins become WebAssembly components](rust-server.md#plugins-become-webassembly-components).

## Decision

1. **Plugins are WebAssembly components.** A package is one component of the `wordperch-plugin` world in
   [`plugins/wit/plugin.wit`](../../../plugins/wit/plugin.wit) (`wordperch:plugin@2.0.0`), with its manifest in a custom
   section. The WIT is the contract. A core module with no component wrapper is refused.
2. **The host is wasmtime, in the server's process.** `crates/wordperch-plugins` runs wasmtime 51 with the component
   model and Cranelift. It is the only crate that may depend on wasmtime (`cargo xtask deps-check`).
3. **No WASI.** A plugin has no file, socket, environment or clock of its own. It reaches the world only through the
   host's imports (`log`, `clock`, `settings`, `storage`, `reader-storage`, `http`, `library`), and each import checks
   the plugin's grants.

## Limits

| Limit | Value |
| --- | --- |
| Instances | One per caller, at most 32 per plugin. One left idle for 10 minutes is stopped. Calls to one instance run one at a time. |
| Memory | 16 MiB of linear memory per instance, whatever the module declares. |
| CPU | Fuel: 10 billion units per call. A host call that sleeps doesn't spend it. |
| Time | An epoch deadline per call: 30 seconds for endpoints and hooks, 15 for metadata lookups, 5 for view renders. |
| Failure | A call that traps, runs out of time or fuel, or is cancelled drops its instance. The caller's next call starts a fresh one, and other callers' instances carry on. |

The limits live in `wordperch_plugins::running`. `crates/wordperch-plugins/tests/limits.rs` tests each one.

## Samples and fixtures

- `plugins/open-library`: the production metadata plugin.
- `plugins/samples`: Hello Assistant, Hello Library and Hello Provider, with the contract components the library and
  provider contract kits run against (`hello-library-contract`, `hello-provider-contract`).
- `plugins/fixtures`: plugins that try to break the host's rules, such as `boundary-lab`, `host-foreign` and `view-lab`.

`plugins/fixtures/build` builds them all with Nix for `wasm32-unknown-unknown`.

## Not yet

- Library and AI providers loaded from plugins ([#209](https://github.com/StevenBuglione/wordperch/issues/209),
  [#191](https://github.com/StevenBuglione/wordperch/issues/191)). Their WIT worlds are test-only today.
- WASI preview 2, if a plugin ever needs it.
