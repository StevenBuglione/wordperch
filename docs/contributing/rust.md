# Rust development

The [Rust server](../v2.0/platform/rust-server.md) lives in the Cargo workspace at the repository root: `crates/`, `xtask/` and `Cargo.toml`. It is the only server. Build it with `tools/dev/cargo`.

```sh
tools/dev/cargo build                 # the whole workspace
tools/dev/cargo nextest run           # tests, each in its own process
tools/dev/cargo clippy --all-targets
tools/dev/cargo xtask deps-check      # crate boundaries
bacon                                 # re-run check, clippy or tests on save (in the dev shell)
tools/dev/rust-gate check             # what the main gate runs, without the shipping build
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
- build folders whose worktree no longer exists (each folder records its worktree in `.worktree`);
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
3. `xtask contract --check` and `xtask dart --check`
4. `xtask sql-check`: every SQL statement in the server's code is prepared against a freshly migrated database
5. `clippy -D warnings`
6. nextest
7. doctests
8. `cargo deny`
9. `hakari verify`
10. the release build

`tools/dev/flutter-gate` runs it, so the main gate checks every `main` commit on the builder.

`tools/dev/rust-gate check` stops before the release build. Use it in a task lane before handing work over: the main gate builds what ships for every `main` commit anyway.

The comparison's binaries (`rust-gate conformance` and `conformance-build`) use the `gate` profile: release optimisation without fat LTO and one codegen unit, which only the shipped binary needs. In the main gate the comparison (two Rust servers, `--compare rust,rust`) is a lane of its own. It starts as soon as these binaries and the reader exist, while the Rust checks and the shipping build still run. `tools/dev/rust-gate compare-kotlin` compares Rust with the archived Kotlin server on demand.

**Builders without direct internet.** A builder that gets its downloads through `tools/dev/remote`'s relay can't use Nix, because its Nix daemon doesn't see the relay. On these machines, run `tools/dev/remote run <machine> -- python3 tools/dev/builder-setup --rust` once. It installs the same stable toolchain and cargo tools with rustup, in the user's home. The gate there builds the release with `cargo build --release` instead of Nix.

## Encryption vectors

`wordperch-crypto` must read and write every encrypted value exactly as the Kotlin server did. `tests/fixtures/crypto/vectors.json` proves it. It holds:
- throwaway Tink keysets made by the Kotlin code;
- ciphertexts for each use of the installation key;
- a vault data key and secrets sealed by `CredentialVault` itself;
- token verifiers, webhook signatures and the other digests;
- a `rust` section of values the crate made.

The crate's tests open and check every vector. Until M10, `CryptoVectorsTest` also opened every vector in Kotlin, including the `rust` ones. No test reads a real key.

The Kotlin vectors are frozen since M10. To make them again, run the first step in a checkout of the [archived Kotlin server](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7) (`KOTLIN_SERVER` in `tests/integration/kotlin_server_archive.py`) and copy the file back, then run the second step here. The second step must follow the first, because the Kotlin step makes new keys.

```sh
tools/dev/gradlew -q :services:server:test --tests 'wordperch.server.CryptoVectorsTest' -Pwordperch.test.writeCryptoVectors=true
tools/dev/cargo nextest run -p wordperch-crypto --run-ignored only write_rust_vectors
```

The first command writes the Kotlin vectors and then fails, because the new file has no `rust` section yet. Then run `tools/dev/cargo nextest run -p wordperch-crypto` without the flags. It must pass.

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

**Checking real replies.** `tests/integration/flutter_contract.py` records every JSON reply of the Dart probe against a disposable server. `tool/wire_check.dart` then decodes each one with its generated model, so the contract stays true to what the server sends. Set `WORDPERCH_WIRE_LOG` to a file to record the replies of any integration script that uses `kavita_contract.WordPerch`.

## Conformance and comparison

`crates/wordperch-conformance` says what any WordPerch server must do, through HTTP only. Each scenario runs against a disposable install, and every reply is checked against the contract's JSON Schemas as it arrives. A field the server sends as `null` that the contract forbids, a status the contract doesn't list, or a `/api/` route the contract doesn't have is a failure. The scenarios cover:

- health, refusals and their `{code}` shape, cross-site writes, accounts, catalog and search, opening a book, bookmarks, owner pages and sessions;
- for accounts and sign-in (M4, `src/suite/`):
  - the claim route's refusals in order, and recovering the owner, which ends every owner session (`recovery.rs`);
  - a reader cookie deciding before the owner's, signing out, and `capabilities` (`principals.rs`);
  - a TV's whole pairing, then its removal, its own sign-out and a cancelled code (`pairing.rs`);
  - Kavita password sign-in, invitations and their refusals and limit, and the setup checklist (`admission.rs`);
  - the owner's and a reader's API keys, including the key limit and a key refused on key management (`keys.rs`);
  - last, the `reader-sign-in` bucket running out (`limits.rs`).

```bash
python3 tests/integration/conformance.py                         # the suite against the Rust server
python3 tests/integration/conformance.py --compare rust,rust --oidc  # two servers, as the main gate runs it
python3 tests/integration/conformance.py --load 30 --workers 8   # latency, throughput and memory, as JSON
tools/dev/rust-gate compare-kotlin                                # against the archived Kotlin server, on demand
```

Only the archived Kotlin server needs a JDK (`nix shell nixpkgs#jdk17 -c ...` on the workstation).

- **Servers.** `tests/integration/serve.py` prepares the same synthetic install as `flutter_contract.py` (the Kavita stand-in, an owner, a reader, a prepared book) with the Rust server's own commands and migrations, so both sides start from one install. It stops that server, copies the state with SQLite's backup API, starts each requested server on its own copy, and writes a descriptor. Apart from their ports, state folders and recovery codes, the servers of a pair are identical. Use it directly to drive servers from another tool. The descriptor holds:
  - `servers`: each server's `origin`, `database`, `pid`, `startup_ms`, and a `recovery_code` from that server's own `admin recover`, run against its own copy before it starts;
  - `owner_cookie`, `reader_cookie` and `book`, the prepared owner, reader and book;
  - `kavita` and `kavita_accounts`: the stand-in's address and its accounts, `reader` (the prepared reader's) and `other` (not a reader yet), each with a `key`, a `username` and a `password`. The stand-in answers Kavita's `POST /api/Account/login` with the account's key, or 401;
  - `reader_admission`: `open` or `closed`. `--reader-admission closed` starts the servers without `WORDPERCH_ALLOW_READER_ADMISSION`, so a new account needs an invitation. `conformance.py` uses `closed` unless told otherwise, as a household runs;
  - `expired_invitation`: an invitation for the account `lapsed`, written into the prepared state an hour past its expiry.
- **Comparison.** `--compare` runs each scenario on both servers in turn, then compares their replies request by request and their databases table by table.
  - Identifiers made during the run are numbered in order of first appearance; identifiers from the shared copy stay as they are.
  - Times are replaced by keys and columns that name a time, `expiry` included.
  - Encrypted or random values are compared by presence only: ciphertexts, nonces, verifiers, digests and key hints. Random blobs keep their length.
  - Secrets in replies are masked: 43-character tokens, `wpk_`, `wpa_` and `wpt_` keys, and the 8-character pairing `code`. Error codes such as `{"code":"owner_exists"}` are never masked.
  - Headers are compared too, every value in order, so a header sent twice must be sent twice: `Set-Cookie` with its value masked and its attributes kept, `Cache-Control`, `X-Content-Type-Options`, `Content-Type`, `Content-Security-Policy`, `Location` with random query values (`state`, `nonce`, `code_challenge`, ...) masked, `Retry-After` (seconds masked, as they count down), `X-RateLimit-Limit` and `-Remaining`, `X-RateLimit-Reset` (masked), and `Vary` in any order. `Date`, `Connection` and `Transfer-Encoding` are ignored; instead of `Content-Length`, a body that isn't JSON is compared byte for byte.
  - Flyway's history and FTS shadow tables are skipped.

  The main gate runs `--compare rust,rust --oidc`, plus the fresh pair, through `tools/dev/rust-gate conformance`: two Rust servers, so a reply that changes from run to run shows up. `tools/dev/rust-gate compare-kotlin` runs `--compare kotlin,rust --oidc` against the Kotlin server built from the archive, for a question about how Kotlin behaved.
- **Rate limits.** Each bucket is one installation-wide window per server process, so a scenario that calls a limited route first makes room in the window. When a window is within 20 seconds of its end, or has too little room left, both servers of a comparison wait for their own window to end. The first server decides, so both count from the same point. The `reader-sign-in` scenario runs last, because it leaves that bucket empty for up to a minute.
- **OpenID Connect.** With `--oidc`, `serve.py` starts one OIDC stand-in (`tests/integration/oidc_provider.py`) on loopback, shared by every server, and sets it up on each the way an owner does in Admin (`PUT /api/v2/admin/sign-in`). The stand-in uses only Python's standard library. It signs RS256 ID tokens and back-channel logout tokens with a fixed test key kept in the file, so it must never be used for anything real. Its authorization endpoint signs in the configured test user without a prompt, and its token endpoint checks PKCE and rotates refresh tokens. A test controls it through `{issuer}/control`: it chooses the next user, makes the token endpoint fail, revokes refresh tokens, expires tokens and mints logout tokens. The descriptor then has an `oidc` entry, and the `oidc:` scenarios run. They cover the owner's sign-in settings, the browser round trip (followed by hand, with each cookie's attributes and each `Location` checked), linking, and back-channel logout. Without `--oidc` they are skipped. They make about 40 calls to the 60-a-minute `oidc-sign-in` bucket on each server.
- **Load.** `--load` cycles a reader's read routes from several workers after one warm-up pass and reports each route's p50, p95 and p99, requests per second, start-up time, and the resident memory of the server's whole process tree (a server and its children count as one). The Kotlin baseline is in [rust-baseline.md](../v2.0/platform/rust-baseline.md).
- **Contract coverage.** The contract is generated from the Rust wire types, and `cargo xtask contract --check` refuses a stale one. It replaced Kotlin's `ContractCoverageTest` in M10, which also checked nulls: Ktor writes every property, so a schema had to allow `null` wherever the Kotlin property was nullable.

## Storage

`crates/wordperch-store` opens the SQLite database in the format the Kotlin server left.

- **Connections.** Each connection gets the settings the Kotlin store set: foreign keys on, a 5-second busy timeout and the WAL journal. Reads use a small pool of `query_only` connections. Writes use one connection, one `BEGIN IMMEDIATE` transaction at a time. Keep writes short: a write that waits longer than the busy timeout fails with `storage_unavailable`.
- **Migrations.** `build.rs` embeds the Flyway migrations in `crates/wordperch-store/migrations`, moved from the Kotlin server in M10 with their names and bytes unchanged, so Flyway's checksums stay the same. Since M10 Rust runs them and writes Flyway's history as Flyway does. `Store::verify` checks `flyway_schema_history` against the embedded files, using Flyway's checksums, and refuses a database from a newer build. A new migration needs no Rust code: add the file to `crates/wordperch-store/migrations` and extend the frozen store fixtures as described below.
- **Proof against Kotlin.** `FlywayHistoryFixtureTest`, in the archived Kotlin server, migrated a temporary database with the real Kotlin `Store` and wrote these fixtures from what Flyway wrote and what a Kotlin connection reported:
  - `tests/fixtures/store/flyway-history.json`, every history row with its checksum;
  - `tests/fixtures/store/connection-pragmas.json`, the connection settings;
  - `tests/fixtures/store/flyway-table.json`, Flyway's history table and index as it creates them on SQLite, and every column of every row it writes (`installed_by` is empty; `installed_on` and `execution_time` are recorded by type and shape);
  - `tests/fixtures/store/schema.json`, the whole schema Flyway migrates an empty database to, the file's own settings, and a digest of the schema after each migration of `UpgradeContinuityTest`'s walk.

  The crate's tests compare its checksums, its connections and the schema its embedded migrations make, step by step, with the same files. After adding a migration, or updating Flyway or the SQLite driver, write the fixtures again:

  ```sh
  WORDPERCH_WRITE_STORE_FIXTURES=1 tools/dev/gradlew :services:server:test \
    --tests 'wordperch.server.install.FlywayHistoryFixtureTest' --rerun
  ```

  `-Pwordperch.test.writeStoreFixtures=true` does the same as the variable.

  That command needs the Kotlin server, retired in M10: run it in the archived commit (`tests/integration/kotlin_server_archive.py`). The fixtures are Flyway's own records up to V84 and stay frozen. No writer exists for a migration added after the retirement, which only Rust ever applies: in the commit that adds the migration, extend `flyway-history.json`, `flyway-table.json` and `schema.json` by hand with the row the Rust runner writes (its checksum is `wordperch_store::migrations()`'s) and the schema it migrates to. A writer for this is a follow-up.
- **Backups.** `wordperch_store::snapshot` writes and verifies the backup folder Kotlin's `backup create-with-originals` writes. `tests/fixtures/store/backup-manifest-*.json` are manifests as Kotlin writes them, byte for byte. `BackupRecoveryTest` checked that Kotlin wrote each one so, and the crate's tests check that Rust does.

## Server map

[`wordperch-server`](../../crates/wordperch-server/src/main.rs) is the entry point for the server, its `admin`, `backup`, `plugins` and `agents` commands, and the notification relay. It serves the Flutter web reader at `/reader/` and the [v2 API](../../contracts/v2/setup.openapi.json) under `/api/v2/`, both beneath a configured base path. [`wordperch-http`](../../crates/wordperch-http/src/api) holds the routes, one module per area with the table in `api/mod.rs`; the crates below hold the rules and the storage behind them. `cargo xtask deps-check` keeps their boundaries. The retired Kotlin server's map is in its [archived README](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/README.md).

| Concern | Source |
| --- | --- |
| Installation, owner, first-run setup and HTTP behaviour | [main.rs](../../crates/wordperch-server/src/main.rs), [setup](../../crates/wordperch-http/src/api/setup.rs), [owner](../../crates/wordperch-http/src/api/owner.rs), [household](../../crates/wordperch-accounts/src/household.rs), [fallback](../../crates/wordperch-http/src/api/fallback), [decision record](../v2.0/platform/household-setup.md) |
| OpenID Connect sign-in and per-reader permissions | [oidc](../../crates/wordperch-accounts/src/oidc), [permissions](../../crates/wordperch-accounts/src/permissions.rs), [readers](../../crates/wordperch-http/src/api/readers.rs) |
| Reader sessions, Kavita access, catalogue sync, and EPUB, [PDF](../v2.0/platform/pdf-reading.md), [comic](../v2.0/platform/comic-reading.md), [KEPUB and FB2](../v2.0/platform/ebook-formats.md) import | [reader](../../crates/wordperch-accounts/src/reader.rs), [wordperch-kavita](../../crates/wordperch-kavita), [catalog](../../crates/wordperch-library/src/catalog), [wordperch-content](../../crates/wordperch-content), [wordperch-content-helper](../../crates/wordperch-content-helper) |
| Positions, notes, highlights, study and paired TV sessions | [wordperch-reading](../../crates/wordperch-reading), [notes](../../crates/wordperch-library/src/notes.rs), [wordperch-study](../../crates/wordperch-study), [reading rules](../../crates/wordperch-domain/src/reading), [tv](../../crates/wordperch-http/src/api/tv.rs) |
| Ask, Intelligence, provider calls and agent sandboxes | [wordperch-intelligence](../../crates/wordperch-intelligence), [wordperch-agents](../../crates/wordperch-agents), [wordperch-openui](../../crates/wordperch-openui) |
| Library providers | [contract](../v2.0/platform/library-provider.md), [Kavita provider](../../crates/wordperch-kavita), [native protocol](../v2.0/platform/library-protocol.md) and its [client](../../crates/wordperch-library-protocol) |
| Other reading apps over OPDS, with per-reader app passwords | [wordperch-opds](../../crates/wordperch-opds), [passwords](../../crates/wordperch-accounts/src/reading_apps.rs), [decision record](../v2.0/platform/opds.md) |
| Readers' own AI agents over MCP, with per-reader agent tokens | [wordperch-mcp](../../crates/wordperch-mcp), [tokens](../../crates/wordperch-intelligence/src/agent_tokens.rs), [decision record](../v2.0/platform/mcp.md), [connecting an app](../v2.0/platform/mcp-clients.md) |
| Scripts' API keys: scopes, library limits, expiry and the request log | [keys](../../crates/wordperch-accounts/src/keys.rs), [script_keys](../../crates/wordperch-http/src/api/script_keys.rs), [decision record](../v2.0/platform/api-keys.md) |
| Readers' automations and push | [wordperch-notify](../../crates/wordperch-notify), [decision record](../v2.0/platform/automations.md) |
| Home's curated rows and the household edition | [home](../../crates/wordperch-library/src/home), [decision record](../v2.0/platform/home-rows.md) |
| Plugins: the WebAssembly host, views and signed registries | [wordperch-plugins](../../crates/wordperch-plugins), [routes](../../crates/wordperch-http/src/api/plugins), [views](../v2.0/platform/plugin-ui.md), [registries](../v2.0/platform/plugin-registry.md), [publisher guide](../v2.0/platform/plugin-publishing.md) |
| Lending, offline reading, fonts and shelves | [loans](../../crates/wordperch-library/src/loans.rs), [offline](../../crates/wordperch-library/src/offline.rs), [fonts](../../crates/wordperch-library/src/fonts.rs), [shelves](../../crates/wordperch-library/src/shelves.rs); [lending](../v2.0/platform/lending.md), [offline](../v2.0/platform/offline.md), [fonts](../v2.0/platform/reader-fonts.md), [shelves](../v2.0/platform/shelves.md) |
| Reading statistics, series volumes and large libraries | [stats](../../crates/wordperch-reading/src/stats.rs), [browse](../../crates/wordperch-http/src/api/browse.rs), [search](../../crates/wordperch-library/src/catalog/search.rs); [statistics](../v2.0/platform/reading-stats.md), [volumes](../v2.0/platform/series-volumes.md), [large libraries](../v2.0/platform/large-libraries.md) |
| Readers' secrets: library accounts and AI keys | [vault](../../crates/wordperch-accounts/src/vault.rs), [wordperch-crypto](../../crates/wordperch-crypto), [decision record](../v2.0/platform/credential-vault.md) |
| Jobs, database backup and restore | [wordperch-jobs](../../crates/wordperch-jobs), [snapshot](../../crates/wordperch-store/src/snapshot.rs), [writes](../../crates/wordperch-store/src/writes.rs), [commands](../../crates/wordperch-server/src/commands.rs) |
| Storage and migrations | [wordperch-store](../../crates/wordperch-store), [migrations](../../crates/wordperch-store/migrations) |

Preserve reader and edition scope across routes and storage. `wordperch-domain` defines the reading anchors and study rules both sides of the API use. For a persistent change, add a migration to [`crates/wordperch-store/migrations`](../../crates/wordperch-store/migrations) numbered above every one on `main` (the pre-push hook refuses a lower one), and never change an applied one: installed databases carry its Flyway checksum. Older libraries can contain imported vault notes and receipts. The notebook still reads those notes, and account deletion must clean up their records.

Build with `tools/dev/cargo build --release -p wordperch-server -p wordperch-content-helper`; the command is `target/release/wordperch`. Use the [sample stack](README.md#run-a-sample-library) for a local browser and Kavita, or [Compose](../../deploy/README.md) for an isolated installation.

## WordPerch Preview

`tools/release/preview` builds, switches and verifies the numbered Preview builds that every milestone ships, for the web PWA and the BRAVIA app:

```sh
tools/release/preview status
tools/release/preview update --web --tv            # next build from HEAD, which must be on origin/main
tools/release/preview update --server rust         # the Rust server built from the same commit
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
5. Rehearses the new server on a private copy (D11): the new server restores that backup into a temporary folder inside the Preview folder, which migrates it, then starts on it in a user and network namespace with only loopback, without Kavita, key or plugins, waits for `/health/ready` and stops. The copy is deleted and nothing from it is printed. A failure switches nothing, leaves the server's output in `build/rehearsal-N.log` and restarts the current build.
6. Switches `current`.
7. Starts the Preview again, rolling back by itself if it doesn't come up.
8. Updates the TV app in place, under the `bravia` lock. The TV refuses while its screen is off or another app is in use. The web checks still run, and `install-tv` finishes the step later.
9. Checks both browsers, and the TV only when this update installed it (`--tv`). Every check runs even if one fails, and any failure is reported at the end. The build stays live: rerun the check, or roll back.

The TV is in the household: an update without `--tv` never touches it, and every TV step (`--tv`, `install-tv`, `check tv`) refuses before 8 a.m. Eastern. Set `WORDPERCH_TV_ANY_HOUR=1` only when the owner has asked for a TV step at that hour.

From M9, `--server rust` also copies the committed WebAssembly plugins the Preview runs (Open Library, `plugins/open-library/openlibrary.wasm`) from the commit into the release's `plugins` folder. Between steps 5 and 6, with the Preview stopped, the new server's `wordperch plugins install` puts each one in the Preview's plugins folder and approves exactly the permissions it requests (Open Library: `library:read`, `network:openlibrary.org` and `storage`). It leaves a package already installed with those grants alone (so a plugin the owner turned off stays off), and never removes a JAR: an old `openlibrary.jar` stays in the folder for a rollback to Kotlin's plugins, and Admin lists a leftover JAR whose id no WebAssembly plugin took as failed. The command's own output goes to `build/plugins-N.log` in the Preview folder. A failed install doesn't stop the update: the build goes live without that plugin and the update reports it.

With `--server rust`, the release holds `rust`, a Nix output registered as a garbage-collector root, and `server/bin/wordperch`, a script that starts it, so the Preview's own launcher doesn't change. Since M10 slice S8 the Rust server runs alone: a new release has no `kotlin` folder. `--server keep` carries both forward. Earlier releases keep their Kotlin server, so `rollback` returns to one of them like any other.

To run the server yourself, build it with `tools/dev/cargo build -p wordperch-server -p wordperch-content-helper` (the helper sits next to the server; PDFs and comics need it) and run `target/debug/wordperch` with an installation's `WORDPERCH_*` settings. `tests/integration/serve.py --server rust` does this against a disposable install.

It never touches the household install or the regular TV app. Private material stays in the Preview folder, along with its machine settings in `preview.env`.
