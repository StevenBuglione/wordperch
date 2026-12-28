# Rust development

The [Rust server](../v2.0/platform/rust-server.md) lives in the Cargo workspace at the repository root: `crates/`, `xtask/` and `Cargo.toml`. It is the only server. Build it with `tools/dev/cargo`.

```sh
tools/dev/cargo build                 # the whole workspace
tools/dev/cargo nextest run           # tests, each in its own process
tools/dev/cargo clippy --all-targets
tools/dev/cargo nextest run -p wordperch-architecture  # layers, boundaries and source rules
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
| `cranelift` | rustc's Cranelift backend for workspace crates. Dependencies keep LLVM; see `.cargo/cranelift.toml`. So does the plugin SDK, whose contract tests catch panics, which Cranelift can't do. |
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
RUST_BUILD_MAX_GB=150                     # everything in that folder together
RUST_BUILD_IDLE_HOURS=48                  # how long an unused build folder stays
RUST_BUNDLE_IDLE_HOURS=12                 # how long a bundle no round keeps stays in the Nix store
RUST_FORGE_STORE_MAX=60G                  # forge store cap
RUST_MIN_FREE_GB=20                       # refuse to build on a fuller disk
```

**Automatic upkeep.** Every `tools/dev/cargo` and `tools/dev/rust-gate` starts `tools/dev/rust-prune` in the background. It looks at the build folders at most every five minutes and at the Nix store at most once an hour. It removes:
- build folders nothing has built in for two days;
- build folders whose worktree no longer exists (each folder records its worktree in `.worktree`);
- the longest unused folders, while everything under `RUST_BUILD_ROOT` takes more than 150 GB, forge's store included. A folder that is being built in counts for at least 15 GB, because it is still growing. The main gate's folder goes last, and never within twelve hours of its last build;
- old compiled dependencies of the server in the Nix store (`<hash>-wordperch-server-deps-<version>`), about half a gigabyte each. The newest three stay, and so does any that another store path, a root or a running build needs. It deletes them by name and never collects other garbage;
- old bundles in the Nix store (`<hash>-wordperch-bundle-...`), about 300 MB for each build. `tools/dev/bundle-round 298 PATH...` keeps a round's bundle: it takes the place of that round's earlier one, and only the three rounds kept last stay. Every other bundle goes 12 hours after it was built, unless a root or a running program needs it. Of a bundle's compiled dependencies the newest three stay for each processor.

A build holds its folder's `.in-use` lock until it ends, and a held folder is never removed. Nothing else is safe from the limit, however recent. A removed folder costs one full build.

Once a day, `tools/dev/cargo` also trims forge's store to its cap and drops entries older than 21 days.

`tools/dev/task finish` removes the finished worktree's folders.

**Commands**
- `tools/dev/cargo prune` prunes now.
- `tools/dev/rust-prune ROOT --dry-run` names what would go and removes nothing.
- `tools/dev/cargo where` shows the folders.

**Machines with small disks.** Point `RUST_BUILD_ROOT` at a large disk, and keep the forge store on the same filesystem, so forge can hard-link instead of copying.

## What ships

`nix build "$(tools/dev/rust-flake source)#wordperch-server"` builds the server with stable LLVM, fat LTO and one codegen unit (crane, with the dependency layer cached in the Nix store). Neither forge nor nightly is ever involved.

`tools/dev/rust-gate` runs all of these. `check-lints` runs everything but the tests in 6 and 7, and `check-tests` runs those, so the main gate can do both at once:

1. `cargo fmt --check`
2. `xtask comments` and `tools/dev/ratchet`: no comments, no baseline grows and no coverage floor falls
3. `xtask contract --check`, `xtask dart --check` and `xtask cards --check`
4. `xtask sql-check`: every SQL statement in the server's code is prepared against a freshly migrated database. In accounts, library and reading, which almost every request uses, it also refuses a statement SQLite would plan again on each call: a plain `prepare` or `query_row`, or a bound `LIMIT ?`. Write the limit into the statement. In every crate it runs each statement with and without the partial indexes, and refuses one that an index on a fixed value (`WHERE connection_id = 'native-folders'`) makes SQLite plan again because the same column is bound there: put that column in the index instead of a condition. A piece chosen by a function is checked in every form, if the function is one `match` between written texts. A statement built at run time isn't seen by this. An exception needs a reason in `xtask/src/sql/allowed.rs`
5. `clippy -D warnings`
6. nextest, including the [architecture tests](rust-architecture.md)
7. doctests
8. `cargo deny`
9. `hakari verify`
10. the release build

`tools/dev/rust-gate coverage` checks the [coverage floors](rust-architecture.md#coverage-floors). It builds and runs the tests a second time, so `tools/dev/main-gate` adds it to one commit a day.

`tools/dev/flutter-gate` runs the gate, so the main gate checks every `main` commit on the builder.

Two of its lanes count the server's instructions per request. `large` runs `rust-gate large-run` beside the others, on a generated library of 20,000 books, against each path's ceiling. `perf` runs `rust-gate perf-run` on the fixture library, against this processor's baseline, once every other lane has ended. On a free machine that takes seconds. A count is made again whenever its server waited for a processor, so beside the other lanes it took up to 18 minutes. A few processors of its own don't help: pinned to 6 of 32 threads, the same server took 4.8% fewer instructions, which would hide a change that costs that much. `perf-compare` therefore refuses to count where it may not use every processor, and after five minutes it says how many counts it threw away and why. `rust-gate large-time` checks the large library against its [budgets in milliseconds](../v2.0/platform/large-libraries.md#budgets). Run that one by hand on an idle machine.

`tools/dev/rust-gate check` stops before the release build. Use it in a task lane before handing work over: the main gate builds what ships for every `main` commit anyway.

The plugin packages and the plugin kit check (`nix build .#plugin-fixtures` and `.#plugin-kit-templates`) share `.#guest-libraries`, every crate of `plugins/Cargo.lock` compiled once. Only a plugin manifest or the lock rebuilds it, so a change to a plugin or the SDK compiles only the plugins.

The comparison's binaries (`rust-gate conformance` and `conformance-build`) use the `gate` profile: release optimisation without fat LTO and one codegen unit, which only the shipped binary needs. A new worktree's gate starts from the libraries another worktree's gate compiled, and compiles only WordPerch's own crates. In the main gate the comparison (two Rust servers, `--compare rust,rust`) is a lane of its own. It starts as soon as these binaries and the reader exist, while the Rust checks and the shipping build still run.

**Builders without direct internet.** A builder that gets its downloads through `tools/dev/remote`'s relay can't use Nix, because its Nix daemon doesn't see the relay. On these machines, run `tools/dev/remote run <machine> -- python3 tools/dev/builder-setup --rust` once. It installs the same stable toolchain and cargo tools with rustup, in the user's home. The gate there builds the release with `cargo build --release` instead of Nix.

## Encryption vectors

`wordperch-crypto` must read and write every encrypted value in the stored format: Tink keysets and ciphertexts, the vault's data keys and the token digests. `tests/fixtures/crypto/vectors.json` proves it. It holds:
- throwaway Tink keysets;
- ciphertexts for each use of the installation key;
- a vault data key and secrets sealed by `CredentialVault` itself;
- token verifiers, webhook signatures and the other digests;
- a `rust` section of values the crate made.

The crate's tests open and check every vector. No test reads a real key.

Every section but `rust` is fixed: it records the format existing installations store, and nothing writes it again. To write the `rust` section again, run:

```sh
tools/dev/cargo nextest run -p wordperch-crypto --run-ignored only write_rust_vectors
```

Then run `tools/dev/cargo nextest run -p wordperch-crypto` without the flags. It must pass.

## Counting the people X-Ray finds in real novels

X-Ray names people without AI, so its rules are checked against whole novels. `tests/fixtures/main-people.json` lists the main people of five public-domain novels, each with the names the book uses for them. The lists were written from the books' stories, not from what the rules find. The novels aren't in the repository, and the full check doesn't need them.

To count, put the Project Gutenberg EPUBs in a folder under their own names, such as `pg1342.epub`, and run:

```sh
WORDPERCH_NOVELS=/path/to/novels tools/dev/cargo nextest run -p wordperch-intelligence-api --test main_people --run-ignored all
```

It fails if a novel is missing or fewer than 9 of 10 of its main people are found. It writes `main-people.txt` into the folder: who was missed, every other name on the list and how often each is counted, and the places. Read the other names against the book. The program can't tell whether they are people in the story or two entries for one person.

## The contract and the Dart client

The API contract is generated. Never edit `contracts/v2/setup.openapi.json` or `apps/flutter/lib/data/api/*.g.dart` by hand.

1. Change or add the wire types in `crates/contract/src/types/` and the operation in `crates/contract/src/operations/`. `#[wire(description = "...")]` gives a type or field its description. `#[wire(...)]` also adds what serde can't say: `optional`, `nullable`, `format`, `pattern`, lengths, ranges, `default`, or a whole `schema = "..."` for a shape the derive doesn't model. A paired display's access goes in the operation's `display` field.
2. Run `tools/dev/cargo xtask contract` to write the contract, then `tools/dev/cargo xtask dart` to write the Dart client.
3. `tools/dev/rust-gate` checks both files byte for byte.

The cards an answer can show have a list of their own, `contracts/cards/stage.v1.json`. After changing it, run `tools/dev/cargo xtask cards`. See [the five kinds](../v2.0/intelligence/live-stage.md#the-five-kinds).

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

Describe one with a `WebSocket` in `crates/contract/src/operations/`, and its messages as unions whose schema `wire::tagged` builds, as `types/voice.rs` does. `cargo xtask contract --equivalent` ignores the extension and the schemas only it uses.

**Checking real replies.** `tests/integration/flutter_contract.py` records every JSON reply of the Dart probe against a disposable server. `tool/wire_check.dart` then decodes each one with its generated model, so the contract stays true to what the server sends. Set `WORDPERCH_WIRE_LOG` to a file to record the replies of any integration script that uses `kavita_contract.WordPerch`.

## Conformance and comparison

`crates/conformance` says what any WordPerch server must do, through HTTP only. Each scenario runs against a disposable install, and every reply is checked against the contract's JSON Schemas as it arrives. A field the server sends as `null` that the contract forbids, a status the contract doesn't list, or a `/api/` route the contract doesn't have is a failure. The scenarios cover:

- health, refusals and their `{code}` shape, cross-site writes, accounts, catalog and search, opening a book, bookmarks, owner pages and sessions;
- for accounts and sign-in (M4, `src/suite/`):
  - the claim route's refusals in order, and recovering the owner, which ends every owner session (`recovery.rs`);
  - a reader cookie deciding before the owner's, signing out, and `capabilities` (`principals.rs`);
  - a TV's whole pairing, then its removal, its own sign-out and a cancelled code (`pairing.rs`);
  - WordPerch accounts, invitations and their refusals and limit, the admin's one-time code, connecting Kavita from inside, the routes that answer 410 for older apps, and the setup checklist (`admission.rs`, `accounts.rs`);
  - the owner's and a reader's API keys, including the key limit and a key refused on key management (`keys.rs`);
  - last, the `reader-sign-in` bucket running out (`limits.rs`).

```bash
python3 tests/integration/conformance.py                         # the suite against the Rust server
python3 tests/integration/conformance.py --compare rust,rust --oidc  # two servers, as the main gate runs it
python3 tests/integration/conformance.py --load 30 --workers 8   # latency, throughput and memory, as JSON
```

- **Servers.** `tests/integration/serve.py` prepares the same synthetic install as `flutter_contract.py` (the Kavita stand-in, an owner, a reader, a prepared book) with the Rust server's own commands and migrations, so every server starts from one install. It stops that server, copies the state with SQLite's backup API, starts each requested server on its own copy, and writes a descriptor. Apart from their ports, state folders and recovery codes, the servers of a pair are identical. Use it directly to drive servers from another tool. The descriptor holds:
  - `servers`: each server's `origin`, `database`, `pid`, `startup_ms`, and a `recovery_code` from that server's own `admin recover`, run against its own copy before it starts;
  - `owner_cookie`, `reader_cookie` and `book`, the prepared owner, reader and book;
  - `kavita` and `kavita_accounts`: the stand-in's address and its accounts, `reader` (connected to the prepared reader) and `other` (nobody has connected it yet), each with a `key`, a `username` and a `password`. The stand-in answers Kavita's `POST /api/Account/login` with the account's key, or 401;
  - `expired_invitation`: an invitation for the username `lapsed`, written into the prepared state an hour past its expiry.
- **Comparison.** `--compare` runs each scenario on both servers in turn, then compares their replies request by request and their databases table by table.
  - Identifiers made during the run are numbered in order of first appearance; identifiers from the shared copy stay as they are.
  - Times are replaced by keys and columns that name a time, `expiry` included.
  - Encrypted or random values are compared by presence only: ciphertexts, nonces, verifiers, digests and key hints. Random blobs keep their length.
  - Secrets in replies are masked: 43-character tokens, `wpk_`, `wpa_` and `wpt_` keys, and the 8-character pairing `code`. Error codes such as `{"code":"owner_exists"}` are never masked.
  - Headers are compared too, every value in order, so a header sent twice must be sent twice: `Set-Cookie` with its value masked and its attributes kept, `Cache-Control`, `X-Content-Type-Options`, `Content-Type`, `Content-Security-Policy`, `Location` with random query values (`state`, `nonce`, `code_challenge`, ...) masked, `Retry-After` (seconds masked, as they count down), `X-RateLimit-Limit` and `-Remaining`, `X-RateLimit-Reset` (masked), and `Vary` in any order. `Date`, `Connection` and `Transfer-Encoding` are ignored; instead of `Content-Length`, a body that isn't JSON is compared byte for byte.
  - After a difference, the identifiers first seen in that reply or table are forgotten on both sides, so one extra row or list item is reported where it is and doesn't shift every later number. A list with different lengths names the first item only one server has.
  - The migration history (`flyway_schema_history`) and FTS shadow tables are skipped.

  A comparison ends with "the comparison took too long" when a scenario would start more than 12 minutes after the library was prepared (`prepared_at` in the descriptor). A server syncs a reader's catalogue again when the last sync is 15 minutes old, and two servers don't do that at the same request.

  The main gate runs `--compare rust,rust --oidc`, plus the fresh pair, through `tools/dev/rust-gate conformance`: two Rust servers, so a reply that changes from run to run shows up.

  The two servers' request windows (`X-RateLimit-*`) may end at different moments on a busy machine. The limit is always compared. The requests left are compared from reply to reply (`compare/windows.rs`): in the same windows, both servers have to count down alike. When only one server's window ends, its new one has to be full and start at least 60 seconds after the last, while the other keeps counting down.
- **Rate limits.** Each bucket is one installation-wide window per server process, so a scenario that calls a limited route first makes room in the window. When a window is within 20 seconds of its end, or has too little room left, both servers of a comparison start a new one. The first server decides, and waits until neither has a window open, so both count from the same point and windows that drifted apart cost one wait (`suite/limits.rs`). The comparison prints how long its scenarios took and how much of that was waiting. The `reader-sign-in` scenario runs last, because it leaves that bucket empty for up to a minute.
- **OpenID Connect.** With `--oidc`, `serve.py` starts one OIDC stand-in (`tests/integration/oidc_provider.py`) on loopback, shared by every server, and sets it up on each the way an owner does in Admin (`PUT /api/v2/admin/sign-in`). The stand-in uses only Python's standard library. It signs RS256 ID tokens and back-channel logout tokens with a fixed test key kept in the file, so it must never be used for anything real. Its authorization endpoint signs in the configured test user without a prompt, and its token endpoint checks PKCE and rotates refresh tokens. A test controls it through `{issuer}/control`: it chooses the next user, makes the token endpoint fail, revokes refresh tokens, expires tokens and mints logout tokens. The descriptor then has an `oidc` entry, and the `oidc:` scenarios run. They cover the owner's sign-in settings, the browser round trip (followed by hand, with each cookie's attributes and each `Location` checked), linking, and back-channel logout. Without `--oidc` they are skipped. They make about 40 calls to the 60-a-minute `oidc-sign-in` bucket on each server.
- **Load.** `--load` cycles a reader's read routes from several workers after one warm-up pass and reports each route's p50, p95 and p99, requests per second, start-up time, and the resident memory of the server's whole process tree (a server and its children count as one). The recorded baseline is in [rust-baseline.md](../v2.0/platform/rust-baseline.md).
- **Contract coverage.** The contract is generated from the Rust wire types, and `cargo xtask contract --check` refuses a stale one. The conformance suite checks each reply against it, so a `null` the contract forbids fails.

## An answer that takes several statements

`Store::read` leases a connection and opens no transaction. Every statement in it sees the database as it is at that moment, so another request's write can land between two of them. An answer put together from several statements has to be right for each of those moments.

Test that on purpose instead of with many rounds. `wordperch_testkit::between::change_before` (feature `between`) counts the statements of one answer and makes a change on a second connection right before the one you name:

```rust
for at in 0.. {
    let home = a_fresh_copy();
    let answer = change_before(at, &home.database, |db| refuse_the_key(db), |db| first_source(db, &grant, now))?;
    let Some(answer) = answer else { break };
    assert_ne!(code(answer), "sign_in_required", "before statement {at}");
}
```

It returns `None` once the answer has fewer statements than that, so the loop covers every gap and goes on covering them when someone adds a statement. Give each round its own copy of the database, or undo the change before the next one. The function has to take a `&Connection`: the counter belongs to that connection. `crates/accounts/src/reader/tests.rs` tries four changes on seven functions this way.

When a lookup finds nothing and the reason depends on more than one table, look again inside one short read transaction, as `at_one_moment` in `crates/accounts/src/reader.rs` does. The usual path then costs nothing more.

## Storage

`crates/store` opens the installation's SQLite database. Its format is part of the compatibility promise: existing installations open unchanged.

- **Connections.** Each connection gets the same settings: foreign keys on, a 5-second busy timeout and the WAL journal. Reads use a small pool of `query_only` connections. Writes use one connection, one `BEGIN IMMEDIATE` transaction at a time. Keep writes short: a write that waits longer than the busy timeout fails with `storage_unavailable`.
- **Migrations.** `build.rs` embeds the SQL migrations in `crates/store/migrations`. The runner records each one in the `flyway_schema_history` table that existing databases carry, with a CRC32 checksum of the file. `Store::verify` checks that history against the embedded files and refuses a database from a newer build. A new migration needs no Rust code: add the file to `crates/store/migrations` and record it in the store fixtures as described below. A migration that adds a table also says what a restore does with it: clear it or keep today's rows in `crates/store/src/snapshot/reset.rs`, or list it in `snapshot/decisions.rs` as it is in the backup.
- **Store fixtures.** These files record the database format existing installations have:
  - `tests/fixtures/store/flyway-history.json`, every history row with its checksum;
  - `tests/fixtures/store/connection-pragmas.json`, the connection settings;
  - `tests/fixtures/store/flyway-table.json`, the history table and its index, and every column of every row the runner writes (`installed_by` is empty; `installed_on` and `execution_time` are recorded by type and shape);
  - `tests/fixtures/store/schema.json`, the whole schema an empty database migrates to, the file's own settings, and a digest of the schema after each migration.

  The crate's tests compare its checksums, its connections and the schema its embedded migrations make, step by step, with the same files. In the commit that adds a migration, `tools/dev/renumber-migration FILE NUMBER` with the number it already has adds it to `flyway-history.json`, `flyway-table.json` and `schema.json`. The tool stops if an older migration's checksum, or the schema it leaves, isn't the recorded one, and the crate's tests compare what it wrote with the Rust runner.
- **Two branches with the same number.** A branch's number is a placeholder until it joins `main`. Merge `main`, solve the conflicts in the Rust files, and run `tools/dev/renumber-migration FILE NUMBER` with the next free number. It renames the migration, changes its constant in `crates/store/tests/common/readers.rs` and every mention of its full name, and writes the three fixtures even while they are in conflict. It lists mentions of the number alone for you to look at. With several new migrations, move the last one first. A migration on `main` keeps its number.
- **Backups.** `wordperch_store::snapshot` writes and verifies the backup folder that `wordperch backup create-with-originals` makes. `tests/fixtures/store/backup-manifest-*.json` are manifests in that format, byte for byte, and the crate's tests check that the server writes each one so.

## Server map

[`wordperch-server`](../../crates/server/src/main.rs) is the entry point for the server, its `admin`, `backup`, `plugins` and `agents` commands, and the notification relay. It serves the Flutter web reader at `/reader/` and the [v2 API](../../contracts/v2/setup.openapi.json) under `/api/v2/`, both beneath a configured base path. [`wordperch-http`](../../crates/http/src/api) holds the routes, one module per area with the table in `api.rs`; the crates below hold the rules and the storage behind them. The [architecture tests](rust-architecture.md) keep their boundaries.

| Concern | Source |
| --- | --- |
| Installation, owner, first-run setup and HTTP behaviour | [main.rs](../../crates/server/src/main.rs), [setup](../../crates/http/src/api/setup.rs), [owner](../../crates/http/src/api/owner.rs), [household](../../crates/accounts/src/household.rs), [fallback](../../crates/http/src/api/fallback), [decision record](../v2.0/platform/household-setup.md) |
| Roles, permissions and [adding a permission](../v2.0/platform/permissions.md#adding-a-permission) | [permissions](../../crates/permissions), [the one check](../../crates/http/src/api/access.rs), [roles](../../crates/accounts/src/admin_trust/role.rs) |
| OpenID Connect sign-in and per-reader switches | [oidc](../../crates/accounts/src/oidc), [permissions](../../crates/accounts/src/permissions.rs), [readers](../../crates/http/src/api/readers.rs) |
| Reader sessions, Kavita access, catalogue sync, and EPUB, [PDF](../v2.0/platform/pdf-reading.md), [comic](../v2.0/platform/comic-reading.md), [KEPUB and FB2](../v2.0/platform/ebook-formats.md) import and [chapter names](../v2.0/platform/chapter-names.md) | [reader](../../crates/accounts/src/reader.rs), [wordperch-kavita](../../crates/kavita), [catalog](../../crates/library/src/catalog), [wordperch-content](../../crates/content), [wordperch-content-helper](../../crates/content-helper) |
| Positions, notes, highlights, study and paired TV sessions | [wordperch-reading](../../crates/reading), [notes](../../crates/library/src/notes.rs), [wordperch-study](../../crates/study), [reading rules](../../crates/core/src/reading), [tv](../../crates/http/src/api/tv.rs) |
| Ask, Intelligence, provider calls and agent sandboxes | [wordperch-intelligence](../../crates/intelligence), [wordperch-providers](../../crates/providers), [wordperch-agents](../../crates/agents), its [recipes](../v2.0/platform/agent-recipes.md) |
| Installing, updating, going back and uninstalling | [wordperch-manager](../../crates/manager), [the contract](../../crates/manager-api), [the command](../../crates/manager-cli), [design](../v2.0/platform/server-manager.md), [guide](../../deploy/server-manager.md) |
| Library providers | [contract](../v2.0/platform/library-provider.md), [Kavita provider](../../crates/kavita), [native protocol](../v2.0/platform/library-protocol.md) and its [client](../../crates/library-provider-api) |
| Other reading apps over OPDS, with per-reader app passwords | [the OPDS feed](../../crates/http/src/opds.rs), [passwords](../../crates/accounts/src/reading_apps.rs), [decision record](../v2.0/platform/opds.md) |
| Readers' own AI agents over MCP, with per-reader agent tokens | [wordperch-mcp](../../crates/mcp), [tokens](../../crates/intelligence/src/agent_tokens.rs), [decision record](../v2.0/platform/mcp.md), [connecting an app](../v2.0/platform/mcp-clients.md) |
| Scripts' API keys: scopes, library limits, expiry and the request log | [keys](../../crates/accounts/src/keys.rs), [script_keys](../../crates/http/src/api/script_keys.rs), [decision record](../v2.0/platform/api-keys.md) |
| Readers' automations and push | [wordperch-notify](../../crates/notify), [decision record](../v2.0/platform/automations.md) |
| Home's curated rows and the household edition | [home](../../crates/library/src/home), [decision record](../v2.0/platform/home-rows.md) |
| Plugins: the WebAssembly host, views and signed registries | [wordperch-plugins](../../crates/plugins), [routes](../../crates/http/src/api/plugins), [views](../v2.0/platform/plugin-ui.md), [registries](../v2.0/platform/plugin-registry.md), [publisher guide](../v2.0/platform/plugin-publishing.md) |
| Helpers people make themselves: what is kept, when each is due, and the format | [wordperch-helpers](../../crates/helpers), [its contract](../../crates/helpers-api), [routes](../../crates/http/src/api/helpers), [wordperch-creations](../../crates/creations), [the contract](../../crates/creations-api), [decision record](../v2.0/platform/creations.md) |
| Notebook pages: blocks, links, search, history and undo | [wordperch-notebook](../../crates/notebook), [the contract](../../crates/notebook-api), [routes](../../crates/http/src/api/note_pages.rs), [design and limits](../v2.0/intelligence/notebook.md) |
| Tidying notes after reading: the request, the checks and the job | [tidy](../../crates/notebook/src/tidy), [the job](../../crates/http/src/api/tidying.rs), [the made-up books](../../tests/fixtures/notebook-tidy), [what it does and costs](../v2.0/intelligence/notebook.md#tidying) |
| Background music: who may listen, places to play and a reader's choices. Music from files is [a plugin](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-music-files) | [wordperch-music](../../crates/music), [the contract](../../crates/music-api), [choices](../../crates/reading/src/music.rs), [routes](../../crates/http/src/api/music.rs), [design and limits](../v2.0/platform/background-music.md) |
| Audiobooks: finding, grouping, streaming and each reader's place | [wordperch-audiobooks](../../crates/audiobooks), [the contract](../../crates/audiobooks-api), [routes](../../crates/http/src/api/audiobooks.rs), [design and limits](../v2.0/platform/audiobooks.md) |
| Films and trailers of books: links, the index and playing. Films from folders are [a plugin](https://github.com/StevenBuglione/wordperch-plugins) | [wordperch-video](../../crates/video), [the contract](../../crates/video-api), [routes](../../crates/http/src/api/screen.rs), [the plan and what is built](../v2.0/platform/video.md#stage-1-as-built) |
| Lending, offline reading, fonts and shelves | [loans](../../crates/library/src/loans.rs), [offline](../../crates/library/src/offline.rs), [fonts](../../crates/library/src/fonts.rs), [shelves](../../crates/library/src/shelves.rs); [lending](../v2.0/platform/lending.md), [offline](../v2.0/platform/offline.md), [fonts](../v2.0/platform/reader-fonts.md), [shelves](../v2.0/platform/shelves.md) |
| Reading statistics, series volumes and large libraries | [stats](../../crates/reading/src/stats.rs), [browse](../../crates/http/src/api/browse.rs), [search](../../crates/library/src/catalog/search.rs); [statistics](../v2.0/platform/reading-stats.md), [volumes](../v2.0/platform/series-volumes.md), [large libraries](../v2.0/platform/large-libraries.md) |
| Readers' secrets: library accounts and AI keys | [vault](../../crates/accounts/src/vault.rs), [wordperch-crypto](../../crates/crypto), [decision record](../v2.0/platform/credential-vault.md) |
| Jobs, database backup and restore | [wordperch-jobs](../../crates/jobs), [snapshot](../../crates/store/src/snapshot.rs), [restore in place](../../crates/store/src/replace.rs), [its routes](../../crates/http/src/api/backups.rs), [writes](../../crates/store/src/writes.rs), [commands](../../crates/server/src/commands.rs) |
| Encrypted backup copies in S3 storage | [wordperch-backup-storage](../../crates/backup-storage), [the contract](../../crates/backup-storage-api), [routes and the loop](../../crates/http/src/api/copies.rs), [the S3 plugin](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/s3-storage), [format and failures](../v2.0/platform/backup-storage.md) |
| Authors and books looked up in outside sources | [wordperch-sources](../../crates/sources), [the contract](../../crates/sources-api), [the background work](../../crates/http/src/api/people/looking.rs), [requests](../../crates/net/src/outside.rs), [how it decides](../v2.0/platform/outside-sources.md) |
| The owner's alerts and the update check | [alerts](../../crates/jobs/src/alerts.rs), [the watch](../../crates/http/src/api/alerts.rs), [updates](../../crates/http/src/api/updates.rs) |
| Updates from the app | [wordperch-updates](../../crates/updates), [the manager's side](../../crates/manager/src/requests.rs), [the round at night](../../crates/http/src/api/updates/night.rs) |
| The server's secure address | [wordperch-address](../../crates/address) |
| Errors, timings and device reports | [wordperch-signals](../../crates/signals), [wordperch-telemetry](../../crates/telemetry), [its routes](../../crates/http/src/api/diagnostics.rs), [decision record](../v2.0/platform/diagnostics.md) |
| Storage and migrations | [wordperch-store](../../crates/store), [migrations](../../crates/store/migrations) |

Preserve reader and edition scope across routes and storage. `wordperch-core` defines the reading anchors and study rules both sides of the API use. For a persistent change, add a migration to [`crates/store/migrations`](../../crates/store/migrations) numbered above every one on `main` (the pre-push hook refuses a lower one), and never change an applied one: installed databases carry its checksum. Older libraries can contain imported vault notes and receipts. The notebook still reads those notes, and account deletion must clean up their records.

Build with `tools/dev/cargo build --release -p wordperch-server -p wordperch-content-helper`; the command is `target/release/wordperch`. Use the [sample stack](README.md#run-a-sample-library) for a local browser and Kavita, or [Docker Compose](../../deploy/README.md) for an isolated installation.

## WordPerch Preview

`tools/release/preview` builds, switches and verifies the numbered Preview builds, for the web PWA and the BRAVIA app:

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

`--server rust` also copies the committed WebAssembly plugins the Preview runs (Open Library, `plugins/shelf/openlibrary.wasm`) from the commit into the release's `plugins` folder. Between steps 5 and 6, with the Preview stopped, the new server's `wordperch plugins install` puts each one in the Preview's plugins folder and approves exactly the permissions it requests (Open Library: `library:read`, `network:openlibrary.org` and `storage`). It leaves a package already installed with those grants alone, so a plugin the owner turned off stays off. The command's own output goes to `build/plugins-N.log` in the Preview folder. A failed install doesn't stop the update: the build goes live without that plugin and the update reports it.

With `--server rust`, the release holds `rust`, a Nix output registered as a garbage-collector root, and `server/bin/wordperch`, a script that starts it, so the Preview's own launcher doesn't change. `--server keep` carries the current server forward. The script also gives AI programs their own Podman store in the Preview's `podman` folder. A household on a version without [installation ids](../v2.0/platform/agent-runtime.md#several-servers-on-one-podman) removes every WordPerch container in the user's store when it starts, so sharing that store would stop the Preview's programs. `rollback` returns to the previous release.

To run the server yourself, build it with `tools/dev/cargo build -p wordperch-server -p wordperch-content-helper` (the helper sits next to the server; PDFs and comics need it) and run `target/debug/wordperch` with an installation's `WORDPERCH_*` settings. `tests/integration/serve.py --server rust` does this against a disposable install.

It never touches the household install or the regular TV app. Private material stays in the Preview folder, along with its machine settings in `preview.env`.
