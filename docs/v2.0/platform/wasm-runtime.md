# WebAssembly plugin runtime

**Decision record for [#94](https://github.com/StevenBuglione/wordperch/issues/94), a time-boxed spike. December 14, 2026.**

> **Superseded by [#269](https://github.com/StevenBuglione/wordperch/issues/269) (M9).** Plugins are WebAssembly
> components on the Rust server: wasmtime 51 with the component model, the WIT in [`plugins/wit`](../../../plugins/wit)
> as the contract, fuel, epoch deadlines and a 16 MiB memory cap per instance, one instance per caller, and no WASI
> ([Plugins become WebAssembly components](rust-server.md#plugins-become-webassembly-components), and the
> [Plugins (M9)](rust-server.md#plugins-m9) slices). Plugin authors build on the `wordperch-plugin` SDK with the
> [plugin kit](plugin-kit.md) and publish as [Publishing a plugin](plugin-publishing.md) says. Decisions 1 and 2 below
> gave way to that: the host is not Chicory, and packages are components, not core modules with a JSON ABI. The spike's
> guest lives on as `plugins/samples-rs/hello-library-contract`, on typed WIT records. The Chicory spike
> (`plugins/wasm-samples`, `PluginHost.Options.wasmPlugins`) was deleted in M10 with the plugin host; it is in the
> [archive](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/wasm-samples). The rest of this record is the spike as it was.

The [core boundary record](core-boundary.md) decided that code from third parties runs as WebAssembly, behind the signed
registry ([#95](https://github.com/StevenBuglione/wordperch/issues/95)), with WIT describing each slot's contract. This
spike tested whether the Kotlin server can host such a plugin itself. It ported the Hello Library sample to Rust,
compiled it to WebAssembly, ran it on [Chicory](https://github.com/dylibso/chicory) inside the plugin host, and put it
through the same library contract suite as the JVM sample.

## Decision

1. **Host third-party plugins in process on Chicory,** a WebAssembly runtime written in Java (Apache-2.0). It needs no
   native library and no second process, and runs wherever the server runs. The spike's guest passes all 19 library
   contract tests on both of its engines, can import only the host's own functions, and is held to a memory cap and a
   time limit.
2. **Plugins are core Wasm modules with a WordPerch ABI, not components, for now.** Chicory doesn't run the Component
   Model, and no maintained JVM runtime does (see [Alternatives](#alternatives-considered)). `wit/library.wit` describes
   the contract and the host functions in WIT. The guest and host exchange its records as JSON over linear memory. If a
   JVM runtime gains the Component Model, the same WIT can generate the bindings instead.
3. **Use the build-time compiler in production.** Chicory's compiled engine is 5 to 80 times faster than its
   interpreter on these calls. Generating classes when a plugin loads cost 0.6 to 0.9 seconds on a busy machine; see
   [Follow-ups](#follow-ups).
4. **The flag stays off.** `PluginHost.Options.wasmPlugins` is false by default and the server never sets it. Nothing
   loads a `.wasm` file from the plugins folder. Existing plugins are not migrated.

Plugins still run only on the server. Chicory is one of the runtimes that `DeviceBundleTest` keeps out of the phone,
tablet and TV builds ([App store compliance](store-compliance.md), rule 1).

## What was built

| Part | Where |
|---|---|
| Hello Library in Rust, no crates: the same logic as `HelloLibraryProvider`, a small JSON module and SHA-256 | `plugins/wasm-samples/hello-library/guest` |
| The contract in WIT: the provider's 15 operations, the 3 host functions, the ABI | `plugins/wasm-samples/hello-library/wit/library.wit` |
| The built module (129 KiB), committed so that normal builds never need Rust | `plugins/wasm-samples/hello-library/hello_library.wasm` |
| Rebuild script: rustc 1.99.0, cargo and LLD 21 from one pinned nixpkgs revision, in `nix shell` | `plugins/wasm-samples/hello-library/build` |
| `WasmLibraryProvider`: a `LibraryProvider` that runs the guest on Chicory | `services/plugin-host/src/main/kotlin/wordperch/plugin/host/wasm` |
| `PluginHost.Options.wasmPlugins` and `PluginHost.wasmLibrary`, which is refused unless the option is set | `services/plugin-host/.../PluginHost.kt` |
| Contract, sandbox, limit and benchmark tests | `services/plugin-host/src/test/kotlin/wordperch/plugin/host/wasm` |

The build is reproducible: rebuilding the unchanged source gives the same bytes. The toolchain came from the Nix store
and was installed nowhere else.

### The ABI

The guest exports `wp_alloc`, `wp_free` and `wp_call(op, input) -> (pointer << 32 | length)`. The host writes an
operation's name and its arguments, a JSON object, into memory the guest allocated. It reads back `{"ok": value}` or
`{"error": code}`, where `code` is one of the library contract's failure codes. The guest imports four functions from
the `wordperch` module and nothing else:

| Import | Grants |
|---|---|
| `upstream`, `upstream_take` | Asking the plugin's one library service. This is `network:<host>` narrowed to answers the host fetched. |
| `read` | Reading a book file the host opened for an `upstream` "file" answer |
| `sink` | Writing the book to the reader's sink, a chunk at a time |

The provider rejects any module that imports anything else, such as WASI's `fd_write`, before it runs.

## Verification

All of these ran on December 14, 2026, on the NixOS workstation (OpenJDK 17.0.20.1, Chicory 1.7.5).

| Check | Result |
|---|---|
| Library contract suite (`LibraryProviderContract`, unchanged) against the Rust guest, compiled engine | 19/19 |
| The same suite on Chicory's interpreter | 19/19 |
| Mutation: a guest that skips the account's download right | 2 contract tests fail; the rebuilt original matches the committed bytes |
| A module importing `wasi_snapshot_preview1.fd_write` | Refused before instantiation |
| The Hello guest's imports equal the granted set | Yes |
| `PluginHost.wasmLibrary` without the option | Refused; with it, the guest answers |
| Memory: a module that grows memory with no maximum of its own, under a 4-page host cap | `memory.grow` fails (−1) on both engines; under a 64-page cap it succeeds |
| Time: a guest that loops forever | Stops when its thread is interrupted, on both engines |
| A call whose upstream stalls past a 300 ms limit | `upstream_unavailable` well under 3 s. The next call gets a fresh instance and succeeds. |
| An unreachable upstream | `upstream_unavailable`, with no credential in the failure |

Run them with `tools/dev/gradlew :services:plugin-host:test --tests 'wordperch.plugin.host.wasm.*'`.

### Speed and memory

`WasmBenchmark` runs the JVM sample and the Wasm guest against the same stand-in library: 300 warm-up calls, then the
mean of 1,000. "Allocated" is JVM heap allocated per call by every thread. The workstation was busy with other builds
(load average about 37 on 24 cores), so treat the numbers as ratios, not absolutes. Rerun it with
`WORDPERCH_WASM_BENCH=1 tools/dev/gradlew :services:plugin-host:test --tests '*WasmBenchmark' --rerun -i`.

| Call | JVM plugin | Wasm, compiled | Wasm, interpreted |
|---|---|---|---|
| Load and answer the first call | 31 ms | 579 ms | 101 ms |
| `account` | 3 µs · 0.4 KiB | 258 µs · 9.7 KiB | 1.2 ms · 1.3 MiB |
| `catalog`, one page | 12 µs · 4.1 KiB | 521 µs · 98 KiB | 13.5 ms · 14.5 MiB |
| `books` | 7 µs · 2.8 KiB | 305 µs · 75 KiB | 8.6 ms · 10.8 MiB |
| `search` | 5 µs · 2.3 KiB | 240 µs · 64 KiB | 8.7 ms · 9.1 MiB |
| `content`, one synthetic EPUB streamed and hashed | 245 µs · 57 KiB | 2.2 ms · 342 KiB | 173 ms · 178 MiB |

Each guest instance held 1,152 KiB of linear memory (mostly Rust's default 1 MiB stack), and the module is 129 KiB.

What this means:

- **The compiled engine is fast enough for a library plugin.** A real library call waits on the network for
  milliseconds. Adding 0.2 to 0.5 ms per call, and about 2 ms per book download, is small next to that. The interpreter
  is not fast enough: it allocates megabytes per call.
- **Most of the cost is the boundary, not the guest.** Each operation crosses it several times as JSON. `catalog` asks
  for the account, the series and one reading position per book. Some time also goes to the hop to the provider's own
  thread (about 0.1 ms: an earlier run without it measured `account` at 160 µs). Batching the host calls, or a
  binary encoding, would cut most of this.
- **Loading is the expensive part.** The first compiled load includes generating classes and warming Chicory's
  compiler. Per-reader isolation means one instance per reader, so compile each module once. The follow-ups cover this.

## Research questions

| Question from #94 | Answer |
|---|---|
| Can a Wasm runtime host the Component Model from the Kotlin server today? | No pure-JVM runtime does. Chicory and GraalWasm run core modules, and GraalWasm documents WASI preview 1 only. Chicory's issue for WASI preview 2 ([#673](https://github.com/dylibso/chicory/issues/673)) is closed with no support shipped. The only Java binding for Wasmtime ([kawamuray/wasmtime-java](https://github.com/kawamuray/wasmtime-java)) last released in October 2023 and calls itself a work in progress. Components need Wasmtime out of process. |
| Capability-based permissions | Each grant is a host function, and a module that imports anything else is refused. `network:<host>` becomes `upstream` bound to the plugin's declared service. `storage` and `catalog:read` become host functions scoped to the reader and the plugin. `text:read` is not a standing grant ([core boundary](core-boundary.md)). |
| Per-reader isolation | One instance per reader's install. Each has its own linear memory (about 1.1 MiB for this guest), and the host gives each its own storage. The spike's provider serves one instance. |
| Resource limits | Memory: a host cap on linear memory pages, whatever the module declares (tested). Time: a per-call limit that interrupts the guest's thread (tested on both engines). Cancellation: a cancelled caller interrupts the guest the same way. After an interruption or a trap, the next call gets a fresh instance. Chicory has no instruction metering, so CPU is bounded by wall time. Each call in progress holds one thread. |
| What plugin authors need | The library contract suite ran unchanged against the Wasm build, so the plugin kit's suites are the test harness. A Rust SDK crate should hide the ABI: about 220 of the sample's 540 lines are JSON handling and exports. A second language comes after the ABI is final. |
| First ports: Open Library, then Kavita | Not started; this spike migrates nothing. |

## Alternatives considered

| Option | Why not now |
|---|---|
| **Wasmtime as a sidecar process,** running real components with WIT bindings, WASI preview 2, fuel and epoch interruption | It's the full Component Model, and it's what we would use if components became required. But it means a native binary for every server platform, a second process to supervise, and every call crossing a process boundary on top of the Wasm boundary. Keep it as the fallback. |
| **Wasmtime in process through JNI** | The only binding is unmaintained (last release October 2023) and doesn't cover components. |
| **GraalWasm** (UPL) | It also runs core modules only, with WASI preview 1. It runs on the Truffle framework, which is far larger than Chicory, for no gain here. |
| **Chicory's interpreter only** | It needs no class generation at run time, but it's 5 to 80 times slower and allocates megabytes per call. |
| **WASI guests** (`wasm32-wasip1`) | WASI grants files, clocks and randomness that a library plugin doesn't need. A plain `wasm32-unknown-unknown` guest gets only what the host grants. |
| **Wait for components before building anything** | The contract suites, limits and permissions don't depend on the ABI. Building them on core modules now loses nothing when a component runtime arrives. |

## Licences

- Chicory is Apache-2.0. Its compiler uses ASM (BSD-3-Clause).
- Both are pinned in `gradle/libs.versions.toml` and used only by `services/plugin-host`.
- The Rust toolchain is used only to rebuild the sample guest, and is not a build dependency.

## First deliverable

The spike makes this plan concrete. The next step is to load third-party **library** plugins as Wasm modules.

**Blocked by:** [#95](https://github.com/StevenBuglione/wordperch/issues/95), so that `.wasm` packages arrive signed and
approved. It also needs the server to open library providers from plugins at all. Today `LibraryWiring` opens only the
built-in Kavita provider, and no issue tracks that yet.

**Acceptance criteria:**

- A registry package can carry a `.wasm` library plugin and its manifest. The owner approves its grants as for a JAR.
- The host compiles each module once, at install time, and instantiates it per reader. Instances never share memory.
- The `upstream` host function reaches only the hosts the manifest's `network:` grants name, under the same HTTPS,
  redirect, size and time rules as `PluginContextImpl.http`.
- Every call runs under the memory cap and time limit. Exceeding either fails that call only, with the contract's code,
  and the server keeps serving.
- A Rust crate, `wordperch-plugin`, hides the ABI. The Hello Library guest uses it, and the plugin kit's guide shows how.
- Open Library is ported and passes its own contract tests as Wasm.

**Verification:**

- The library contract suite against each Wasm plugin.
- A hostile-module test set: imports nothing granted, loops forever, grows memory without limit, returns malformed JSON,
  and asks for a host it wasn't granted.
- `WasmBenchmark` with its numbers compared to this record.
- `DeviceBundleTest` still green.

## Follow-ups

- **Compile once.** Check whether Chicory can reuse one compiled module across instances, or whether its build-time
  compiler can turn a module into classes when the plugin is installed. Then measure per-reader instantiation.
- **A cheaper boundary.** Batch host calls (for example, positions for a whole series at once) and consider a binary
  encoding generated from the WIT.
- **Generate the ABI from the WIT.** The WIT is written by hand today. Check it against the Kotlin contract with a
  test, or generate the JSON adapters from it.
- **Asynchronous host calls.** Host functions block the guest's thread while the host's suspend function runs. That
  is fine for one call at a time per instance, but it should use a bounded pool.
- **Revisit components** when Chicory or another JVM runtime supports them, or when a plugin needs WASI preview 2.
