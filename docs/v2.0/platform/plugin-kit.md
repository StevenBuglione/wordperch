# Plugin developer kit

**Decision record for [#110](https://github.com/StevenBuglione/wordperch/issues/110). December 14, 2026.**

The goal: a reader asks their coding agent to "make a WordPerch plugin that sends my highlights to Anki", and gets a
plugin that installs on their server and works. The kit is written for that agent. It reads files, runs commands and
fixes what fails, so every rule is in a file it can open and a test it can run.

## What ships

| Piece | Where | What it does |
|---|---|---|
| Scaffold | `tools/plugin-kit/new <kind> <name> [--into plugins/…]` | Copies a template into `plugins/<name>`, fills in the names, adds the module to `settings.gradle.kts`, and refuses an existing name, an invalid id or package, or a folder outside `plugins/`. |
| Templates | `tools/plugin-kit/templates/{library,provider,assistant}` | One per kind. Each has a manifest naming the current plugin API (1.10 since #107), the plugin code, a stand-in for its upstream, its contract suite wired into `test`, a manifest test, and an `AGENTS.md`. |
| Guides | `AGENTS.md` in each template, copied into each plugin | For coding agents, followed end to end. Each covers the files, the steps, the contract and its grounding rules, what is forbidden, how to sign and install, and the checklist the suite enforces, naming each test. |
| Validator | `tools/plugin-kit/check <plugin folder or plugin.json>…` | Applies the server's own `PluginManifest.problems()` and the kit's rules. The kit rejects unknown fields, requires an `apiMinor`, and requires the `main` class to exist in the sources. It names each problem in plain words and exits 1 on any. Advice, such as a missing author or a wildcard host, is printed but doesn't fail. |
| Schema | `tools/plugin-kit/plugin.schema.json` | JSON Schema (2020-12) for `plugin.json`. `PluginKitSchemaTest` keeps its patterns and fields equal to `PluginManifest`'s. |
| View schema | `tools/plugin-kit/view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](plugin-ui.md)). `ViewSchemaTest` keeps its parts, fields and limits equal to `ViewNode`'s. |
| Assistant contract | `ReadingAssistantContract` in `plugins/api` test fixtures | New. The server's rules for plugin assistants as tests: an accepted id and model, exact quotes, an honest `ready()`, cancellation, and independent calls. Library and AI providers already had theirs (`LibraryProviderContract`, `ProviderContract`). |
| Samples | `plugins/samples/hello-{library,provider,assistant}` | Each is a fresh scaffold with no edits. `TemplatesTest` regenerates them and fails if a byte differs, so a template can't drift from the plugin that proves it. |
| Plugin API 1.7 | `PluginManifest.apiMinor` | The minor a plugin was built against. A server with an older minor refuses the plugin with a plain message, rather than failing when the plugin calls something it lacks. Optional, so existing plugins still load. |

## Kinds and where they run today

| Kind | Contract | Runs on today's server |
|---|---|---|
| `assistant` (`ReadingAssistant`) | `ReadingAssistantContract` | **Yes.** The JAR installs in Admin → Plugins. After the owner approves `text:read`, it appears among the reading providers. `PluginKitSamplesTest` installs the sample on the real plugin host. |
| `library` (`LibraryProvider`) | `LibraryProviderContract`, 19 checks | **Installs and starts.** Setup connects libraries only through the built-in kinds until the connection model lands ([#90](https://github.com/StevenBuglione/wordperch/issues/90)). |
| `provider` (`IntelligenceProvider`) | `ProviderContract` in `plugins/testing/provider-contract`, 17 checks ([#71](../intelligence/provider-plugins.md#adding-a-provider-71)) | **Installs and starts.** Registering AI providers from plugins waits for [#191](https://github.com/StevenBuglione/wordperch/issues/191) and the Wasm host ([#94](https://github.com/StevenBuglione/wordperch/issues/94)). |

Each guide says this plainly, so an agent doesn't promise more than the server does.

## Research questions

**How do we measure success?** The kit counts as working when an agent builds a plugin from the guide alone and
passes the harness on its first or second try. The kit makes that measurable:
- A scaffold passes as generated, so the agent starts from green.
- Every rule fails a named test, and the guide's checklist lists those names.
- `tools/plugin-kit/check` gives each manifest problem in a sentence.

The trial itself is a later step, with a sandboxed agent, synthetic data and the three samples as targets. It counts
attempts and the tests failed on each. The kit's tests stand in for the first part: each sample is a scaffold that
passes.

**Which reference plugins ship?** There is one per kind that today's API can express: a library, an AI provider and
a reading assistant. The issue also suggested export, a Home row, a reader tool and voice. None of those has an
extension point in plugin API 1.x. An Anki export needs a highlights-read permission and an export point. Home rows
are core's own ([home-rows.md](home-rows.md)). Reader tools and voice wait for the Wasm host. Those samples follow
their extension points.

**How do versions stay compatible?**
- The manifest names its API major (`api`) and minor (`apiMinor`).
- A server loads only its own major, and refuses a plugin built for a newer minor. Minors only add.
- A breaking change raises the major and keeps a shim for one major, as [core-boundary.md](core-boundary.md)
  decided.
- The scaffold always names the minor of the checkout that made it, and the kit check refuses a minor the server
  doesn't have.
- The #95 registry carries a plugin API range for each package, and checks it before install.

**Who is responsible for a plugin an agent builds?** The owner who installs it, as with any plugin. The guides say so
and ask the agent to say so in a published plugin's description. The server's protections don't depend on who wrote
the plugin:
- The owner approves exactly the permissions the plugin lists before it runs.
- Network access goes only to `network:` hosts.
- Every AI draft is grounded by core.
- Registry plugins need a signature from a key the owner trusts, and each reader turns them on for themselves (#95).

## Alternatives considered

- **A `wordperch plugin new` command in the server or a separate CLI.** Rejected for now. A plugin is a Gradle
  module in this repository until plugin API 2 and the Wasm host, so a script beside the build is the shortest path.
  The script uses only Python's standard library, which the hooks already need.
- **Templates written as Kotlin string literals, or a Gradle task.** Rejected. Plain files in
  `tools/plugin-kit/templates` are what an agent can read and diff. `TemplatesTest` keeps them honest against the
  samples.
- **A validator in Python or shell.** Rejected. It would copy the server's rules and drift from them. The check runs
  the plugin API's own `PluginManifest.problems()`, and the JSON Schema is tested against the same constants.
- **One guide for all kinds.** Rejected. An agent building a library has no use for grounding rules, and the
  reverse. One guide per kind, copied into the plugin, keeps everything it needs in the folder it works in.
- **Rust and WIT SDKs first,** as the issue proposed. These wait for #94. The guides and contracts carry over: the
  WIT world will define the same operations, and the suites will run against the Wasm build. The
  [#94 spike](wasm-runtime.md) proved the second part: the library suite passes unchanged against a Rust guest.

## Verification

```bash
tools/dev/gradlew :plugins:kit:test :plugins:api:test :plugins:samples:hello-library:test \
  :plugins:samples:hello-provider:test :plugins:samples:hello-assistant:test :services:plugin-host:test
tools/plugin-kit/check plugins/samples/hello-library
```

- `hello-library` passes `LibraryProviderContract` (19 checks), its failure test and its manifest test, as
  generated.
- `hello-provider` passes `ProviderContract`, and its stand-in drives every steered check. It also passes its failure tests.
- `hello-assistant` passes `ReadingAssistantContract`, and `PluginKitSamplesTest` installs all three on the real
  plugin host. The assistant answers there only after the owner approves `text:read`.
- `ManifestCheckTest` covers each kind of manifest mistake.
- `PluginKitSchemaTest` keeps the schema equal to the server's rules.
- `TemplatesTest` regenerates each sample and compares it byte for byte, and checks that the kit refuses names,
  packages and folders that would break the build.

Everything runs locally on synthetic data: no registry, account, network or model.

## Not in this deliverable

- WIT contracts and Rust SDKs ([#94](https://github.com/StevenBuglione/wordperch/issues/94)).
- Loading library and AI-provider plugins ([#90](https://github.com/StevenBuglione/wordperch/issues/90),
  [#191](https://github.com/StevenBuglione/wordperch/issues/191)).
- The timed agent trial described under "How do we measure success?".
