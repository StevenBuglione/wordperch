# Core boundary and plugin model

[Implementation plan](../README.md) · [Intelligence providers](../intelligence/providers.md) · [Intelligence contracts](../intelligence/contracts.md) · [Server map](../../contributing/rust.md#server-map)

**Decision record · December 13, 2026 · [#88](https://github.com/StevenBuglione/wordperch/issues/88), under the pluggable platform objective [#87](https://github.com/StevenBuglione/wordperch/issues/87).** This is the founding record for the platform work. [#89](https://github.com/StevenBuglione/wordperch/issues/89) (library), [#96](https://github.com/StevenBuglione/wordperch/issues/96) (AI providers), [#94](https://github.com/StevenBuglione/wordperch/issues/94) (Wasm runtime), [#106](https://github.com/StevenBuglione/wordperch/issues/106) (extension points) and [#154](https://github.com/StevenBuglione/wordperch/issues/154) (agent containers) build on it. The [policy decisions](#policy-decisions) settle third-party plugins, the WebAssembly scope and who supplies recipes.

## Decision

1. **Plugins supply capabilities. Core enforces policy.** A plugin never decides who may read what, which text leaves the server, whether the reader consented, or what is saved. Core does all of that before a plugin is called and checks everything a plugin returns.
2. **One contract per capability, several ways to run it.** Each capability (library, metadata, AI, voice and the later slots in #106) has one versioned contract. An implementation can be compiled into the server, built as a container from a recipe or loaded as a WebAssembly component. Core applies the same policy to every one.
3. **Isolation follows trust, not convenience.** Code WordPerch ships runs in process. Agent programs such as Claude Code, Codex, Antigravity and OpenCode run only in core's managed containers (#154). Code from anyone else runs only as a WebAssembly component (#94), installed from a signed registry (#95).
4. **Contracts first, runtimes later.** The library contract (#89) and the AI contract (#96) began as Rust traits with compiled-in implementations. Since #308 a plugin can supply a library, an agent program, a voice agent or reading aloud, through the contracts the [plugin kit](plugin-kit.md) publishes. OpenRouter, Codex and Claude still have provider code in the server (#310).
5. **Plugins add UI only as data.** Clients render the closed view catalog with their own components. No plugin code reaches a phone, TV or browser.

## What exists today

| Piece | Code | What it does now |
| --- | --- | --- |
| Plugin API 2.0 | [`plugins/wit`](../../../plugins/wit), the [`wordperch-plugin` SDK](../../../plugins/sdk/rust) and the [plugin kit](plugin-kit.md) | The `wordperch-plugin` world: `endpoints`, `views`, `hooks`, `metadata`, `assistants` and `schedules`. Permissions are `storage`, `library:read`, `text:read`, `network:<host>` and `events:<kind>`. |
| Plugin host | [`crates/plugins`](../../../crates/plugins) | Loads WebAssembly components from the plugins directory while the server runs, in wasmtime with no WASI. The owner must approve the exact permissions a version asks for. |
| Server bridge | `crates/http/src/api/plugins` | Admin install, approve, enable, settings and removal. Plugin endpoints, views and `/books/{id}/suggestions`. |
| First plugin | [`wordperch-plugins/plugins/openlibrary`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary) | A metadata source, a book-detail view and an [outside source](outside-sources.md) about people. |
| Library | [`crates/kavita`](../../../crates/kavita), [`crates/library`](../../../crates/library) | Kavita is the first [library provider](library-provider.md). Readers connect their own Kavita account from inside WordPerch (`/api/v2/me/credentials/library/kavita`). It never signs anyone in. The catalog reaches Kavita only through the contract, and Kavita's place (`wordperch_core::reading::kavita`) stays in core. |
| AI | [`crates/intelligence`](../../../crates/intelligence) (`gate`, `tasks`), [`crates/providers`](../../../crates/providers), [`crates/agents`](../../../crates/agents) | Readers' own accounts: Claude, Codex and OpenCode, each in a container on the [agent runtime](agent-runtime.md), and plugin assistants. The server runs no models of its own. An [agent harness plugin](harness-contract.md) can bring another program, as Antigravity's does. |
| Voice | `wordperch_intelligence::voice`, `apps/flutter/lib/reader/voice` | Device speech for Listen. Talk, the live voice conversation, runs through any [voice agent](voice-agents.md): a harness's own voice, the owner's voice service or a plugin. A plugin can also supply the [reading aloud](plugin-kit.md#kinds-and-where-they-run-today) voice. |

The Claude route shows the container pattern: the agent runtime refuses to run without a container engine, refuses a rootful one unless the operator allows it, and starts the program nowhere else.

## What stays in core

Core is everything whose failure would leak a reader's data, spoil a book, spend someone's account or lose durable state. None of it can be replaced by a plugin, and no plugin gets a hook that skips it.

| Responsibility | Why core | Code that stays |
| --- | --- | --- |
| **Identity, sessions and roles** | Every other check starts from who is asking. One WordPerch account per reader (#87). | `wordperch_accounts` (`local`, `passkeys`, `outside`, `identity`, `reader`, `owner`), `crates/http/src/api/local.rs`. [Every way in](independent-accounts.md#every-way-in) is listed and tested. A library is a connection (#91), not an identity. |
| **Durable state and recovery** | Existing libraries must upgrade; backups must be complete. | SQLite schema in `crates/store/migrations`, backups in `wordperch-store`. Plugins get only their own `plugin_storage` rows, never SQL. |
| **Reading state and the spoiler fence** | The fence is the product's central promise. | `wordperch_core::reading` (`coverage`, `checkpoint`, `shared`), `wordperch_reading::evidence` (`confirmed_reach`). |
| **Edition content and anchors** | Positions, notes and coverage depend on one parse of the book (`./tools/verify fixture-parity`). | `wordperch-content`. A library plugin supplies bytes and a content hash; core parses. |
| **Notes, highlights, bookmarks and study saves** | Readers' own writing. Plugins may *propose* changes; the reader approves. | `wordperch_library` (`notes`, `highlights`, `bookmarks`, `suggestions`), `wordperch_reading::prepared::carry_over`, `wordperch-study`. |
| **Evidence selection** | Core alone chooses which text leaves the server, already limited by the fence and per-book privacy. | `wordperch_intelligence::rules::scope` (`ask_scope`), `wordperch_intelligence::assistant`. |
| **Result validation** | A provider cannot invent a quote or a write. | The draft checks in `wordperch_providers` and the `CheckedResult` rule in the [contracts](../intelligence/contracts.md#adapter-interface). |
| **Consent, grants and policy** | The effective set is the intersection of shipped list, owner policy, provider permission and reader consent ([providers](../intelligence/providers.md#decision-record)). | `wordperch_intelligence::gate` (no silent fallback), `consents`, `preferences` (`ai_preference`, `ai_book_policy`), plugin approvals in `plugin_installation`. |
| **Receipts and usage** | Readers review which text left, where it went and what it cost. An agent program has no web search and reaches only its own service, so its answer's receipt covers it. | The receipt written by `wordperch_intelligence::gate`, `usage` (`ai_operation`), `wordperch_speech` (`speech_receipt`). See [what leaves the server](#what-leaves-the-server). |
| **Credential custody** | Secrets live in one audited place; plugins get a handle, not a store of their own. | Plugin `secret` settings, the per-reader vault (`wordperch_accounts::vault`, #91, #101). Harness sign-in files stay in the reader's own volume, which core mounts but never opens. |
| **Sandbox and egress enforcement** | A sandbox the plugin configures is not a sandbox. | The container runtime and egress proxy in `wordperch-agents` (#154): the [agent runtime](agent-runtime.md); the plugin host and its permission checks; the WordPerch MCP server's own checks (#109). |
| **Plugin lifecycle and trust** | Install, approval, upgrade, removal and the registry. | `wordperch-plugins`, the registry (#95). |
| **API, UI shell and catalog** | One HTTP contract and one Flutter UI across every device. | `contracts/v2`, `wordperch-contract`, `wordperch-http`, `apps/flutter`, the view renderer (`apps/flutter/lib/reader/plugins`). |
| **Devices and notifications** | Pairing and push carry session authority. | `wordperch_accounts::display`, `wordperch_notify::push`. |

### What leaves the server

Every way text can leave, checked in the code on December 27, 2026.

| Way | What is sent | Where a reader looks it up |
| --- | --- | --- |
| AI answers: Ask, Explain, Recap, Quiz, Word, X-Ray, comparing models, study questions, tidying notes, helpers, matching a book | The question, passages up to the reader's place and what the model looks up | Requests and costs. A provider can't be called without the gate's receipt (`Provider::run`). |
| Chapter summaries | A chapter | Requests and costs of the person who asked for them |
| Talk | The voice, the passage and what the model looks up during the call | Requests and costs, one entry for each call |
| Reading aloud with a speech service or a plugin | The passages, as they are played | Requests and costs, [one entry for each stretch of listening](reading-aloud.md#what-was-sent) |
| Automations: webhook, Readwise or a plugin | The highlights, notes and events the reader chose | Recent sends, on each [automation](automations.md) |
| An AI app the reader connected (MCP) | What the app asks for, up to 12,000 characters of a book a day | The app's own list, under its [token](mcp.md) |
| A reading app (OPDS) | A whole book, at the reader's request | The app's own list of [downloads](opds.md) |
| Notifications | The title and words of an inbox item, encrypted for the device. An iPhone gets only a signal to look. | The inbox |
| Facts about books and authors | Titles, authors and identifiers. No text and no reader. | No entry. The owner chooses the [sources](outside-sources.md). |
| The connected library | The reader's place and reading lists, under their own account there | No entry. It is their own library. |
| Backups | Everything, encrypted before it leaves | The owner's [backups](backup-storage.md) |
| A voice's sample, and the owner's test of a voice service | A fixed sentence, nothing from a book | No entry |

Two ways don't pass through the server, so it can't record them. Speech input uses the browser's or phone's own
recognition. In a browser, WordPerch asks once before that. A voice of the device is made there, except that some
browsers offer online voices beside their own, and those send the text to the browser's maker. One of those reads only
after a yes, and never a private book ([Voices on the device](reading-aloud.md#voices-on-the-device)). The apps leave
such voices out.

## What becomes a plugin

Each row is a capability contract, or *slot*. #106 owns the complete list and the per-slot data scopes, recorded in [Extension points](extension-points.md); this record fixes the first ones and where today's code goes.

| Slot | Contract | First implementations | Runs as | Today's code that moves |
| --- | --- | --- | --- | --- |
| **Library** (#89) | `LibraryProvider`: catalog, content bytes and hash, per-reader access checks, account linking; optional progress write-back, annotations and reading lists | Kavita | Wasm, on the shelf | Done: the [Kavita plugin](kavita-component.md). The catalog stays as core's mirror. |
| **Metadata** | The `metadata` interface, and `facts` for [outside sources](outside-sources.md) | Open Library, Wikipedia | Wasm | Nothing; they are already plugins. |
| **AI provider over HTTP** (#96) | The provider contract from the [contracts](../intelligence/contracts.md#adapter-interface): describe capabilities, list models, run one bounded plan, stream, cancel, return a draft and usage | OpenRouter, through OpenCode ([route per task](../intelligence/provider-plugins.md#route-per-task)) | Built-in | Done: `wordperch_providers`. |
| **AI provider through an agent program** (#96, #154) | The same contract, implemented by core's harness runtime from a **recipe** | Claude Code (#155), Antigravity (#156), OpenCode (#157), Codex | Container, with a Wasm translator | Claude, Codex and OpenCode run on core's [agent runtime](agent-runtime.md) behind the egress proxy container (#175), each through a translator that keeps the [agent harness contract](harness-contract.md). A plugin can bring another program with its recipe and translator; Antigravity does. |
| **Voice** (#104) | `VoiceProvider`: speech out (narration), speech in (dictation) and live turns, each with declared destination and data handling | A speech service the owner runs, then Codex live voice | Built-in or Wasm, container for agent-based voice | Live turns are done: `VoiceAgent` in `crates/voice-api` ([Voice agents](voice-agents.md)), which a plugin can supply. Reading aloud from a server is done: `crates/speech-api`, by the owner's own service or a plugin. Device voices stay the client default for Listen. The player, Listen position, audio cache and receipts stay in core. |
| **Later slots** (#106) | Dictionary and translation, export and sync targets (#108), sign-in providers, Home rows (#99), hooks | — | Built-in or Wasm | — |

The device-side personal runtime (the desktop connector, `apps/personal` and the runtime broker's personal path) was never a plugin. Server-side providers replaced it, and it was retired in #260.

## How a plugin runs

| Tier | Runs where | Isolation | Who may supply it | Used for |
| --- | --- | --- | --- | --- |
| **Built-in** | In the server, compiled in | None; it is server code | WordPerch | HTTP AI providers, device voice |
| **Recipe** | A managed container per reader and provider (#154) | Non-root, read-only root, no capabilities, tmpfs work folder, the reader's volume only, egress through core's proxy to the recipe's hosts, tool allowlist | WordPerch. Anyone else, through a registry the owner trusts or an [agent harness plugin](harness-contract.md), once the owner turns on developer plugins ([decision 3](#policy-decisions)) | Agent programs only |
| **Wasm component** (#94) | wasmtime, in the server's process | Memory isolation; only the host functions its permissions grant; CPU, memory and time limits | WordPerch. Anyone else, by upload or through the signed registry (#95), once the owner turns on developer plugins ([decision 1](#policy-decisions)) | Open Library, the samples, third-party plugins and the later slots |
| **Native protocol** (#89) | A library server elsewhere that speaks the WordPerch Library Protocol | Network boundary; it sees only what the protocol sends | The library's own developers | Libraries that adopt the protocol, through a [library plugin](plugin-kit.md) that speaks it |

A recipe contains no code that runs in the server. It is one [signed JSON file](agent-recipes.md): the vendor's official download URL, version, checksum, launch mode (ACP, stream-JSON or app server), egress hosts and the tool allowlist. Core builds the image, verifies it, runs canaries and owns every flag the program starts with. A built-in provider and a Wasm component implement the same contract, so a provider can move from one tier to the other without the reader seeing a difference.

### Alternatives considered

| Option | Why not chosen |
| --- | --- |
| **Everything as Wasm**, as #87 first stated | Agent programs cannot run in Wasm at all, and #154 decided containers for them. The AI providers stay compiled in until a plugin needs to supply one. Wasm stays the target for third-party code. |
| **Native plugins in the server's process** | Nothing would stop native code from reading the database file, the encryption key or another reader's data. There is no in-process sandbox for it. |
| **Every plugin in its own container or process** | Strong isolation, but a household without Podman would lose reading and HTTP Intelligence. #154 rules that out, and [#307](https://github.com/StevenBuglione/wordperch/issues/307), which made Podman the only engine, keeps that rule. It also adds a process per plugin for simple lookups such as Open Library. |
| **Plugins as remote web services only** | Fits libraries that speak a protocol (kept as the native protocol tier), but asks every household to run extra services and sends data off the server by default. |

## Crossing the boundary

- **Contracts.** Each slot is a Rust trait in the server and a WIT interface in `plugins/wit`, versioned by the plugin API major and minor. A minor adds; a major breaks. The library contract is also published as an HTTP protocol (#89). The contract kits in `wordperch-testkit` run the same checks against each form.
- **Data in.** A plugin receives only what core already selected for one task: a fenced evidence packet inside a plan for AI, catalog fields for metadata, a reader's linked-account handle for a library. No plugin can ask for book text on its own.
- **Data out.** Typed results only. Core validates quotes, offsets, sizes and categories before anything is shown or saved. A write to notes, highlights or the catalog is a proposal the reader or curator approves.
- **Permissions.** The current names map as follows. [Extension points](extension-points.md#permissions-per-slot) (#106) adds the per-slot data scopes when a slot first needs them.

  | Today | New model |
  | --- | --- |
  | `network:<host>` | Kept. Enforced by the egress proxy for recipes and by the `http` host import for Wasm. Shown at approval and recorded in receipts. |
  | `storage` | Kept. Per plugin for owner-installed plugins; per reader and plugin for reader-installed ones (#94, #95). |
  | `library:read` | Becomes `catalog:read`: titles, authors, identifiers and covers. No reading state. |
  | `text:read` | No longer a standing grant. It becomes the declaration "receives passages", shown at approval and consent. Text arrives only inside a task the reader started, already fenced. |
  | — | `text:narrate` (#104): whole chapters for narration, beyond the fence, because the reader is about to hear them. It needs its own approval, consent and per-book opt-out. |
  | — | New data scopes from #106, such as `notes:read`, `highlights:propose` and `history:read`, each limited by the fence. |

- **UI.** Plugins contribute view trees to host slots (`home`, `book-detail`, `settings` and, since #107, `reader`), with actions that run on the server: see [Plugin UI as data](plugin-ui.md). Store rules for each slot come from #105.
- **Secrets.** A plugin reads its `secret` settings through the `settings` import. It never persists a secret itself. Harness sign-in uses the program's own flow, relayed by core (#101).
- **Streaming and cancellation.** In process: async streams. Recipes: the harness protocol, where cancelling must close the upstream request. The [OpenCode trial](../intelligence/provider-lab.md#opencode-sandbox-trial--december-13-2026) saw the connection close but could not confirm the provider stopped ([#159](https://github.com/StevenBuglione/wordperch/issues/159)). Wasm: each call has a deadline and fuel.

## Packaging and trust

A plugin package is a manifest plus one payload: none (built-in), a recipe or a Wasm component. `plugin.json` has the fields `id`, `name`, `version`, `api`, `permissions` and `settings`. Planned additions:

- `kind`: `builtin`, `recipe` or `wasm`;
- `slots`: the contracts it implements;
- `dataHandling`: destination (local, household, provider), retention, training use and payer, shown in consent and approval screens (#96);
- for recipes, the vendor source, version, checksum or signature, launch mode, egress hosts and tool allowlist.

| Trust level | Payload | Approval |
| --- | --- | --- |
| **Core** | Built-in | Ships with the release. Each provider is still off until the owner enables it and readers consent, as today. |
| **First party** | Recipe or Wasm, signed by the WordPerch release | Bundled. The owner approves its permissions once per version that changes them. |
| **Owner-installed** | Wasm | Uploaded by the owner in Admin, who approves the exact permissions (`Host::approve`). |
| **Registry** (#95) | Wasm only | Signed by its publisher, approved by the owner, installed by any reader for themselves. |

Every level stays subject to the same policy: the shipped capability list, owner policy, provider permission and reader consent. Plugin metadata can narrow that set but never widen it.

## Status

- **Contracts.** The library and AI provider contracts are Rust traits with WIT worlds for the contract kits (#89, #96).
- **Kavita behind the library contract** (#89, #173). Done.
- **Harness runtime** (#154). Claude, Codex and OpenCode run on one core runtime behind the egress proxy (#175, #176). The personal runtime and the runtime broker were retired in #260.
- **Wasm host and registry** (#94, #95, #269). Done: Open Library, the samples and the extension points from #106 are WebAssembly components.
- **Voice** (#104). Live voice and reading aloud each have a contract that plugins can keep (#308). Dictation on the server is still to come. Device voices are the fallback.
- **Local models.** Retired (#271). The server runs no models of its own.

## Policy decisions

Decided December 13, 2026, by the parent session under authority delegated by the owner. Each answer follows the recommendation this record first proposed.

1. **No third-party plugins in 1.0.** 1.0 ships core, built-in providers and first-party plugins signed with each release. Third-party plugins come with the Wasm host and the signed registry (#94, #95). This keeps the principle from #104 that the household owner decides what runs on their server. **Amended by [#309](https://github.com/StevenBuglione/wordperch/issues/309):** an owner can turn on [developer plugins](wasm-runtime.md#developer-plugins) to run anyone's plugin. It is off by default and changes none of the rules in this record.
2. **#87 is amended.** Its "plugins run only on the server as sandboxed WebAssembly components" now reads: "Third-party plugin code runs as WebAssembly. WordPerch's own providers are compiled in behind the same contracts. Agent programs run in managed containers from recipes (#154)." **Amended by [#349](https://github.com/StevenBuglione/wordperch/issues/349):** a plugin package is never compiled in. Everything under `plugins` is [installed, listed and removable](plugin-kit.md#every-plugin-is-on-the-plugins-page). #94 no longer blocks #96 or #104, and #95 no longer blocks #104. Their first deliverables need no Wasm host. Third-party voice plugins still wait for #94 and #95.
3. **Only WordPerch supplies harness recipes in 1.0.** A recipe decides which binary runs and which hosts it may reach, so a changed recipe is a changed sandbox. Since #307 a recipe can also come from a registry whose key the owner added. It counts as not reviewed by WordPerch and can never ask for more than the [ceiling](agent-recipes.md#the-recipe) core keeps for that program. **Amended by [#309](https://github.com/StevenBuglione/wordperch/issues/309):** the developer setting allows recipes WordPerch didn't sign. Without it they are refused. **Extended by [#310](https://github.com/StevenBuglione/wordperch/issues/310):** a plugin can bring a recipe for a program WordPerch doesn't know. The owner sees its vendor, downloads, hosts and limits before approving it, and accepts the vendor's terms before anything is downloaded.
