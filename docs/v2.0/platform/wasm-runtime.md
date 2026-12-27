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
2. **The host is wasmtime, in the server's process.** `crates/plugins` runs wasmtime 51 with the component
   model and Cranelift. It is the only crate that may depend on wasmtime (the architecture tests).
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

The limits live in `wordperch_plugins::running`. `crates/plugins/tests/limits.rs` tests each one.

## Samples and fixtures

- [`wordperch-plugins/plugins/openlibrary`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary): the production metadata plugin.
- `plugins/samples`: Hello Assistant, Hello Library and Hello Provider, with the contract components the library and
  provider contract kits run against (`hello-library-contract`, `hello-provider-contract`). `hello-library` connects a
  server that speaks the [WordPerch Library Protocol](library-protocol.md).
- `plugins/fixtures`: plugins that try to break the host's rules, such as `boundary-lab`, `host-foreign` and `view-lab`.

`plugins/fixtures/build` builds them all with Nix for `wasm32-unknown-unknown`.

## Library components

The library world uses plugin API 2 and library contract revision 1. The server checks the component type at installation and negotiates the revision and optional capabilities before opening a source. The example is [Hello Library contract](../../../plugins/samples/hello-library-contract). The native folder library works with an empty plugin directory.

### Developer plugins

**Admin → Plugins → Developer plugins** decides whether plugins WordPerch hasn't reviewed may run. It is off by default, and only the server's owner can change it, in the web admin (`PUT /api/v2/admin/plugin-developer`).

- **Reviewed** means the exact build a WordPerch release carries, or one signed with WordPerch's own registry key. The host compares the SHA-256 digest, never a name. Every other plugin is unreviewed, including one from a registry the owner added, and Admin labels it.
- **Off:** the host refuses to install, approve or start an unreviewed plugin. Turning it off stops the running ones at once and keeps their data, permissions and settings.
- **On:** those plugins run under the same rules as any other: the owner approves the exact permissions, and the sandbox, limits, reader consent, per-book privacy and spoiler limits don't change.
- **Upgrades:** a server that already runs a plugin when it gets this setting starts with it on, and Admin says why. A new server starts with it off.
- **After an update:** a reviewed build the owner approved stays reviewed when a later release carries a newer one.

### Connect a library

1. For a component WordPerch hasn't reviewed, turn on [developer plugins](#developer-plugins). An owner uploads the component to `POST /api/v2/admin/plugins` using `application/wasm`. Review its source and digest before approval. It chooses requests inside the configured library and interprets that library's access policy.
2. Approve its exact permissions through `POST /api/v2/admin/plugins/{id}/approve`. A library requests `library:provide`. A component that edits upstream lists or progress also needs `library:write`. A different binary needs fresh approval, even if its name and permissions match.
3. Choose its `wasm:<id>` entry from `GET /api/v2/admin/libraries`. Supply that provider, a name, the service address, the administrator credential and `readerAccounts` set to true when creating the source. The server uses the owner's credential for the installation check and discards it.
4. Each reader signs in to WordPerch and links their own key through `PUT /api/v2/me/libraries/{key}`. WordPerch stores it encrypted and checks current account, section, age and download access. Disabling or replacing a component stops new requests, including reopening a cached book. A reachable second source remains available.
5. To roll back, reinstall the previous reviewed package and approve it. Keep the source registered to retain its identity and links. Removing a library or uninstalling an extension has different consequences from disabling it.

### Runtime boundary

Production calls use a fresh guest instance, an opaque link and one reader credential attached by the host. No WASI, raw sockets, shared plugin storage, free-form headers, proxy environment or redirects. The owner must trust the chosen service and the provider's interpretation of the service's catalog. The host accepts paths relative to the approved base, rejects path escapes, and checks approval again on each request. The guest can request JSON and bounded cover images. Only a write invocation with the required permission can issue a mutation.

"Checks approval again" doesn't mean working it out again. [`Host::approved`](../../../crates/plugins/src/host/held.rs) keeps the answer with the database's `PRAGMA data_version`, read on a connection of its own. That number moves with every commit from any other connection or process, so a change by the owner, the command-line tool or a restored backup counts at the next check, and a transaction that is rolled back changes nothing. A scan of the plugins folder drops every kept answer too. When the number can't be read, the server works the answer out again and keeps nothing. [`still_allowed.rs`](../../../crates/plugins/tests/still_allowed.rs) tests each case.

What doesn't depend on a reader is prepared once for each package: the linked component, its capabilities and the public certificate authorities. Every call still gets a fresh guest.

The host budgets 24 concurrent invocations, 16 MiB of linear memory per guest, 32 upstream calls and 4 MiB of response bytes per invocation excluding a streamed book. It enforces fuel and epoch checks, 10 seconds for ordinary calls and 180 seconds for content. A cancelled request drops the invocation and its pending network operations. File bytes go directly to a bounded host channel and reader sink. The host enforces the book size limit, verifies nonempty content, length and SHA-256, and rejects incomplete receipts. The in-memory service, guest file handles and guest sink used by the contract test kit are unavailable in production.

### Reproduce

Run `tools/dev/rust-gate check` for the contract, package, runtime and resource checks. Run `tests/integration/wasm_library.py` in the isolated integration environment with the built reader, server and content helper. It installs and replaces the component through HTTP, tests two readers and two libraries on loopback, and verifies continued access to the same edition, progress and notes after rollback. No personal service or account is needed.

## Not yet

- AI providers of the `provider-plugin` world, which remains a test fixture. AI programs come as [agent harness plugins](harness-contract.md).
- WASI preview 2, if a plugin ever needs it.
