# Rust architecture

The server is a modular monolith: one binary, built from crates that each own one part of the product and reach the others only through contracts. The architecture tests in [`crates/architecture`](../../crates/architecture) and the lint ratchet hold every rule below in the gate, so a change that breaks one fails before it reaches `main`.

## Layers

Every crate declares its layer in `[package.metadata.wordperch] layer = "..."`.

| Layer | What it holds | It may depend on |
|---|---|---|
| `platform` | Building blocks with no product rules: `core` (including the `Db` and `Pool` traits), `store`, `crypto`, `content`, `content-helper`, `openui`, `wire-derive`, `contract`, `agents`, `net`, `artifacts` | other platform crates |
| `api` | One crate per domain, `crates/<domain>-api`: its traits, value types and failures, plus a `contract` feature with the tests every implementation must pass | other api crates and `core`. Never an IO crate: rusqlite, tokio, reqwest, hyper, axum, wasmtime, bollard or `store` |
| `domain` | The implementation, `crates/<domain>` | its own api crate, other api crates and platform crates. Never another domain crate |
| `adapter` | `http`, the way in | api and platform crates. Never a domain crate, except in its own tests |
| `root` | `server`: `lib.rs` names the implementation of every trait in one `Wired` type, and `main.rs` is the command line. `manager-cli`: the command line of [the server manager](../v2.0/platform/server-manager.md) | anything. Nothing depends on it |
| `tooling` | `testkit`, `conformance`, `architecture`, `xtask` and [`tools/board`](board.md) | anything, as dev-dependencies. Never shipped |

A domain's tests may use `testkit` and `store`'s testing support, but never another domain. Third-party crates are confined too: axum to the adapters and the root, wasmtime to `plugins`, bollard to `agents`, pdfium and unrar to the content helper, rmcp to `mcp`, the domain that serves the WordPerch MCP tools, and tar and zstd to `manager`.

## The service pattern

A domain's api crate declares traits generic over the database, `D: Db`. Their methods are associated functions with no `self`, which take borrowed inputs and return `Result<T, D::Failure>`:

```rust
pub trait Queue<D: Db> {
    fn submit(db: &D::Conn, job: Submission<'_>, now: i64) -> Result<String, D::Failure>;
}
```

The domain crate implements them on a zero-sized type. Each method is an `#[inline]` call to the function that does the work. The adapter is generic over `Services`, which has one associated type per trait, and calls `S::Jobs::submit(tx, ...)` inside the same transaction closure as before. The root sets `type Jobs = wordperch_jobs::Jobs;` on `Wired`, the only place the concrete types are named.

This costs nothing at run time. Every call is resolved at compile time and inlined, so there are no boxes, no vtables and no extra clones. The handlers are monomorphised once, in `server`.

A domain that keeps state (an account store, a task list, a running session) declares a host trait with `&self` methods and an associated type for it in a `Hosts` trait. `intelligence-api` is the largest example. A domain that needs another domain declares what it needs as an associated type of its own `Config` trait, and the root fills it in.

Async trait methods return `impl Future<Output = ...> + Send`. `async-trait` is banned because it boxes every call. Existing `dyn` code for network-bound providers stays as it is.

## What the gate rejects

- **Layers and boundaries** (`tests/boundaries.rs`, `tests/rules.rs`, `tests/confinement.rs`): a dependency that crosses the table above, a member without a layer, workspace lint settings or edition 2024, and a banned crate (`async-trait`, `lazy_static`, `once_cell`, `openssl`).
- **Contracts** (`tests/public_api.rs`): every api crate's public surface is snapshotted in `public-api.txt`, and a change fails until the snapshot is updated with `UPDATE_PUBLIC_API=1`. Every api crate that has an implementation ships a `contract` feature, and the implementation runs it in `tests/contract.rs`.
- **Comments** (`cargo xtask comments`): none in Rust, Dart, Kotlin or Swift.
- **Sources** (`tests/sources.rs`): no file over 600 lines; no `pub use` glob; no process launcher outside the content helper, the Podman service and the server manager's `host.rs`; no SQL in `http` except in its test modules, enforced by `crates/http/clippy.toml`.
- **Lost files** (`tests/whole.rs`): a Rust file in `crates`, `plugins`, `programs` or `xtask` that no crate has. The test reads the sources and follows each target through `mod`, `#[path]` and `include!`, and takes the plugin templates as the crates they become. A merge once dropped three `mod tests;` lines, and those tests stopped running without a failure. There is no list of exceptions: bring the line back, or delete a file nobody needs.
- **The server manager** (`tests/manager.rs`): `manager` and `manager-api` print nothing, read no terminal and never exit. `manager-cli` does.
- **Lints** (`cargo xtask lints`): the workspace lint set, with `pedantic` and the restriction lints in `Cargo.toml`. A lint is silenced only by `#[expect(lint, reason = "...")]`, which fails once nothing needs it. `tests/sources.rs` refuses an inner `#![allow]`, which clippy's `allow_attributes` does not check, except `dead_code` in a test support module that several test files share.

### Coverage floors

Every `domain` and `api` crate keeps at least the line coverage recorded for it in `tools/dev/coverage-baseline.json`, as a whole percentage. `tools/dev/rust-gate coverage` builds the workspace so that it counts the lines its tests run, runs the tests once and fails when a crate is below its floor or has none. This is a second build and a second run of the tests, so `tools/dev/rust-gate` leaves it out. `tools/dev/main-gate` runs it once a day, on the first commit that passes everything else. A drop fails that commit and each one after it until the floors hold again. To run it yourself:

```bash
tools/dev/remote run builder -- tools/dev/rust-gate coverage
```

The number is the share of lines in the crate's `src` that any test in the workspace runs. A test that fails in this build is named, and the floors are still checked: the gate's own run of the tests judges them. Files named `tests.rs` or `*_tests.rs` and files in a `tests` folder don't count. A crate that only declares types and traits has no lines to count, so it needs no floor until it gets some.

A floor may only rise. `tools/dev/ratchet` refuses a lower one, in the gate and before every push. When a change drops a crate below its floor, add the missing tests. For a new crate, or after adding tests worth keeping, put the whole number the command prints in the baseline. A few lines run only when a test has to wait, so measure twice and use the lower number. Where the gate runs on your own machine, `--raise` writes the file for you: it lifts floors, adds new crates and never lowers one.

The coverage tools come only from the Nix shell. A builder without Nix prints `COVERAGE NOT MEASURED`. A machine with Nix never skips the check: it fails if the tools are missing or the machine is set up for rustup.

### Plugins and the SDK

The plugins, their SDK and its command-line tool are a separate Cargo workspace, [`plugins/`](../../plugins), because they build for WebAssembly. They follow the server's rules, and the same gate steps check them:

- **Lints:** `plugins/Cargo.toml` carries the server's lint tables line for line. The one difference is `unsafe_code`, which is `deny` instead of `forbid` because the generated component exports need it. `tests/plugins.rs` fails if anything else uses it. `cargo xtask lints` checks the whole workspace natively, then again for WebAssembly, so code only a guest compiles is linted too. The limits come from the root `clippy.toml` and `rustfmt.toml`. A plugin can't bring its own.
- **Settings and dependencies** (`tests/boundaries.rs`): the same edition, `publish = false`, lint opt-in and banned crates. `cargo deny` runs on both workspaces.
- **Sources:** the comment, file size, glob and lint-silencing rules cover every tracked Rust file.
- **The SDK's surface** (`tests/public_api.rs`): `plugins/sdk/rust/public-api.txt` changes only on purpose, like a contract crate's.
- **Isolation** (`tests/plugins.rs`): a plugin uses the SDK's imports for files, network and time, never the standard library's.
- **New plugins:** the Cargo.toml `tools/plugin-kit/new` writes opts in to the workspace lints. One made elsewhere gets a copy of them.

Every rule holds with no exceptions. No finding in either Rust workspace is listed in a baseline or an allowlist: `cargo xtask lints` fails on any finding, and the size and glob checks fail on any file. Fix a finding, or silence a single one with `#[expect(lint, reason = "...")]` where the code is right and the lint can't tell. For example, a serde helper must take its field by reference, or a wait runs on a thread of its own. A lossy number conversion goes through `wordperch_core::numeric`, the one place an `as` cast is written.

## Adding a domain

Run `tools/dev/cargo xtask new-domain <name>`. It creates `crates/<name>-api` with a trait and its contract, and `crates/<name>` with an implementation that runs the contract in `tests/contract.rs`, both in the right layers. Then run the commands it prints: `hakari generate`, the architecture tests with `UPDATE_PUBLIC_API=1` to write the first public-API snapshot, and the new crate's tests. Grow the trait and its contract together. When `http` needs the domain, add an associated type to `Services` in `crates/http/src/lib.rs` and set it on `Wired` in `crates/server/src/lib.rs`.

Rationale lives here and in tests, not in comments.
