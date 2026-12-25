# WordPerch 2.0

WordPerch brings a household’s Kavita library to the screens people read on. Each reader has a private place in every book, a notebook and a choice of Page, Focus or Listen. The core experience works without a model account.

**[Build a sample library](../contributing/README.md#run-a-sample-library)** · [Install the server](../../deploy/README.md) · [Check platform coverage](IMPLEMENTATION_STATUS.md) · [Owner checks](owner-checks.md)

## Implementation plan

| Area | Current approach | Next verification |
| --- | --- | --- |
| [Reading experience](../tv-redesign/ux-lockdown-handoff.md) | One Flutter UI across touch, keyboard and remote, the browser reader included. | Check real touch, directional focus, screen readers and reduced motion on target devices. |
| [Opening of the web reader](platform/web-opening.md) | The bird and its book while the web app loads: a picture in the page, scenes drawn in a worker, and warm-up in quiet moments (#386). | Safari on a real iPhone. |
| [WordPerch accounts](platform/independent-accounts.md) | Invitations, recovery, local credentials, browser passkeys and linked OIDC. | Test keychains and handoff on target devices. |
| [Roles and permissions](platform/permissions.md) | One account with an Admin or Reader role, decided by Cedar policies in one check. | A look at the role choice on a real phone. |
| [Phone app lock](platform/app-lock.md) | An optional password, Face ID or fingerprint before the phone app opens. | Test Face ID, Touch ID, fingerprints and the app switcher on real phones. |
| [Server and library](../contributing/rust.md#server-map) | The Rust server authenticates each reader, consults Kavita, prepares editions and owns durable reading data. | Exercise disconnection, access changes and recovery with two readers. |
| [Study and Intelligence](11-intelligence.md) | Source-based study is available without a model. Provider and voice previews are isolated. | Follow [account and task qualification](intelligence/qualification.md) before enabling any new provider. |
| [Plugins and core boundary](platform/core-boundary.md) | Core owns identity, reading state, the spoiler fence, consent, receipts and sandboxes. Library, AI and voice become plugins behind versioned contracts. | Retire the local Ollama paths (#271), then put Kavita behind the library contract (#209). |
| [Plugin developer kit](platform/plugin-kit.md) | Anyone can make a library, reading-aloud, background-music, agent harness or reading assistant plugin with `wordperch-plugin new`, and test and package it with `wordperch-plugin test`, without a WordPerch checkout (#269, #309). | Publish the SDK on crates.io. Load AI-provider plugins once #191 lands. |
| [Automations and hooks](platform/automations.md) | Readers send highlights, notes and reading milestones to a Markdown folder, a signed webhook, Readwise or a plugin hook, through a durable outbox that delivers at least once and in order. Private books send no text. | Scheduled triggers and two-way sync when a target needs them. |
| [Extension points](platform/extension-points.md) | Every place a plugin or agent extends WordPerch, with its API version, what it may and may not touch and the test that enforces it. Versioning, permissions per slot and ordering are decided. | Planned slots wait on #209, #191 and #104. |
| [App store compliance](platform/store-compliance.md) | Store builds stay thin clients: plugins run on the server, reach devices only as data, and are never sold or browsed in the apps. | Check each store submission against its checklist. |
| [WebAssembly plugin runtime](platform/wasm-runtime.md) | Plugins are WebAssembly components run by wasmtime in the Rust server (#269), with fuel, memory and time limits and no WASI. | None. |
| [Voice agents](platform/voice-agents.md) | One contract for Talk (#311): a harness's own voice, the owner's live voice service or a plugin. Tested with stand-ins and synthetic audio. | Check a real service and device, with the owner's approval. |
| [The agent behind the voice](intelligence/live-show.md) | A live conversation works in the reader's chat with the same agent, tools and memory as typing (#247), and draws while it talks. Tested with stand-ins only. | Run the owner's live check with a real account. |
| [Catching a returning reader up](intelligence/catch-up.md) | One page for someone who comes back to a book (#385): where they are, who is there and what is open, from what they have read, checked line by line, with a version without AI. The server part only, tested with a pretend model. | Read real answers for two books, with the owner's approval. Build the page in the app. |
| [Agent harness contract](platform/harness-contract.md) | A harness plugin is a recipe plus a Wasm translator with no imports (#310). OpenCode, Codex and Claude run on it, and a plugin can bring another vendor's program. | Try it with a real program once the owner approves one. |
| [Reading aloud](platform/reading-aloud.md) | Listen can use a speech service the owner connects by address, or a plugin (#309). Readers agree first, and private books are never sent. | Check playback on real devices. |
| [Background music](platform/background-music.md) | The server streams the owner's own music files, or a plugin's, to readers the owner chose, and keeps each reader's music for a book and its chapters (#113). | Design the phone screens with the owner, then check playback on real devices. |
| [Audiobooks](platform/audiobooks.md) | The server finds audiobooks in a folder library, reads their chapters, streams them to a reader or a paired TV and keeps each reader's place (#127). | Agree the Listen screen, then build it. |
| [Plugin UI as data](platform/plugin-ui.md) | Plugins add settings pages, a card on a book's Details and an entry in the reader's More menu as data from a closed catalog. The apps draw it with the kit; every action runs on the server, so nothing runs on a device. | Store rules for each slot with #105. |
| [Books people add themselves](platform/added-books.md) | Readers and admins add book files from the app. The server keeps them in a library of its own, private or for everyone, and in every backup (#374). | Fit books into series and authors, look details up, and build the phone screens. |
| [Settings on a phone](platform/phone-settings.md) | One page of settings, with Your server for admins (#318). The map of where each earlier page went. | Review tablets, the web and TV. |
| [Credential vault](platform/credential-vault.md) | Each reader's library accounts and AI keys are sealed on the server under a key of their own, wrapped by the installation key. Clients get a handle and a state, never a value. | Let #172 and #101 read and write their slots. |
| [Operations](WP-10-OPERATIONS.md) | Build from source and run the local Docker Compose checks. Preserve state, assets and the encryption key. | Rehearse upgrades, rollback and private ingress on the target host. |

For implementation decisions, use the [code map](../contributing/README.md#find-the-code), [HTTP contract](../../contracts/v2/setup.openapi.json) and [verification record](IMPLEMENTATION_STATUS.md). The [original plans and dated experiments](https://github.com/StevenBuglione/wordperch/tree/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0) are preserved with their source revision.
