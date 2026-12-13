# Architecture and design

> V1 reference for migration. For the current Compose apps and web checks, see [WordPerch 2.0](README.md#wordperch-20).

## Processes and boundaries

```mermaid
flowchart LR
    W["Shared TypeScript EPUB reader"] --> E["Even adapter in Even Realities"]
    W --> I["Capacitor on iPhone"]
    W --> P["Perch Gateway on iPhone"]
    W --> H["Hosted reader in Safari or browser"]
    E --> G["G2 display, microphone and R1"]
    P --> G
    P --> L["Optional Even companion relay"]
    W <--> S["Private Python library gateway"]
    T["Android TV Compose host + shared TV JS"] <--> S
    L <--> S
    S <--> O["Kavita or calibre OPDS"]
    S <--> N["SQLite and Obsidian vault"]
    S <--> A["Configured AI, speech and image providers"]
    S --> B["Verified Synology snapshots"]
```

The TV browser review shares a renderer with the Android app. The production Android app fetches its own data through the Kotlin host. Opening the browser review by itself does not subscribe to a real TV session.

## Reader and library

| Layer | Owners | Rules to preserve |
| --- | --- | --- |
| Startup and shell | [main.ts](../../src/main.ts), [app.ts](../../src/app.ts), [phone-shell.tsx](../../src/phone-shell.tsx), [onboarding.tsx](../../src/onboarding.tsx) | One `mount` owns navigation, active book, reading actions, rendering, network retry and assistant hooks. Native host detection happens before choosing an Even transport. Startup restores a recent book or checkpoint where available. |
| Import and transfer | [import-book.ts](../../src/import-book.ts), [book-transfer.ts](../../src/book-transfer.ts), [pending-books.ts](../../src/pending-books.ts), [prepare-book.ts](../../src/prepare-book.ts) | A verified downloaded EPUB can open while saving its offline copy. Keep download, verification, preparation, storage and display states distinct. A retried or cancelled transfer must preserve the previous readable session. |
| Parsing and indexing | [epub.ts](../../src/epub.ts), [epub-worker.ts](../../src/epub-worker.ts), [words.ts](../../src/words.ts), [pages.ts](../../src/pages.ts) | Text EPUBs use spine, navigation/TOC, headings, cover and author metadata. Parsed EPUB/older progress can use whitespace coordinates. `legacyStarts` converts them into the current token stream. Phrase punctuation and contractions must remain readable. |
| Identity and cache | [library.ts](../../src/library.ts), [storage.ts](../../src/storage.ts), [indexed-store.ts](../../src/indexed-store.ts), [shelf.ts](../../src/shelf.ts) | A remote key uses source URL and catalog ID. Edition fingerprints identify file content. Imported matching text can merge with a downloaded item, retaining aliases and local progress. A changed edition invalidates old exact offsets and edition-sensitive cover/art data. |
| Playback and progress | [reader.ts](../../src/reader.ts), [cadence.ts](../../src/cadence.ts), [progress.ts](../../src/progress.ts), [widget-reading.ts](../../src/widget-reading.ts) and `schedule`, `choosePosition`, `saveInBackground`, `flush` in [app.ts](../../src/app.ts) | Page reading and word mode share a position. The target pace, punctuation dwell, output backpressure and accepted pace are separate. Track confirmed reading for spoiler boundaries. A seek changes position without establishing that all preceding text was read. |
| Remote bridge | [kavita.ts](../../src/kavita.ts), [flowread.py](../../server/flowread.py) | `Gateway` normalizes the URL, sets request timeouts/origin behavior, and carries optional bearer auth. Exact progress is edition-scoped and rejects stale timestamps. The transient `/session` feed mirrors the active glasses session. Kavita KOReader sync converts to its coarser spine location. |

Use `index` for a word index, `textOffset` for a character offset in the normalized text, and `spine` for the EPUB spine section. Reconcile coordinates before using one in the role of another. Keep edition, chapter and source quote together on notes, quizzes and generated views. Cover lookup has EPUB, download cache, OPDS and prepared TV artwork paths. Diagnose the one actually used on the reporting surface.

## Glasses and phone hosts

`HeadsetFrame` in [app.ts](../../src/app.ts) is the reader-to-display payload. [glasses-layout.ts](../../src/glasses-layout.ts) lays out the stable views using bundled Figtree, and [word-image.ts](../../src/word-image.ts) renders styled playback. [glasses.ts](../../src/glasses.ts) owns official SDK containers, frame scheduling, retries and reconnection. [events.ts](../../src/events.ts) normalizes ring and touch events before they reach app actions. [assistant-mic.ts](../../src/assistant-mic.ts), [voice-search.ts](../../src/voice-search.ts) and [dictation.ts](../../src/dictation.ts) arbitrate access to microphone capture.

The styled path composites one centered word with a bold focus letter at 16–56 px. It uses the firmware font above 400 WPM or when **System font** is selected. The word is intended to be the only visible content during playback. Pause restores metadata around it. The reader setting has a 100 WPM lower bound and the styled cutoff is a display-mode boundary. Native TV has its own 100–2400 WPM clamp. Neither numbers in Settings nor Bluetooth write timing prove the physical display cadence.

Perch inserts a native bridge before the official SDK code loads. [perch-host.ts](../../src/perch-host.ts) and [WordperchModule.swift](../../ios/Gateway/Gateway/WordperchModule.swift) exchange frames, inputs and voice requests. [Runtime.swift](../../ios/Gateway/Gateway/Runtime.swift) selects the active app. [DirectGlasses.swift](../../ios/Gateway/Gateway/DirectGlasses.swift) owns the Mentra SDK session and compressed bitmap or system-font transport. [DeviceVoice.swift](../../ios/Gateway/Gateway/DeviceVoice.swift) owns direct microphone streaming, audio playback and the route. The optional [companion](../../ios/Gateway/Companion/companion.ts) uses the official Even SDK and the in-memory [perch relay](../../server/perch_link.py). Treat the three display paths independently when diagnosing black screens, stale menus or locked playback.

The standalone Capacitor app has no direct G2 transport. Its [AssistantAudio.swift](../../ios/App/App/AssistantAudio.swift) plug-in starts a native background download and plays the reply on the selected iOS route when configured. The hosted reader service worker in [public/sw.js](../../public/sw.js) keeps the web shell available offline. Downloaded books, checkpoints and config live in the local app origin.

## Jeff, notes and grounding

1. [reading-assistant.ts](../../src/reading-assistant.ts) obtains the current book, chapter, source, quiz settings and screen context. [reader-voice-controls.ts](../../src/reader-voice-controls.ts) handles common local intents and chapter references. Ambiguous matched editions require a choice. Ordinary questions and clarifications preserve the reader's position.
2. [reader-tools.ts](../../src/reader-tools.ts) and [server/reader_tools.py](../../server/reader_tools.py) register schemas and carry an authenticated, short-lived tool turn. The app inspects and applies the action, then returns the result. Read context, deliberate navigation and other side effects use the same reader state as UI actions. The general reader-tools planner uses the configured Codex profile; selecting another model in the quiz picker does not retarget the whole assistant.
3. [server/notebook.py](../../server/notebook.py) supplies grounding, provider dispatch, batch quizzes and source validation. [reader_epub.py](../../server/reader_epub.py) can retrieve an edition-bound chapter from the actual EPUB. [chapter-companion.ts](../../src/chapter-companion.ts), [chapter_companion.py](../../server/chapter_companion.py) and [tv_workspace.py](../../server/tv_workspace.py) handle reading packets, recaps, evidence-backed cast and playback. Respect the requested and permitted scope. An explicit whole-chapter request can admit the whole named chapter subject to the current reader checks.
4. [assistant-speech.ts](../../src/assistant-speech.ts) uses Realtime/WebRTC on eligible Even/phone sessions and alternate gateway media delivery when needed. [live_voice.py](../../server/live_voice.py) manages the Codex app-server voice session. [live_voice_relay.py](../../server/live_voice_relay.py) prepares reply media. [voice_receiver.py](../../server/voice_receiver.py) manages opted-in native receiver sessions. Perch's separate speech stream uses [perch_speech.py](../../server/perch_speech.py). Mic ready, transcript ready, model answer, playback started, and audible in AirPods are five distinct checks.
5. [notebook.ts](../../src/notebook.ts) stores drafts and pending recording data in IndexedDB. [notebook-reader.tsx](../../src/notebook-reader.tsx) and [notebook-panel.tsx](../../src/notebook-panel.tsx) handle views and conflict choices. [dictations.py](../../server/dictations.py) persists and retries uploaded captures. Legacy notes are Markdown in the vault. New structured notes commit revisions and receipts to SQLite, carry a source anchor and preserved original text where applicable, and can be exported as Markdown and JSON in a ZIP.
6. The paired TV gets Jeff Live state through [tv_live.py](../../server/tv_live.py) and [tv_workspace.py](../../server/tv_workspace.py). The owner starts a session with one recently active display. Conversation updates carry a turn and revision. Save and Undo use stable identities and vault receipts. The TV can dismiss, save or undo through scoped actions. The durable table stores the most recent session snapshot. General presentation and guided narration still have in-memory process state.

Narration advances after the native host has reported the board/step and the phone has finished the audio segment. A visual acceptance or quote check doesn't prove that the correct audio was heard. Cover artwork, cast portraits, textual character facts and relationship claims have different evidence pipelines. Public character lookups are used for appearance and source credit. Keep plot facts scoped to the authorized text.

### Make a contribution at the correct boundary

| Change | Where to start | Related behavior to verify |
| --- | --- | --- |
| Add a Wordperch voice control | Define the tool in [reader_tools.py](../../server/reader_tools.py), route it through [reader-tools.ts](../../src/reader-tools.ts), and apply it via `executeReaderTool` in [app.ts](../../src/app.ts). | An out-of-date selection or a missing edition safely rejects the action. Clarifying, executing and speaking confirmation are separate steps. |
| Add a Jeff Live visual | Define the bounded payload in [tv_live.py](../../server/tv_live.py), produce it from the grounded result in [reading-assistant.ts](../../src/reading-assistant.ts), and render it in [tv-live.js](../tv-redesign/pen/tv-live.js). | Preserve the source, pending and error views, stable focus, close behavior, current turn order and fallback on old clients. |
| Add a TV route or control | Add shared rendering and focus, then connect both `preview.js` and the native host's `fromBrowser`, `webAction` or presentation handler as appropriate. | Back from a deep link and a nested detail, and verify D-pad and keyboard access. A Pen-only route has no effect on the installed APK. |
| Change pagination or tokenization | Start with [words.ts](../../src/words.ts), [epub.ts](../../src/epub.ts) and [pages.ts](../../src/pages.ts). Inspect [the TV exporter](../tv-redesign/pen/export-tv-edition.mjs) and the Android locator code before changing persistent coordinates. | Existing local, gateway and TV bookmarks still restore to the same text. Preserve apostrophes, quoted punctuation and chapter/end boundaries. |
| Change saved note format | Use [notebook.py](../../server/notebook.py) and [notebook.ts](../../src/notebook.ts) as the persistence contract. Update the readers and TV projection that consume the result. | Read old records and preserve source and ID. Verify operation replay, stale revisions, Undo, and recovery with an old vault and a fresh SQLite DB. |

`inspect_reader`, library search/listing, contents, text excerpt and download status are read actions. Edition open and deliberate navigation, playback settings, display settings, views, choices, scrolling and download cancellation use the normal reader controls. The MCP endpoint also requires gateway authentication. Live tool execution uses the active turn capability, schema and result receipts. The TV presentation endpoints are another interface; adding a reader MCP tool alone does not add an action to the TV.

## Android TV and design sources

| File or group | Responsibility |
| --- | --- |
| [MainActivity.kt](../../android-tv/app/src/main/java/com/wordperch/tv/MainActivity.kt) | Connection, screen state, routes, display polling, companion actions, reading loop and pending bookmarks. |
| [BrowseWeb.kt](../../android-tv/app/src/main/java/com/wordperch/tv/BrowseWeb.kt), [Gateway.kt](../../android-tv/app/src/main/java/com/wordperch/tv/Gateway.kt), [TvEdition.kt](../../android-tv/app/src/main/java/com/wordperch/tv/TvEdition.kt) | App-local WebView origin, native data and navigation bridge, HTTP, certificate trust, edition and word-block parsing. |
| [shell.js](../../android-tv/app/src/main/assets/shell.js) | Native host adapter. Restores route focus/search state and passes actions back to Compose. |
| [browse.js](../tv-redesign/pen/browse.js), [tv-detail.js](../tv-redesign/pen/tv-detail.js), [tv-reader.js](../tv-redesign/pen/tv-reader.js), [tv-live.js](../tv-redesign/pen/tv-live.js) | Shared menus, shelves, book-scoped notes and boards, search, text/source pages, reader options, and live conversation. Build uses the same JS on localhost and Android. |
| [browse.css](../tv-redesign/pen/browse.css), [preview.css](../tv-redesign/pen/preview.css) | TV palette, typography, remote focus, poster metrics, reader and preview styles. Keep interface chrome dark and neutral. Book artwork carries the color. |
| [Wordperch-TV.pen](../tv-redesign/pen/Wordperch-TV.pen), [preview.js](../tv-redesign/pen/preview.js), [Pen guide](../tv-redesign/pen/README.md) | Editable design and browser adapter. Fictional scenarios and private snapshot review are separate from live backend verification. |

Phone UI uses React and Astryx with [theme sources](../../src/themes/wordperch) and [astryx-themes.ts](../../src/astryx-themes.ts). The TV uses its own shared stylesheet. The glasses use bitmap and firmware text layouts, not phone CSS. When changing one surface's visual system, check the other surfaces only where they share the interaction or payload.

## Persistence and compatibility

| Location | Data |
| --- | --- |
| Browser/Capacitor local storage | Reader/profile preferences, recent book, exact checkpoint, outboxes, private diagnostics and assistant options. Several names still start with `flowread.`. |
| IndexedDB `pace-reader-library/books`, `flowread/files`, `wordperch-notebook/notes` | Imported and downloaded books, cached resources, queued audio and notes. Web, Even and native containers have independent storage. |
| Android preferences and WebView storage | Connection, TV reading outbox, word size, position, route/focus snapshots and recent searches. |
| Gateway SQLite and vault | Book fingerprints, bookmarks, widgets, assistant history and settings, diagnostics, dictation jobs, notes, live TV state, saved boards and images. Legacy notes also live on disk under `Wordperch Notes`. |
| Gateway process memory | Mirror frames, active reader-tool and voice connections, general TV display state, guided playback, and companion relay. Expect a restart to interrupt those. |
| Prepared edition files and NAS | Separate private chapter text and artwork packs under `WORDPERCH_TV_EDITIONS`. NAS snapshots archive SQLite and the Obsidian vault. Edition directories and the upstream EPUB library need separate copies if the operator wants to restore them too. |

Product and UI names use Wordperch. Keep compatibility names such as gateway `/flowread`, `FLOWREAD_*`, local database keys, and existing pilot package IDs when changing internals. A rebrand should migrate old data intentionally and keep old links usable. Names shown in package configuration, current beta manifests, and an installed iOS bundle can differ.
