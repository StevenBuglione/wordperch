# WordPerch 2.0

WordPerch brings a household’s Kavita library to the screens people read on. Each reader has a private place in every book, a notebook and a choice of Page, Focus or Listen. The core experience works without a model account.

**[Build a sample library](../contributing/README.md#run-a-sample-library)** · [Install the server](../../deploy/README.md) · [Check platform coverage](IMPLEMENTATION_STATUS.md) · [Owner checks](owner-checks.md)

## Implementation plan

| Area | Current approach | Next verification |
| --- | --- | --- |
| [Reading experience](../tv-redesign/ux-lockdown-handoff.md) | One Compose UI across touch, keyboard and remote. Kotlin/Wasm supplies every browser screen. | Check real touch, directional focus, screen readers and reduced motion on target devices. |
| [Server and library](../../services/server/README.md) | The Kotlin server authenticates each reader, consults Kavita, prepares editions and owns durable reading data. | Exercise disconnection, access changes and recovery with two readers. |
| [Study and Intelligence](11-intelligence.md) | Source-based study is available without a model. Provider and voice previews are isolated. | Follow [account and task qualification](intelligence/qualification.md) before enabling any new provider. |
| [Plugins and core boundary](platform/core-boundary.md) | Core owns identity, reading state, the spoiler fence, consent, receipts and sandboxes. Library, AI and voice become plugins behind versioned contracts. | Move Ollama behind the AI provider contract, then Kavita behind the library contract. |
| [Plugin developer kit](platform/plugin-kit.md) | A coding agent scaffolds a library, AI provider or reading assistant plugin, follows its guide, and proves it with the kind's contract suite and the manifest check. | Load library and AI-provider plugins once #90 and #191 land; WIT SDKs with #94. |
| [Automations and hooks](platform/automations.md) | Readers send highlights, notes and reading milestones to a Markdown folder, a signed webhook, Readwise or a plugin hook, through a durable outbox that delivers at least once and in order. Private books send no text. | Scheduled triggers and two-way sync when a target needs them. |
| [Extension points](platform/extension-points.md) | Every place a plugin or agent extends WordPerch, with its API version, what it may and may not touch and the test that enforces it. Versioning, permissions per slot and ordering are decided. | Planned slots wait on #90, #191, #104 and #94. |
| [App store compliance](platform/store-compliance.md) | Store builds stay thin clients: plugins run on the server, reach devices only as data, are never sold or browsed in the apps, and `DeviceBundleTest` fails if a store build could run plugin code. | Check each store submission against its checklist. |
| [WebAssembly plugin runtime](platform/wasm-runtime.md) | Spike (#94): Hello Library in Rust runs on Chicory inside the plugin host, passes the library contract on both engines and is held to granted imports, a memory cap and a time limit. Off by default. | Load third-party library plugins as Wasm once #95 lands and the server opens library providers from plugins; compile each module once. |
| [Plugin UI as data](platform/plugin-ui.md) | Plugins add settings pages, a card on a book's Details and an entry in the reader's More menu as data from a closed catalog. The apps draw it with the kit; every action runs on the server, so nothing runs on a device. | Store rules for each slot with #105. |
| [Credential vault](platform/credential-vault.md) | Each reader's library accounts and AI keys are sealed on the server under a key of their own, wrapped by the installation key. Clients get a handle and a state, never a value. | Let #172 and #101 read and write their slots. |
| [Operations](WP-10-OPERATIONS.md) | Build from source and run local Compose checks. Preserve state, assets and the encryption key. | Rehearse upgrades, rollback and private ingress on the target host. |

For implementation decisions, use the [code map](../contributing/README.md#find-the-code), [HTTP contract](../../contracts/v2/setup.openapi.json) and [verification record](IMPLEMENTATION_STATUS.md). The [original plans and dated experiments](https://github.com/StevenBuglione/wordperch/tree/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0) are preserved with their source revision.
