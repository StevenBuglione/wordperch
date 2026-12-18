# Plugin developer kit

**Decision record for [#110](https://github.com/StevenBuglione/wordperch/issues/110). December 14, 2026. Moved to
WebAssembly and plugin API 2 by [#269](https://github.com/StevenBuglione/wordperch/issues/269) (M9 slice 9), December
18, 2026.**

The goal: a reader asks their coding agent to "make a WordPerch plugin that sends my highlights to Anki", and gets a
plugin that installs on their server and works. The kit is written for that agent. It reads files, runs commands and
fixes what fails, so every rule is in a file it can open and a test it can run.

Since #269 a plugin is a Rust crate on the `wordperch-plugin` SDK, built for `wasm32-unknown-unknown` and packed as a
WebAssembly component for plugin API 2 ([Plugins become WebAssembly components](rust-server.md#plugins-become-webassembly-components)).
The kit for JAR plugins is described [at the end](#the-java-plugin-kit-retired).

## What ships

| Piece | Where | What it does |
|---|---|---|
| Scaffold | `tools/plugin-kit/new <kind> <name> [--into plugins/…] [--label …]` | Copies a template into `plugins/<name>`, fills in the names and adds the crate to the plugins' Cargo workspace (`plugins/Cargo.toml`). It refuses an existing folder, an invalid id, a name Cargo or WordPerch's own crates use, a label that would break the code, and a folder outside `plugins/`. |
| Templates | `tools/plugin-kit/templates/{library,provider,assistant}` | One crate per kind on the SDK: `Cargo.toml`, `plugin.json` (API 2), the plugin, its tests on the SDK's test host, and an `AGENTS.md`. Each passes rustfmt, clippy, its tests and `wordperch-plugin check` as generated, under any valid name. |
| Guides | `AGENTS.md` in each template, copied into each plugin | For coding agents, followed end to end. Each says what the kind can do today, how to test, build, pack and check, what is forbidden, the limits the server enforces, how to sign and install, and the checklist, naming each test. |
| Build | `plugins/fixtures/build` (`nix build .#plugin-fixtures`) | Builds every package under `plugins/`, the scaffolded ones included, with pinned nixpkgs' rustc and LLD in the Nix sandbox, offline, from `plugins/Cargo.lock`, and packs each with `wordperch-plugin pack`. A scaffolded plugin's package lands at `<folder>/<plugin id>.wasm` with its digest in `plugins/fixtures/SHA256SUMS`. The development toolchain has no Wasm target, so this is the one way to build a package. |
| Validator | `tools/plugin-kit/check <plugin folder, plugin.json or package>…` | Runs `wordperch-plugin check` (`plugins/sdk/cli`). On a manifest: the server's rules (`Manifest::problems`) plus the kit's, which refuse unknown fields and name a JVM `main` plainly. On a package: everything the host refuses before running it (not a component, no manifest section or two, imports outside `wordperch:plugin/*`, a missing export). It names each problem in plain words and exits 1 on any. Advice, such as a missing author or a wildcard host, is printed but doesn't fail. |
| Schema | `tools/plugin-kit/plugin.schema.json` | JSON Schema (2020-12) for `plugin.json`, plugin API 2: `api` is 2, `apiMinor` is optional (today's is 0), and `main` is gone. `crates/wordperch-plugins/tests/kit_schema.rs` keeps its patterns, permissions, event kinds, setting types, required fields and API version equal to the host's manifest rules; `plugins/sdk/cli/tests/schema.rs` keeps its fields equal to the SDK's. |
| View schema | `tools/plugin-kit/view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](plugin-ui.md)), unchanged by #269. `ViewSchemaTest` keeps its parts, fields and limits equal to `ViewNode`'s, and the SDK writes and checks trees as the server does. |
| Samples | `plugins/samples/hello-{library,provider,assistant}` | The JAR samples rewritten on the SDK (M9 slice 5), with the test-only contract components `hello-library-contract` and `hello-provider-contract`. |
| Signing | `wordperch-plugin keygen` and `sign` | Make a registry key and sign a package, after checking it. The retired JDK cross-check, [`SignPluginPackage.java`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/tools/plugins/SignPluginPackage.java), used the same key files. See [Publishing a plugin](plugin-publishing.md). |

## Kinds and where they run today

| Kind | What the template does | Runs on today's server |
|---|---|---|
| `assistant` | A reading assistant (`Contributions::reading_assistant`) on a `Model`, with a stand-in model, every quote checked against the passage, and a Settings page whose choices are each reader's own (`reader_storage`). | **Yes.** After the owner approves `text:read` and `storage`, it appears among the reading providers and its page in Settings → Plugins. |
| `library` | Starts and logs that it is installed. | **Installs and starts.** Setup opens no library from a plugin until [#209](https://github.com/StevenBuglione/wordperch/issues/209). The provider is a component of the test-only `library-plugin` world; `hello-library-contract` is the one to copy, and the library contract kit runs it. |
| `provider` | Starts and logs that it is installed. | **Installs and starts.** No AI provider registers from a plugin until [#191](https://github.com/StevenBuglione/wordperch/issues/191). The provider is a component of the test-only `provider-plugin` world; `hello-provider-contract` is the one to copy, and the provider contract kit runs it. |

Each guide says this plainly, so an agent doesn't promise more than the server does. A package runs where the
WebAssembly plugin host does: on the Rust server.

## Research questions

**How do we measure success?** The kit counts as working when an agent builds a plugin from the guide alone and
passes the harness on its first or second try. The kit makes that measurable:
- A scaffold passes as generated, so the agent starts from green.
- Every rule fails a named test, and the guide's checklist lists those names.
- `tools/plugin-kit/check` gives each manifest and package problem in a sentence.

The trial itself is a later step, with a sandboxed agent, synthetic data and the three kinds as targets.

**Which reference plugins ship?** One per kind: a library, an AI provider and a reading assistant. Plugin API 2 also
has endpoints, views, hooks, metadata sources and schedules. Open Library (`plugins/open-library`) shows a metadata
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

- **A `wordperch plugin new` subcommand.** Rejected again. The scaffold is a script beside the build that uses only
  Python's standard library, which the hooks already need. `wordperch-plugin` packs, checks and signs, which need the
  WebAssembly encoder and ring; scaffolding needs neither.
- **Templates equal to the samples byte for byte**, as the JAR kit had. Rejected for API 2. The Rust samples keep
  Kotlin's exact behaviour for the twin comparisons, such as Java's hash codes in storage keys, which a new plugin
  shouldn't copy. The templates are tested by building them instead: the test scaffolds each kind under a short and a
  40-character name and builds, packs and checks the result.
- **Templates that include the library or provider component.** Rejected. A component carries the worlds of every
  crate it links, so the provider can't share a crate with the SDK plugin. The guides point to the contract samples
  until the server loads those kinds (#209, #191).
- **Building packages with `cargo build --target wasm32-unknown-unknown` directly.** Rejected. The development and
  gate toolchains have no Wasm target, and a Nix build is reproducible, offline and the same one the fixtures use.

## Verification

```bash
python3 -m unittest discover -s tests/integration -p test_plugin_kit.py   # tools/dev/rust-gate runs it too
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package wordperch-plugin-cli
tools/dev/cargo nextest run --package wordperch-plugins --test kit_schema
tools/plugin-kit/check plugins/samples/hello-assistant plugins/samples/hello-assistant/hello-assistant.wasm
```

- `tests/integration/test_plugin_kit.py` scaffolds each kind and checks that every token is filled, that the crate
  joins the workspace once, and that the kit refuses names, labels and folders that would break the build. Its build
  test runs `nix build .#plugin-kit-templates`: in the Nix sandbox, offline, each template is scaffolded under a short
  and a 40-character name; the six crates pass rustfmt, clippy with `-D warnings` and their own tests; each builds for
  `wasm32-unknown-unknown` with the fixtures' toolchain (nixpkgs rustc 1.99, LLD 21), packs and passes `wordperch-plugin
  check` as a folder and as a package.
- `kit_schema.rs` and `plugins/sdk/cli/tests/schema.rs` keep the schema equal to the host's rules and the SDK's fields.

Everything runs locally on synthetic data: no registry, account, network or model.

## Not in this deliverable

- Loading library and AI-provider plugins ([#209](https://github.com/StevenBuglione/wordperch/issues/209),
  [#191](https://github.com/StevenBuglione/wordperch/issues/191)).
- Templates for endpoints, hooks, metadata sources and schedules.
- The timed agent trial described under "How do we measure success?".

## The Java plugin kit (retired)

Before #269 the kit made Kotlin JAR plugins for plugin API 1: Gradle modules with a manifest at
`META-INF/wordperch/plugin.json` naming a `main` class, each kind's contract suite (`LibraryProviderContract`,
`ProviderContract`, `ReadingAssistantContract`) wired into `test`, and a Kotlin manifest check in `plugins/kit`. The
JAR samples, their guides and `plugins/kit` left with the Kotlin server in M10 and are in the
[archive](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins). Kotlin's
plugin host loaded only JARs, and the Rust host lists a leftover JAR as failed: "Built for the Java plugin system. Install its WebAssembly version."
