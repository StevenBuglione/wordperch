# Rust development

The [Rust server](../v2.0/platform/rust-server.md) lives in the Cargo workspace at the repository root: `crates/`, `xtask/` and `Cargo.toml`. Build it with `tools/dev/cargo`, the same way Gradle runs through `tools/dev/gradlew`.

```sh
tools/dev/cargo build                 # the whole workspace
tools/dev/cargo nextest run           # tests, each in its own process
tools/dev/cargo clippy --all-targets
tools/dev/cargo xtask deps-check      # crate boundaries
bacon                                 # re-run check, clippy or tests on save (in the dev shell)
tools/dev/rust-gate                   # exactly what the main gate runs
```

## Toolchains

`flake.nix` pins two toolchains:

| Toolchain | Used for |
| --- | --- |
| **Development**: nightly `2026-11-13` | Day-to-day work. It is the exact rustc that forge's backend plugin is built against, and it includes the Cranelift backend, rust-analyzer, the `wild` linker, bacon, watchexec, systemfd and cargo-sweep. |
| **Shipping**: stable `1.100.1` | Clippy, tests and the release build in the gate, and every binary that ships. |

**How `tools/dev/cargo` gets the toolchain**
- **With Nix.** It enters the development shell once and caches the environment until `flake.nix` or `flake.lock` changes. A profile link keeps that toolchain from being garbage-collected.
- **Without Nix.** It uses rustup with `rust-toolchain.toml`.
- **Flake copies.** `tools/dev/rust-flake` stages only the flake and the Rust sources, so Nix never copies the whole checkout into the store.

## Fast development builds

**Backends.** `tools/dev/cargo` tries three in order:

| Backend | What it is |
| --- | --- |
| `forge` | forge's own code generator and its shared, content-addressed store. A new worktree reuses every crate it has already compiled. |
| `cranelift` | rustc's Cranelift backend for workspace crates. Dependencies keep LLVM; see `.cargo/cranelift.toml`. |
| `llvm` | The standard compiler. |

**Falling back**
- The wrapper moves to the next backend only when the compiler itself fails: a signal, an internal compiler error, a forge backend crash, or a crate that failed without any diagnostic.
- A normal compile error or a failing test is reported once and never retried.
- Each fallback is written to `~/.cache/wordperch/rust-fallbacks.log`.
- To choose one backend and turn the fallback off, set `WP_RUST_BACKEND=forge|cranelift|llvm`.

**Other speed settings**
- Every development build uses `-Zthreads=8`, shared generics and the `wild` linker.
- The `dev` profile keeps line tables only.
- Dependencies are built once at `opt-level = 2`.
- `workspace-hack` (cargo-hakari) gives every dependency one feature set, so building one crate never rebuilds tokio or serde with other features. After changing dependencies, run `tools/dev/cargo hakari generate`.

## Build folders and disk space

Intermediate files live outside the checkout, under `RUST_BUILD_ROOT`. Each worktree gets one folder per backend there, plus forge's home and store. Only final binaries land in `target/`.

**Settings.** Set the location in `~/.config/wordperch/rust.env`, which stays out of Git:

```sh
RUST_BUILD_ROOT=/storage/wordperch-rust   # default: ~/.cache/wordperch/rust
RUST_FORGE_STORE_MAX=60G                  # forge store cap
RUST_MIN_FREE_GB=20                       # refuse to build on a fuller disk
```

**Automatic upkeep.** Once a day, `tools/dev/cargo` prunes:
- build folders older than 14 days;
- forge's store, above its cap or older than 21 days.

`tools/dev/task finish` removes the finished worktree's folders.

**Commands**
- `tools/dev/cargo prune` prunes now.
- `tools/dev/cargo where` shows the folders.

**Machines with small disks.** Point `RUST_BUILD_ROOT` at a large disk, and keep the forge store on the same filesystem, so forge can hard-link instead of copying.

## What ships

`nix build "$(tools/dev/rust-flake source)#wordperch-server"` builds the server with stable LLVM, fat LTO and one codegen unit (crane, with the dependency layer cached in the Nix store). Neither forge nor nightly is ever involved.

`tools/dev/rust-gate` runs, in order:

1. `cargo fmt --check`
2. `xtask deps-check`
3. `clippy -D warnings`
4. nextest
5. doctests
6. `cargo deny`
7. `hakari verify`
8. the release build

`tools/dev/flutter-gate` runs it, so the main gate checks every `main` commit on the builder.

**Builders without direct internet.** A builder that gets its downloads through `tools/dev/remote`'s relay can't use Nix, because its Nix daemon doesn't see the relay. On these machines, run `tools/dev/remote run <machine> -- python3 tools/dev/builder-setup --rust` once. It installs the same stable toolchain and cargo tools with rustup, in the user's home. The gate there builds the release with `cargo build --release` instead of Nix.

## The contract and the Dart client

The API contract is generated. Never edit `contracts/v2/setup.openapi.json` or `apps/flutter/lib/data/api/*.g.dart` by hand.

1. Change or add the wire types in `crates/wordperch-api/src/types/` and the operation in `crates/wordperch-api/src/operations/`. Doc comments become descriptions. `#[wire(...)]` adds what serde can't say: `optional`, `nullable`, `format`, `pattern`, lengths, ranges, `default`, or a whole `schema = "..."` for a shape the derive doesn't model. A paired display's access goes in the operation's `display` field.
2. Run `tools/dev/cargo xtask contract` to write the contract, then `tools/dev/cargo xtask dart` to write the Dart client.
3. `tools/dev/rust-gate` checks both files byte for byte.

The Dart client has three parts:
- `operations.g.dart`: the `Operation` table, `forDisplay`, `operationFor` and the `WebSocketRoute` paths.
- `models.g.dart`: an immutable class with strict `fromJson`/`toJson` for every schema. A tagged union (`oneOf` with a `discriminator`) becomes a sealed class whose `fromJson` picks the variant by its tag. The variants extend it and write their tag themselves.
- `calls.g.dart`: `ApiCalls`, a typed method per operation, `decodeReply` and `decodeStreamLine`.

**Streams.** An operation that replies `application/x-ndjson` gets a `Stream` of its item model. It reads the reply through `Api.lines` in `lib/data/json_lines.dart`, which stays hand-written transport policy. `Api.lines`:
- splits UTF-8 lines and skips blank ones;
- caps each line at 1 MiB, or `lineLimit`, and the whole reply at `limit`;
- ends a read that stays silent for 90 seconds;
- bounds the whole read with `requestTimeout`.

Completing `cancellation`, or cancelling the subscription, aborts the request. A line that doesn't match the contract arrives as its own `ApiFailure(502, 'invalid_response')` error event, and the stream goes on. Each caller decides what such a line means. The AI task feed skips it. A study read treats it as an unchecked study. The server's keep-alive pings are ordinary `ping` events: the feed counts them as a sign that the connection is alive.

**WebSockets.** OpenAPI can't describe a WebSocket, so the contract lists them under `x-wordperch-websockets`, by path. Each entry has:
- an `id`;
- a `summary`;
- the `origin` rule;
- `client` and `server`, references to tagged unions of the JSON text messages each side sends;
- `binary`, what binary frames hold.

Describe one with a `WebSocket` in `crates/wordperch-api/src/operations/`, and its messages as unions whose schema `wire::tagged` builds, as `types/voice.rs` does. `cargo xtask contract --equivalent` ignores the extension and the schemas only it uses.

**Checking real replies.** `tests/integration/flutter_contract.py` records every JSON reply of the Dart probe against a disposable Kotlin server. `tool/wire_check.dart` then decodes each one with its generated model, so the contract stays true to what the server sends. Set `WORDPERCH_WIRE_LOG` to a file to record the replies of any integration script that uses `kavita_contract.WordPerch`.

## WordPerch Preview

`tools/release/preview` builds, switches and verifies the numbered Preview builds that every milestone ships, for the web PWA and the BRAVIA app:

```sh
tools/release/preview status
tools/release/preview update --web --tv            # next build from HEAD, which must be on origin/main
tools/release/preview update --server rust         # from M3: the Rust server in front of the Kotlin one
tools/release/preview verify --checkout
tools/release/preview check web chromium webkit
tools/release/preview check tv restart navigate
tools/release/preview rollback
tools/release/preview install-tv                    # finish the TV step if an update stopped before it
```

An update does these steps in order:
1. Stages the commit with the Preview identity.
2. Signs the TV app with the existing Preview key. It never creates a new key.
3. Records the build's hashes and source trees.
4. Stops the Preview and takes a verified database backup.
5. Switches `current`.
6. Starts the Preview again, rolling back by itself if it doesn't come up.
7. Updates the TV app in place, under the `bravia` lock. The TV refuses while its screen is off or another app is in use. The web checks still run, and `install-tv` finishes the step later.
8. Checks both browsers and the TV. Every check runs even if one fails, and any failure is reported at the end. The build stays live: rerun the check, or roll back.

It never touches the household install or the regular TV app. Private material stays in the Preview folder, along with its machine settings in `preview.env`.
