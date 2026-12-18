# Core boundary and plugin model

[Implementation plan](../README.md) · [Intelligence providers](../intelligence/providers.md) · [Intelligence contracts](../intelligence/contracts.md) · [Server map](../../contributing/rust.md#server-map)

**Decision record · December 13, 2026 · [#88](https://github.com/StevenBuglione/wordperch/issues/88), under the pluggable platform objective [#87](https://github.com/StevenBuglione/wordperch/issues/87).** This is the founding record for the platform work. [#89](https://github.com/StevenBuglione/wordperch/issues/89) (library), [#96](https://github.com/StevenBuglione/wordperch/issues/96) (AI providers), [#94](https://github.com/StevenBuglione/wordperch/issues/94) (Wasm runtime), [#106](https://github.com/StevenBuglione/wordperch/issues/106) (extension points) and [#154](https://github.com/StevenBuglione/wordperch/issues/154) (agent containers) build on it. The [policy decisions](#policy-decisions) settle third-party plugins, the WebAssembly scope and who supplies recipes.

## Decision

1. **Plugins supply capabilities. Core enforces policy.** A plugin never decides who may read what, which text leaves the server, whether the reader consented, or what is saved. Core does all of that before a plugin is called and checks everything a plugin returns.
2. **One contract per capability, several ways to run it.** Each capability (library, metadata, AI, voice and the later slots in #106) has one versioned contract. An implementation can be compiled into the server, loaded as a JAR, built as a container from a recipe or, later, loaded as a WebAssembly component. Core applies the same policy to every one.
3. **Isolation follows trust, not convenience.** Code WordPerch ships runs in process. Agent programs such as Claude Code, Codex, Antigravity and OpenCode run only in core's managed containers (#154). Code from anyone else waits for the Wasm host (#94) and the signed registry (#95). A JAR is never treated as sandboxed.
4. **Contracts first, runtimes later.** The interfaces are extracted in Kotlin with Kavita and Ollama as the first implementations. Neither the library contract (#89) nor the AI contract (#96) waits for the Wasm host.
5. **Plugins add UI only as data.** Clients render the closed `ViewNode` catalog with their own components. No plugin code reaches a phone, TV or browser.

## What exists today

As of this record (December 13, 2026). Since [#269](https://github.com/StevenBuglione/wordperch/issues/269) (M9) the plugin rows below describe the retired Java plugin system, kept for the rollback until M10: plugin API 2 is the WIT in [`plugins/wit`](../../../plugins/wit), the host is wasmtime in [`crates/wordperch-plugins`](../../../crates/wordperch-plugins), plugins build on the [`wordperch-plugin` SDK](../../../plugins/sdk/rust) with the [plugin kit](plugin-kit.md), and Open Library is a WebAssembly component in [`plugins/open-library`](../../../plugins/open-library).

| Piece | Code | What it does now |
| --- | --- | --- |
| Plugin API v1.0 | [`plugins/api`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api) (`WordPerchPlugin`, `PluginContext`, `ExtensionPoint`, `PluginManifest`, `ViewNode`) | Four extension points: `MetadataSources`, `ReadingAssistants`, `Endpoints` and `Views`. Permissions are `storage`, `library:read`, `text:read` and `network:<host>`. |
| Plugin host | [`services/plugin-host`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/plugin-host) (`PluginHost`, `IsolatingClassLoader`, `PluginArchive`, `PluginContextImpl`) | Loads JARs from the plugins directory while the server runs. Each JAR gets its own class loader with the JDK platform loader as parent. The owner must approve the exact permissions a version asks for. |
| Server bridge | [`plugins/PluginRoutes.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/plugins/PluginRoutes.kt), [`plugins/PluginProviders.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/plugins/PluginProviders.kt) | Admin install, approve, enable, settings and removal. Plugin endpoints, views and `/books/{id}/suggestions`. `PluginReadingProvider` wraps a `ReadingAssistant` as a `ReadingProvider`. |
| First plugin | [`plugins/open-library`](../../../plugins/open-library) | A `MetadataSource` and a book-detail view. It is the only production plugin. |
| Library | [`library/Kavita.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/kavita/src/main/kotlin/wordperch/plugins/kavita/Kavita.kt) (moved to `plugins/kavita` by #89), `KavitaPlace.kt`, `KavitaTrust.kt`, `Catalog.kt`, `LibrarySetup.kt`, `LibrarySource.kt`, parts of `Library.kt` | Kavita is a concrete class used directly by `Library`. There is no library interface. Readers sign in with their Kavita account (`/api/v2/auth/kavita`). Progress is read from Kavita and never written back. Since #89 and #173 Kavita is the first [`LibraryProvider`](library-provider.md). `Library` and `Catalog` reach it only through the contract, and `KavitaPlace.kt` stays in core. |
| AI | [`providers/Providers.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/providers/Providers.kt) (`ReadingProvider`, `ProviderRegistry`), `LocalReadingProvider.kt`, `ClaudeReaders.kt`, `Intelligence.kt`; [`intelligence/StudyOperationRoutes.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/intelligence/StudyOperationRoutes.kt); [`shared/intelligence`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/shared/intelligence) (`claude/Claude.kt`); `shared/accounts` | Pinned Ollama on loopback, plugin assistants and the per-reader Claude container (`ClaudeContainers`, `ContainerClaude`, on the [agent runtime](agent-runtime.md)). The device-side personal runtime for ChatGPT and OpenRouter was retired in #260. `shared/accounts` keeps the Android and iOS account previews. |
| Voice | `assistant/DictationAndRetention.kt` (`SpeechTranscriber`), the Codex voice preview (`voiceTrial` in `Main.kt`; its bookmark routes, `library/VoiceBookmarks.kt`, were retired in M10), `ui/screens/.../voice`, `WebSpeaker.kt`, `IosSpeaker.kt` | Device speech for Listen. Server dictation has no production caller yet. Live voice is a loopback preview. |

Two facts shape the decision. First, the JAR host's class loader keeps a plugin away from the server's classes, but the plugin still runs in the server's JVM with the server's rights. It can open files and sockets through the JDK without asking `PluginHttp` or `PluginStorage`, and the Java Security Manager that once could stop that is gone. Permissions are enforced on what the host offers, not on what the code can do. Second, the Claude route already shows the container pattern: `ClaudeContainers` refuses to run without a container engine, refuses a rootful one unless the operator allows it, and `ClaudeRun` cannot be built anywhere else.

## What stays in core

Core is everything whose failure would leak a reader's data, spoil a book, spend someone's account or lose durable state. None of it can be replaced by a plugin, and no plugin gets a hook that skips it.

| Responsibility | Why core | Code that stays |
| --- | --- | --- |
| **Identity, sessions and roles** | Every other check starts from who is asking. One WordPerch account per reader (#87). | `install/`, `library/SessionRoutes.kt`, `ReaderAccount.kt`, `ReaderInvitation.kt`, `admin/`. Kavita sign-in becomes account *linking* (#91), not identity. |
| **Durable state and recovery** | Existing libraries must upgrade; backups must be complete. | SQLite schema in `crates/wordperch-store/migrations`, `ops/DatabaseBackup.kt`. Plugins get only their own `plugin_storage` rows, never SQL. |
| **Reading state and the spoiler fence** | The fence is the product's central promise. | `shared/core` `reader/Coverage.kt` (`confirmedPrefixEnd`, `mergeReadRanges`), `reading/ReadingEvidence.kt` (`confirmedReach`, `confirmedPrefix`, `confirmedEvidence`), `reading/Checkpoint*.kt`, `SharedReading.kt`. |
| **Edition content and anchors** | Positions, notes and coverage depend on one parse of the book (`./tools/verify fixture-parity`). | `content/Epub.kt`, `content/ReadingBlocks.kt`. A library plugin supplies bytes and a content hash; core parses. |
| **Notes, highlights, bookmarks and study saves** | Readers' own writing. Plugins may *propose* changes; the reader approves. | `library/ReaderNotes.kt`, `NoteSuggestions.kt`, `NoteCarryOver.kt`, `ReaderBookmarks.kt`, `StudySaves.kt`, `CardReviews.kt`, `study/`. |
| **Evidence selection** | Core alone chooses which text leaves the server, already limited by the fence and per-book privacy. | `Library.studySource`, `assistant/Ask.kt` (`askScope`), `assistant/AssistantTurns.kt`, `metadata/EnrichmentOverlays.kt` (`coversInputScope`). |
| **Result validation** | A provider cannot invent a quote or a write. | `validateQuestion`, `validateSummary` in `providers/`, `ClaudeExplain` evidence checks, the `CheckedResult` rule in the [contracts](../intelligence/contracts.md#adapter-interface). |
| **Consent, grants and policy** | The effective set is the intersection of shipped list, owner policy, provider permission and reader consent ([providers](../intelligence/providers.md#decision-record)). | `ProviderRegistry.resolve` (no silent fallback, `remote_provider_consent_required`), `study/LocalProviderGrants.kt`, `Intelligence` (`ai_preference`, `ai_book_policy`), `enrichment_curator_grant`, plugin approvals in `plugin_installation`. |
| **Receipts and usage** | Readers review what left, where it went and what it cost, including every web request an agent makes. | `Intelligence.record`/`settle`/`usage` (`ai_operation`), `voice_bookmark_turn`, the other `*_receipt` tables. |
| **Credential custody** | Secrets live in one audited place; plugins get a handle, not a store of their own. | Plugin `SECRET` settings, the per-reader vault (#91, #101). Harness sign-in files stay in the reader's own volume, which core mounts but never opens. |
| **Sandbox and egress enforcement** | A sandbox the plugin configures is not a sandbox. | The container runtime and egress proxy (#154): the [agent runtime](agent-runtime.md), which Claude and its lab already use; the plugin host and its permission checks; the future Wasm host (#94); the WordPerch MCP server's own checks (#109). |
| **Plugin lifecycle and trust** | Install, approval, upgrade, removal and the registry. | `services/plugin-host`, `plugins/PluginRoutes.kt`, the registry (#95). |
| **API, UI shell and catalog** | One HTTP contract and one Compose UI across every device. | `contracts/v2`, `http/`, `ui/kit`, `ui/screens`, `shared/client`, the `ViewNode` renderer. |
| **Devices and notifications** | Pairing and push carry session authority. | `display/`, `push/`. |

## What becomes a plugin

Each row is a capability contract, or *slot*. #106 owns the complete list and the per-slot data scopes, recorded in [Extension points](extension-points.md); this record fixes the first ones and where today's code goes.

| Slot | Contract | First implementations | Runs as | Today's code that moves |
| --- | --- | --- | --- | --- |
| **Library** (#89) | `LibraryProvider`: catalog, content bytes and hash, per-reader access checks, account linking; optional progress write-back, annotations and reading lists | Kavita | Built-in | `Kavita.kt`, `KavitaPlace.kt`, `KavitaTrust.kt`, the Kavita calls in `Catalog.kt` and `Library.kt` (`kavitaKey`, `kavitaShelf`, reading lists, `acquire`, `kavitaLive`, `kavitaPlaceIn`, `kavitaProgressFor`). `Catalog` stays as core's mirror; `LibrarySource` becomes a connection to a provider. |
| **Metadata** | `MetadataSource` (exists) | Open Library | JAR now, Wasm later | Nothing; it is already a plugin. |
| **AI provider over HTTP** (#96) | `ReadingAdapter` from the [contracts](../intelligence/contracts.md#adapter-interface): describe capabilities, list models, run one bounded `ExecutionPlan`, stream, cancel, return a draft and usage | Ollama, then OpenRouter, ChatGPT and API keys for tool-free tasks ([route per task](../intelligence/provider-plugins.md#route-per-task)) | Built-in | `LocalReadingProvider.kt` (with its digest pin), `ReadingAssistant` in `plugins/api` (kept as a v1 shim), the ChatGPT and OpenRouter clients in `shared/accounts`. `ProviderRegistry` stays as core's registry and policy. |
| **AI provider through an agent program** (#96, #154) | The same `ReadingAdapter`, implemented by core's harness runtime from a **recipe** | Claude Code (#155), Antigravity (#156), OpenCode for agent tasks with API keys (#157), Codex | Container | `ContainerClaude` becomes the first recipe. Claude already runs on core's [agent runtime](agent-runtime.md) behind the egress proxy container (#175). |
| **Voice** (#104) | `VoiceProvider`: speech out (narration), speech in (dictation) and live turns, each with declared destination and data handling | A server narration engine, then Codex live voice | Built-in, container for agent-based voice | `SpeechTranscriber`, the Codex voice preview. Device voices behind `Speaker` in `ui/screens` stay the client default. The player, Listen position, audio cache, `VoiceBookmarks` and receipts stay in core. |
| **Later slots** (#106) | Dictionary and translation, export and sync targets (#108), sign-in providers, backup targets, Home rows (#99), hooks | — | Built-in or Wasm | — |

The device-side personal runtime (the desktop connector, `apps/personal` and the runtime broker's personal path) was never a plugin. Server-side providers replaced it, and it was retired in #260.

## How a plugin runs

| Tier | Runs where | Isolation | Who may supply it | Used for |
| --- | --- | --- | --- | --- |
| **Built-in** | In the server, compiled in | None; it is server code | WordPerch | Kavita, Ollama, HTTP AI providers, device voice |
| **JAR** | In the server JVM, own class loader | Class visibility only. **Not a security boundary.** | WordPerch, or the owner for code they wrote or audited | Open Library and the test fixtures until the Wasm host replaces them |
| **Recipe** | A managed container per reader and provider (#154) | Non-root, read-only root, no capabilities, tmpfs work folder, the reader's volume only, egress through core's proxy to the recipe's hosts, tool allowlist | WordPerch only in 1.0 ([decision 3](#policy-decisions)) | Agent programs only |
| **Wasm component** (#94) | A Wasm runtime driven by the server | Memory isolation; only the host functions its permissions grant; CPU, memory and time limits | Third parties, through the signed registry (#95), after 1.0 ([decision 1](#policy-decisions)) | Third-party plugins and the later slots |
| **Native protocol** (#89) | A library server elsewhere that speaks the WordPerch Library Protocol | Network boundary; it sees only what the protocol sends | The library's own developers | Libraries that adopt the protocol |

A recipe contains no code that runs in the server. It is a manifest and a Containerfile: the vendor's official download URL, version, checksum or signature source, launch mode (ACP, stream-JSON or app server), egress hosts and the tool allowlist. Core builds the image, verifies it, runs canaries and owns every flag the program starts with. A Wasm component and a JAR implement the same contract, so a plugin can move from one tier to the other without the reader seeing a difference.

### Alternatives considered

| Option | Why not chosen |
| --- | --- |
| **Everything as Wasm now**, as #87 first stated | Blocks #89 and #96 on #94, whose JVM hosting of the Component Model is still an open research question. Agent programs cannot run in Wasm at all, and #154 already decided containers for them. Kept as the target for third-party code. |
| **JARs for everyone, including third parties** | Nothing stops a JAR from reading the database file, the encryption key or another reader's data. The JDK no longer offers an in-process sandbox. |
| **Every plugin in its own container or process** | Strong isolation, but a household without Docker or Podman would lose reading and HTTP Intelligence. #154 rules that out. It also adds a process per plugin for simple lookups such as Open Library. |
| **Plugins as remote web services only** | Fits libraries that speak a protocol (kept as the native protocol tier), but asks every household to run extra services and sends data off the server by default. |

## Crossing the boundary

- **Contracts.** Each slot is a Kotlin interface in `plugins/api`, versioned by the plugin API major and minor (`PluginApi`). A minor adds; a major breaks and keeps a shim for one major. When the Wasm host lands, WIT becomes the source of truth and the Kotlin interfaces are checked against it. The library contract is also published as an HTTP protocol (#89). All three are generated from or tested against one definition.
- **Data in.** A plugin receives only what core already selected for one task: a fenced evidence packet inside an `ExecutionPlan` for AI, catalog fields for metadata, a reader's linked-account handle for a library. No plugin can ask for book text on its own.
- **Data out.** Typed results only. Core validates quotes, offsets, sizes and categories before anything is shown or saved. A write to notes, highlights or the catalog is a proposal the reader or curator approves.
- **Permissions.** The current names map as follows. [Extension points](extension-points.md#permissions-per-slot) (#106) adds the per-slot data scopes when a slot first needs them.

  | Today | New model |
  | --- | --- |
  | `network:<host>` | Kept. Enforced by `PluginHttp` in process, by the egress proxy for recipes and by the HTTP host function for Wasm. Shown at approval and recorded in receipts. |
  | `storage` | Kept. Per plugin for owner-installed plugins; per reader and plugin for reader-installed ones (#94, #95). |
  | `library:read` | Becomes `catalog:read`: titles, authors, identifiers and covers. No reading state. |
  | `text:read` | No longer a standing grant. It becomes the declaration "receives passages", shown at approval and consent. Text arrives only inside a task the reader started, already fenced. |
  | — | `text:narrate` (#104): whole chapters for narration, beyond the fence, because the reader is about to hear them. It needs its own approval, consent and per-book opt-out. |
  | — | New data scopes from #106, such as `notes:read`, `highlights:propose` and `history:read`, each limited by the fence. |

- **UI.** Plugins contribute `ViewNode` trees to host slots (`HOME`, `BOOK_DETAIL`, `SETTINGS` and, since #107, `READER`), with actions that run on the server: see [Plugin UI as data](plugin-ui.md). Store rules for each slot come from #105.
- **Secrets.** A plugin reads its `SECRET` settings and per-reader credential handles through `PluginContext`. It never persists a secret itself. Harness sign-in uses the program's own flow, relayed by core (#101).
- **Streaming and cancellation.** In process: coroutines and `Flow`. Recipes: the harness protocol, where cancelling must close the upstream request. The [OpenCode trial](../intelligence/provider-lab.md#opencode-sandbox-trial--december-13-2026) saw the connection close but could not confirm the provider stopped ([#159](https://github.com/StevenBuglione/wordperch/issues/159)). Wasm: decided in #94.

## Packaging and trust

A plugin package is a manifest plus one payload: none (built-in), a JAR, a recipe or a Wasm component. `plugin.json` keeps today's fields (`id`, `name`, `version`, `api`, `permissions`, `settings`) and gains:

- `kind`: `builtin`, `jar`, `recipe` or `wasm`;
- `slots`: the contracts it implements;
- `dataHandling`: destination (local, household, provider), retention, training use and payer, shown in consent and approval screens (#96);
- for recipes, the vendor source, version, checksum or signature, launch mode, egress hosts and tool allowlist.

| Trust level | Payload | Approval |
| --- | --- | --- |
| **Core** | Built-in | Ships with the release. Each provider is still off until the owner enables it and readers consent, as today. |
| **First party** | JAR, recipe or Wasm, signed by the WordPerch release | Bundled. The owner approves its permissions once per version that changes them. |
| **Owner-installed** | JAR today; Wasm once #94 lands | Only with the off-by-default developer setting, labelled "runs with the server's full rights". The owner uploads it and approves the exact permissions, as `PluginHost.approve` requires now. |
| **Registry** (#95) | Wasm only | Signed by its publisher, approved by the owner, installed by any reader for themselves. |

Every level stays subject to the same policy: the shipped capability list, owner policy, provider permission and reader consent. Plugin metadata can narrow that set but never widen it.

## Migration from today's code

Each step leaves the server working and is reviewable on its own. Steps 2 to 5 can run in parallel once step 1 lands.

1. **Contracts.** Add `LibraryProvider`, `ReadingAdapter` and `VoiceProvider` to `plugins/api` with the manifest fields above, as plugin API 1.1. Keep `ReadingAssistant` and `PluginReadingProvider` working. Add a check that `plugins/*` modules depend only on `plugins/api` and the shared runtimes, and that `plugins/api` depends on no server module. Rename `library:read` to `catalog:read` with the old name accepted as an alias.
2. **Ollama behind `ReadingAdapter`** (#96, the first deliverable below). Move `LocalReadingProvider` to a built-in `plugins/ollama` module. `ProviderRegistry` registers built-in adapters and plugin adapters through the same path.
3. **Kavita behind `LibraryProvider`** (#89). Move the Kavita client and its place and trust helpers to a built-in `plugins/kavita` module. `Library` and `Catalog` call the contract. Reader identity moves into core with Kavita as a linked account (#91), so the provider no longer authenticates readers.
4. **Harness runtime** (#154). Claude and the egress proxy already run on one core runtime (#175, #176). Next, it builds and runs recipes. Claude, Antigravity and OpenCode become first-party recipes (#155, #156, #157). The personal runtime and the runtime broker were retired in #260.
5. **Voice** (#104). Put server narration and dictation behind `VoiceProvider`, with device voices as the fallback.
6. **Wasm host and registry** (#94, #95). Port Open Library first, then the extension points from #106. JAR upload stays behind the developer setting.
7. **Portable server** (#97, #98). The contracts, not the Kotlin interfaces, are what a systems-language server implements.

## First deliverable: Ollama as a built-in AI provider

The smallest change that proves the boundary moves real code without changing behaviour.

**Status, December 14, 2026.** #96 replaced `ReadingAdapter` with `IntelligenceProvider`, and #169 put Ollama behind it as a built-in provider in `services/server` (`OllamaProvider`), not a `plugins/ollama` module: its prompts still use server types. Since #183 every task runs through the contract, with drafts for Ask, Word, X-Ray and the study sets (plugin API 1.3). The dependency check is in the root build. See [Ollama on the contract](../intelligence/provider-plugins.md#ollama-on-the-contract).

**Acceptance criteria**

- [ ] `plugins/api` declares `ReadingAdapter` and its plan, draft and capability types, matching the [contracts](../intelligence/contracts.md#adapter-interface), with `PluginApi.MINOR` raised.
- [ ] A `plugins/ollama` module implements it from today's `LocalReadingProvider`, including the digest pin, the loopback rule and every task the provider serves today.
- [ ] `services/server` reaches Ollama only through `ReadingAdapter`. Evidence selection, the fence, grants, consent, validation and receipts stay in `services/server` and are not reachable from the module.
- [ ] Plugin assistants (`ReadingAssistant`) keep working through the same registry.
- [ ] A dependency check fails the build if a `plugins/*` module depends on a server module.

**Verification**

- `tools/dev/gradlew :plugins:api:test :plugins:ollama:test :plugins:open-library:test :services:plugin-host:test :services:server:test` passes with no changes to existing test expectations.
- The Ollama pin, second-reader denial, consent and cancellation tests from the [Ollama pass condition](../intelligence/providers.md#ollama) still pass.
- Responses from `/api/v2/providers` and an Explain on the sample stack are unchanged, using synthetic text.

## Policy decisions

Decided December 13, 2026, by the parent session under authority delegated by the owner. Each answer follows the recommendation this record first proposed.

1. **No third-party plugins in 1.0.** 1.0 ships core, built-in providers and first-party plugins signed with each release. Owner-uploaded JARs need an off-by-default developer setting labelled "runs with the server's full rights". Third-party plugins come with the Wasm host and the signed registry (#94, #95). This keeps the principle from #104 that the household owner decides what runs on their server, and makes clear what a JAR can reach.
2. **#87 is amended.** Its "plugins run only on the server as sandboxed WebAssembly components" now reads: "Third-party plugin code runs as WebAssembly. WordPerch's own providers are compiled in behind the same contracts. Agent programs run in managed containers from recipes (#154)." #94 no longer blocks #96 or #104, and #95 no longer blocks #104. Their first deliverables need no Wasm host. Third-party voice plugins still wait for #94 and #95.
3. **Only WordPerch supplies harness recipes in 1.0.** A recipe decides which binary runs and which hosts it may reach, so a changed recipe is a changed sandbox. Owner-edited recipes come later, with their own review and the "Unmanaged" label from #154.
