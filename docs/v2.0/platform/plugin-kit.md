# Plugin developer kit

**Decision record for [#110](https://github.com/StevenBuglione/wordperch/issues/110). December 14, 2026. Updated for
WebAssembly and plugin API 2 ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), December 18, 2026, and for
authors without a WordPerch checkout ([#309](https://github.com/StevenBuglione/wordperch/issues/309)), December 21, 2026.**

The goal: a reader asks their coding agent to "make a WordPerch plugin that sends my highlights to Anki", and gets a
plugin that installs on their server and works. The kit is written for that agent. It reads files, runs commands and
fixes what fails, so every rule is in a file it can open and a test it can run.

A plugin is a Rust crate on the `wordperch-plugin` SDK, built for `wasm32-unknown-unknown` and packed as a
WebAssembly component for plugin API 2 ([Plugins become WebAssembly components](rust-server.md#plugins-become-webassembly-components)).

## What ships

| Piece | Where | What it does |
|---|---|---|
| Scaffold | `wordperch-plugin new <kind> <name> [--into …] [--label …] [--sdk …]` | Makes a plugin in a folder anywhere, as a crate of its own with the plugins' lints, format and release profile. It refuses an existing folder, an invalid id, a name Cargo or WordPerch's own crates use, and a label that would break the code. `tools/plugin-kit/new` runs it for a checkout: the plugin lands in `plugins/<name>` and joins the plugins' Cargo workspace. |
| One command to test | `wordperch-plugin test` | Run in the plugin's folder. Checks `plugin.json`, runs the tests, builds the package and checks it. Each failure is a sentence that says what is wrong and one that says what to change. |
| Contract tests | `reading_aloud_contract!`, `reading_assistant_contract!`, `library_contract!`, `agent_harness_contract!`, `voice_agent_contract!`, `background_music_contract!`, `backup_storage_contract!` in the SDK | The rules a plugin must keep, run on the answers its author recorded. `wordperch-plugin test` refuses a plugin that provides reading aloud, a library, background music, backup storage, an agent harness or a voice agent and doesn't run them. |
| SDK | `plugins/sdk/rust` (`wordperch-plugin`), `plugins/sdk/library` (`wordperch-plugin-library`), `plugins/sdk/harness` (`wordperch-harness`) | Typed host calls, a test host that answers as the server does, and the contract tests. Library and agent harness plugins have crates of their own because their components export different worlds. |
| Templates | `plugins/sdk/cli/templates` | One folder per kind, built into the command, and the parts they share. Each passes rustfmt, clippy, its tests and the package check as generated, under any valid name. |
| Guides | `AGENTS.md` in each template, copied into each plugin | For coding agents, followed end to end. Each says what the kind can do today, how to test, build, pack and check, what is forbidden, the limits the server enforces, how to sign and install, and the checklist, naming each test. |
| Build | `plugins/fixtures/build` (`nix build .#plugin-fixtures`) | Builds every package under `plugins/`, the scaffolded ones included, with pinned nixpkgs' rustc and LLD in the Nix sandbox, offline, from `plugins/Cargo.lock`, and packs each with `wordperch-plugin pack`. A scaffolded plugin's package lands at `<folder>/<plugin id>.wasm` with its digest in `plugins/fixtures/SHA256SUMS`. The development toolchain has no Wasm target, so this is the one way to build a package in this repository. |
| Validator | `tools/plugin-kit/check <plugin folder, plugin.json or package>…` | Runs `wordperch-plugin check` (`plugins/sdk/cli`). On a manifest: the server's rules (`Manifest::problems`) plus the kit's, which refuse unknown fields and name a `main` class plainly. On a package: everything the host refuses before running it (not a component, no manifest section or two, imports outside `wordperch:plugin/*`, a missing export). It names each problem in plain words and exits 1 on any. Advice, such as a missing author or a wildcard host, is printed but doesn't fail. |
| Schema | `tools/plugin-kit/plugin.schema.json` | JSON Schema (2020-12) for `plugin.json`, plugin API 2: `api` is 2, `apiMinor` is optional (today's is 6), and `main` is gone. `crates/plugins/tests/kit_schema.rs` keeps its patterns, permissions, event kinds, setting types, required fields and API version equal to the host's manifest rules; `plugins/sdk/cli/tests/schema.rs` keeps its fields equal to the SDK's. |
| View schema | `tools/plugin-kit/view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](plugin-ui.md)). `crates/plugins/tests/kit_schema.rs` keeps its parts, fields and limits equal to `ViewNode`'s, and the SDK writes and checks trees as the server does. |
| Samples | `plugins/samples/hello-{library,provider,assistant,voice,agent,talk,music,remote,folder,storage}` | Samples on the SDK, with the test-only contract components `hello-library-contract` and `hello-provider-contract`. `hello-talk` is a [voice agent](voice-agents.md). `hello-music` streams [background music](background-music.md) and `hello-remote` controls a speaker. `hello-storage` keeps [backup copies](backup-storage.md) on a small file server. `hello-folder` plays audio files from a folder the owner chooses, and is where to start for [any plugin that works from files](background-music.md#folders-for-any-plugin). |
| Publishing | `wordperch-plugin catalog` | Writes a registry's catalog from its packages, after checking them. Standard tools (`wkg`, `oras`, `cosign`) publish and sign. See [Publishing a plugin](plugin-publishing.md). |

## Kinds and where they run today

| Kind | What the template does | Runs on today's server |
|---|---|---|
| `library` | Speaks the [WordPerch Library Protocol](library-protocol.md), with a pretend server for its tests. | **Yes.** After approval, the owner adds a library with its address and each reader links an account. |
| `reading-aloud` | Reads aloud with a speech service that offers `v1/audio/speech`. | **Yes.** The owner enters the service's address and key. |
| `background-music` | Streams [music](background-music.md) from a small music server while someone reads, with a pretend server for its tests. | **Yes.** The owner enters the server's address and chooses which readers may listen. For music from files, start from `hello-folder`. |
| `backup-storage` | Keeps encrypted [backup copies](backup-storage.md) on a small file server, with a pretend server for its tests. | **Installs and passes its contract tests.** The app sets up [S3 storage](backup-storage.md) only. |
| `assistant` | A reading assistant (`Contributions::reading_assistant`) on a `Model`, with a stand-in model, every quote checked against the passage, and a Settings page whose choices are each reader's own (`reader_storage`). | **Yes.** After the owner approves `text:read` and `storage`, it appears among the reading providers and its page in Settings → Plugins. |
| `agent-harness` | Runs an AI vendor's own program in the sandbox ([contract](harness-contract.md)), with a pretend program for its tests. | **Yes.** The owner approves the plugin, then accepts the vendor's terms before anything is downloaded. |
| `provider` | Starts and logs that it is installed. | **Installs and starts, nothing more.** No AI provider registers from a plugin until [#191](https://github.com/StevenBuglione/wordperch/issues/191). `hello-provider-contract` implements the test-only `provider-plugin` world. |

Voice agents ([#311](https://github.com/StevenBuglione/wordperch/issues/311)) get a template when their contract settles.
A new kind is one new folder in `plugins/sdk/cli/templates`.

A plugin WordPerch hasn't reviewed runs only once the owner turns on
[developer plugins](wasm-runtime.md#developer-plugins).

Each guide says this plainly, so an agent doesn't promise more than the server does. A package runs where the
WebAssembly plugin host does: on the Rust server.

## Every plugin is on the Plugins page

**Nothing under `plugins` runs unless an admin can see it under Plugins, turn it off and remove it** ([#349](https://github.com/StevenBuglione/wordperch/issues/349)). S3 storage, Kavita and the format for an owner's own voice service were once compiled into the server. They worked, but no page listed them and nobody could remove them. To ship a plugin with WordPerch, put it on the [shelf](plugin-marketplace.md#the-shelf). Never embed its package in a server crate, read it from `plugins/`, or give it a way to run beside the installed ones.

| What keeps it so | Where |
|---|---|
| Only `host/package.rs` can turn bytes into something that runs. A `Package` can't hand out its component, and `Approved`, which can, needs an installed plugin that is on, has the permissions it asks for and isn't blocked. Other code doesn't compile. | [`crates/plugins/src/host/package.rs`](../../../crates/plugins/src/host/package.rs) |
| No server crate embeds a WebAssembly file, reads one from `plugins/` or opens one itself. | [`crates/architecture/tests/installed_plugins.rs`](../../../crates/architecture/tests/installed_plugins.rs) |
| Every folder in `plugins` with a `plugin.json` is on the shelf. Only `samples`, `fixtures`, `sdk`, `wit` and `shelf` are left out. | The same file |
| One plugin of every kind is installed, found in both lists, turned off and removed, and has to stop each time. A new contract needs a new `Kind`, and that doesn't compile until this test says how to start one. | [`every_kind.rs`](../../../crates/http/src/api/marketplace/tests/every_kind.rs), [`kinds.rs`](../../../crates/plugins/src/kinds.rs) |

**When a plugin is off, what depends on it says so.** A feature that needs one asks `marketplace::need` and shows the plugin's name and state, with a button to install it or turn it on. It never reports a failure for something the admin chose. `Kind::stops` holds the sentence people read before they turn a plugin off or remove it: what stops and what is kept.

## Research questions

**How do we measure success?** The kit counts as working when an agent builds a plugin from the guide alone and
passes the harness on its first or second try. The kit makes that measurable:
- A scaffold passes as generated, so the agent starts from green.
- Every rule fails a named test, and the guide's checklist lists those names.
- `wordperch-plugin test` gives each problem in a sentence, with what to change.

The trial itself is a later step, with a sandboxed agent, synthetic data and the kinds as targets.

**Which reference plugins ship?** One per kind: a library, reading aloud, background music, an agent harness, an AI provider and a reading assistant.
Plugin API 2 also has endpoints, views, hooks, metadata sources and schedules. Open Library (`plugins/open-library`) shows a metadata
source and a view, and the test fixtures in `plugins/fixtures` show endpoints, hooks and schedules. Those kinds get
templates when an agent needs one.

**How do versions stay compatible?**
- The manifest names its API major (`api`, 2) and optionally the minor it needs (`apiMinor`).
- A server loads only its own major, and refuses a plugin built for a newer minor. Minors only add.
- The WIT package `wordperch:plugin@2.0.0` is the contract. A component imports only the interfaces it uses and the SDK
  exports all seven, so a plugin keeps loading when a minor adds an interface.
- The #95 registry carries a plugin API range for each package and checks it before install. Entries for 1.x are
  refused with `plugin_api_mismatch`.

**Who is responsible for a plugin an agent builds?** The owner who installs it, as with any plugin. The guides say so
and ask the agent to say so in a published plugin's description. The server's protections don't depend on who wrote
the plugin:
- The owner approves exactly the permissions the plugin lists before it runs.
- The component runs in wasmtime with no WASI. It reaches nothing but the host's imports, each checked against its
  grant, and it is held to fuel, a deadline and a memory cap per call ([limits](plugin-publishing.md#limits)).
- Network access goes only to `network:` hosts, and the server makes every request.
- Every AI draft is grounded by core.
- Registry plugins need a signature from a key the owner trusts, and each reader turns them on for themselves (#95).

## Alternatives considered

- **A scaffold script in this repository only.** Reversed by #309. An outside author has no checkout, so the templates
  moved into the `wordperch-plugin` command, and the script now runs it.
- **One SDK crate with a feature for library plugins.** Rejected. Cargo joins the features of every crate it builds
  together, so one library plugin in a workspace would change the world every other plugin exports.
- **Templates equal to the samples byte for byte.** Rejected. The samples keep details a new plugin shouldn't copy,
  such as Java-style hash codes in storage keys. The templates are tested by building
  them instead: the test scaffolds each kind under a short and a 40-character name and builds, packs and checks the
  result.
- **Building this repository's packages with `cargo build --target wasm32-unknown-unknown`.** Rejected. The development
  and gate toolchains have no Wasm target, and a Nix build is reproducible and offline. Outside authors do build that
  way, with rustup's toolchain.

## Verification

```bash
python3 -m unittest discover -s tests/integration -p test_plugin_kit.py   # tools/dev/rust-gate runs it too
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package wordperch-plugin-cli
tools/dev/cargo nextest run --package wordperch-plugins --test kit_schema
tools/plugin-kit/check plugins/samples/hello-assistant plugins/samples/hello-assistant/hello-assistant.wasm
```

- `plugins/sdk/cli/tests` checks what `new` writes and refuses, and what `test` says about each kind of failure.
  `plugins/sdk/{rust,library,harness}/tests/contract.rs` break a plugin in every way the contract
  tests look for and check each explanation.
- `tests/integration/test_plugin_kit.py` runs `nix build .#plugin-kit-templates`, offline in the Nix sandbox. It makes every
  kind twice in the guests' workspace, under a short and a 40-character name. It also works as an outside author: it
  packages the SDK and the command with `cargo package`, moves the repository away, makes every kind from those crates,
  and runs `wordperch-plugin test` on each. Last, it breaks one plugin and checks the explanation.
- `kit_schema.rs` and `plugins/sdk/cli/tests/schema.rs` keep the schema equal to the host's rules and the SDK's fields.

Everything runs locally on synthetic data: no registry, account, network or model.

## Not in this deliverable

- Publishing the SDK and the command on crates.io. They are packaged and tested, but the owner chooses the version and
  publishes. Until then authors use `--sdk`.
- Loading AI-provider plugins ([#191](https://github.com/StevenBuglione/wordperch/issues/191)).
- Templates for endpoints, hooks, metadata sources and schedules.
- The timed agent trial described under "How do we measure success?".
