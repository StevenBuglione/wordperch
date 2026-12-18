# Library provider contract

[Core boundary](core-boundary.md) · [Native protocol](library-protocol.md) · [Server map](../../contributing/rust.md#server-map)

**Decision record · December 13, 2026 · [#89](https://github.com/StevenBuglione/wordperch/issues/89), under [#87](https://github.com/StevenBuglione/wordperch/issues/87), building on [#88](https://github.com/StevenBuglione/wordperch/issues/88).** It defines `LibraryProvider`, the contract every library implements, and the WordPerch Library Protocol that a library server can speak natively. [#90](https://github.com/StevenBuglione/wordperch/issues/90) (several libraries, work/edition/copy identity), [#91](https://github.com/StevenBuglione/wordperch/issues/91) (account linking), [#92](https://github.com/StevenBuglione/wordperch/issues/92) (two-way sync), [#133](https://github.com/StevenBuglione/wordperch/issues/133) (folders without Kavita), [#124](https://github.com/StevenBuglione/wordperch/issues/124), [#125](https://github.com/StevenBuglione/wordperch/issues/125) and [#127](https://github.com/StevenBuglione/wordperch/issues/127) build on it.

## Decision

1. **One contract, three forms.** `LibraryProvider` in [`plugins/api`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api/src/main/kotlin/wordperch/plugin/api/library/LibraryProvider.kt) (plugin API 1.1) is the definition. The native protocol, [`contracts/library/v1.openapi.json`](../../../contracts/library/v1.openapi.json), has one operation per method, the same capabilities and the same failure codes. `LibraryProtocolTest` fails when the two drift apart. When the Wasm host lands (#94), WIT becomes the source of truth, as #88 decided, and the Kotlin interface and the OpenAPI document are checked against it.
2. **Core decides; the library answers.** Every call carries one reader's link. The provider answers only with what that account may see, using its own libraries, age ratings and download rights. Core then narrows the answer with the owner's per-reader permissions. A provider never sees another reader's link, never decides policy and never parses a book.
3. **A provider moves bytes; core reads them.** `content` streams a file into a sink core owns and reports its SHA-256. Core checks the hash and length, then parses the EPUB and builds anchors itself (`content/Epub.kt`, `ReadingBlocks.kt`). Positions, notes and fixture parity never depend on the provider.
4. **Required operations, then declared capabilities.** Every provider implements the catalog, books, covers, search, authors, collections, content, account and progress reads. Password exchange, progress write-back, a change feed, reading lists and (later) annotations are capabilities. Core calls an optional operation only when the provider declares its capability. Without one, the operation fails with `upstream_unsupported`.
5. **Kavita is the first provider, compiled in.** [`plugins/kavita`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/kavita) holds the Kavita client, its CA trust and `KavitaLibraryProvider`. It makes exactly the Kavita requests the server made before, so nothing changes for readers.

## The contract

| Group | Operations | Notes |
| --- | --- | --- |
| Connection | `installation(owner)` | Installation ID (null when the account may not see it), version and whether the credential administers the library. Setup and source replacement use it. |
| Account linking | `account(link)`; `exchange(username, password)` with `PASSWORD_EXCHANGE` | A `ReaderLink` is one account's credential, kept encrypted by core. `account` returns a stable ID, the account's creation time (so a reused ID is caught), download rights and age limit. Core owns reader identity; #91 moves links into the credential vault. |
| Catalog | `libraries`, `catalog(page)`, `books(series)`, `readingOrder(series)`, `series(page, filter)`, `seriesDetail`, `seriesMetadata`, `search`, `authors`, `collections`, `cover` | `catalog` pages through every visible series in a stable order, each row with a `revision`. Core refetches `books` only for series whose revision changed. |
| Content | `content(link, book, limit, sink)` | At most `limit` bytes; failures `download_denied`, `book_not_found`, `epub_size_limit`, `incomplete_epub`. |
| Reading state | `progress(link, book)`; `writeProgress` with `PROGRESS_WRITE` | A `ProgressLocator`: spine section, anchor, a 0–1 fraction and an opaque locator (CFI or Readium), each optional. Core's own checkpoint wins; the library's is a fallback and, with #92, a copy. |
| Changes | `changes(since)` with `CHANGE_FEED` | Without the capability, core compares catalog revisions. |
| Reading lists | five operations with `READING_LISTS` | The library owns them. |
| Annotations | `ANNOTATIONS`, reserved | No operation until #92 settles how highlights map to core's anchors. |

**Identifiers** are opaque strings, unique within one library and stable for the item's life. Kavita's integers become decimal strings.

**Failures** are `LibraryFailure` with one of fifteen codes (`LibraryFailure.CODES`). The `upstream_` codes describe the library. Four content codes describe one book's file, and core passes those to the reader as they are.

## Answers to the research questions

### One source for the Kotlin, WIT and HTTP forms

| Option | Verdict |
| --- | --- |
| **Kotlin interface as the definition until #94, OpenAPI checked against it by a test** | **Chosen.** The interface is what core and the first providers compile against today. It expresses `suspend`, streaming sinks and sealed types directly. A conformance test is cheap and catches drift in both directions. |
| OpenAPI as the source, with generated Kotlin | Generated clients do not produce suspend functions over a sink, or sealed filters, without hand-written wrappers. That would mean two layers to keep in step instead of one test. |
| WIT as the source now | Blocked on #94, whose JVM hosting of the Component Model is still open. WIT takes over as the source when #94 lands, and `LibraryProtocolTest` then compares all three. |
| A separate IDL (Smithy, protobuf) | One more toolchain for three consumers, and none of them would be generated without wrappers. |

### Streaming content through the host

- **Built-in and JAR providers** push bytes into a `ContentSink` core supplies, a chunk at a time (Kavita uses 32 KiB). Kavita streams straight from the HTTP response into core's staging file. The file is never held in memory, and the provider never sees where it goes.
- **Wasm providers** (#94) will not move bytes through guest memory. Their `content` returns a *content request*: a URL and headers built under the provider's `network:` permission. The host performs the request, applies the limit, hashes and stores the bytes. The guest only names the request. The WIT shape is settled in #94.
- **Native protocol** libraries serve `GET /v1/books/{book}/content` with `Content-Length` and an RFC 9530 `Repr-Digest`, so core checks the hash it received against the one the library declared.

### Fit with other libraries (survey, December 2026)

Source: each project's published OpenAPI or source and the OPDS specs (links in the [protocol notes](library-protocol.md#survey-sources)).

| Library | Per-reader auth and limits | IDs | Change detection | Content and hash | Progress | Lists | Fit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Kavita 0.9 | `x-api-key`; age, library and download limits | int | timestamps, SignalR hub | download; `koreaderHash` | page plus scroll anchor | yes | Full (first provider) |
| Komga 1.x | Basic or `X-API-Key`; age, label and library limits | string | `lastModified`, SSE events, ETags | `/books/{id}/file`; `fileHash` | Readium locator, page | admin only | Full; lists as a capability for admins |
| Audiobookshelf | Bearer token; library and tag limits | string or UUID | `updatedAt`, Socket.io | `/items/:id/ebook`; no hash | CFI plus fraction | playlists | Good; provider computes the hash while streaming |
| Calibre-Web | OPDS with Basic | int | none (Kobo sync token only) | OPDS acquisition | Kobo sync only | shelves (UI) | Read-only through OPDS; no progress |
| calibre content server | digest or Basic; per-user libraries | int or UUID | `Last-Modified` | `/book-file/…` | CFI plus fraction | — | Good for the catalog and progress |
| OPDS 1.2 / 2.0 | Basic, OPDS auth document | URI | `updated`/`modified` fields | acquisition links | Progression draft (fraction) | — | Catalog and content only; a generic OPDS provider declares no capabilities |

What this decided:
- **String IDs.** Komga, Audiobookshelf, OPDS and Kobo do not use integers.
- **No "modified since" anywhere.** Every system needs a full listing compared against stored change stamps, so `catalog` with a per-series `revision` is required, and a true change feed is optional.
- **Progress is a fraction plus an opaque position string.** `ProgressLocator` carries both, with section and anchor for Kavita. The newest `updatedAt` wins, as in the OPDS Progression draft.
- **Content hashes are rare upstream.** The provider reports the hash of what it streamed rather than relying on the library's.
- **Required versus optional.** Per-reader auth, a paged listing, a download and a cover exist everywhere, so they are required. Lists, write-back, feeds and annotations vary, so they are capabilities.

### Versioning and capability negotiation

- **Kotlin:** the contract is part of the plugin API. Adding to it raises `PluginApi.MINOR` (1.1 adds this contract). A breaking change raises `MAJOR` and keeps a shim for one major, as #88 decided.
- **Native protocol:** the major is in the path (`/v1`). `GET /.well-known/wordperch-library` reports `protocol` as major.minor, the library's `kind` and its capabilities. Core refuses another major, ignores capabilities it does not know, and calls an optional operation only when its capability is listed. A minor only adds optional operations or optional fields.
- **Capabilities are fixed for a provider's lifetime.** A library that gains one is reconnected, not reconfigured mid-session.

## Where the server stands

| Piece | State after this change |
| --- | --- |
| Kavita client (`Kavita.kt`, `KavitaTrust.kt`) | In `plugins/kavita`, private to `KavitaLibraryProvider`. Failures are `LibraryFailure`s with unchanged codes. Content failures become `ReaderFailure`s at the one call that downloads. |
| Choosing the provider (`library/LibraryWiring.kt`) | The only server file that names Kavita. It builds the provider and checks the library's URL and CA bundle. |
| Setup, source replacement and password sign-in | Through the contract: `installation`, `libraries` and `exchange` (#89). |
| Accounts, shelves, catalog sync, covers, preparing books, library progress and reading lists (`Library.kt`, `Catalog.kt`) | Through the contract (#173). Core hashes each downloaded book itself and refuses one whose length or hash differs from the provider's receipt. Reading lists are hidden when the provider doesn't declare `READING_LISTS`. |
| Core's catalog mirror | Stored provider IDs in integer columns until V55. Since #90's [work and copy migration](library-identity.md#the-migration) the columns are text and core's types carry IDs as strings, so a library's IDs may be any text. `Upstream.kt` refuses only empty IDs, IDs with control characters and IDs longer than 256 characters. Kavita's revision is the later of its two change timestamps, which is what the mirror stored before the contract, so no series is read again after an upgrade. |
| `KavitaPlace.kt` | **Decided: stays in core.** It turns a library position into a WordPerch place. That depends on core's anchors and fixture parity, so the conversion happens on core's side of the contract. This departs from #88's plan to move it into `plugins/kavita`. |
| Plugin boundary | The root build fails if any module under `plugins/` depends on one under `services/`. |
| Native protocol client (`plugins/library-protocol`) | `ProtocolLibraryProvider` speaks the [WordPerch Library Protocol](library-protocol.md) (#174). It passes the contract over HTTP, but setup can't connect a protocol library yet: adding one is part of #90's connection model. |

## Verification

- `LibraryProviderContract` in [`plugins/testing/library-contract`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/testing/library-contract) checks every provider against one synthetic library (`ContractLibrary`). It covers installation, account identity, sections, stable catalog paging and revisions, reading order and metadata, visibility by section and age limit, series filters, search, covers, exact content with its hash, the size limit and download rights, progress, optional operations and failure codes.
- It runs against `InMemoryLibraryProvider` with every capability and with none, and against `KavitaLibraryProvider` through `FakeKavita`, which serves the same library through Kavita's REST API.
- `LibraryProtocolTest` keeps the OpenAPI document and the Kotlin interface in step.
- The same contract runs over HTTP: `ProtocolLibraryProvider` against `LibraryProtocolServer`, the protocol's reference server over `InMemoryLibraryProvider`, with every capability and with none. The server checks every request and response against the OpenAPI document, and the suite must reach every operation. `ProtocolFaultsTest` covers the servers the contract library never imitates: a wrong digest, a short body, a length past the limit, protocol 2.0, an unlisted or unimplemented optional operation, failure codes and statuses, a stale progress write, and IDs that need escaping.
- The existing server suite passes unchanged, which covers sign-in, catalog sync, shelves, preparing books, covers, Kavita places, reading lists and source replacement.
- `LibraryProviderFlowTest` runs the same flows through `Library` with `InMemoryLibraryProvider`: sign-in and password exchange, shelves and catalog sync, section and age visibility, covers, preparing books with their hashes, opening at the library's own position, reading lists and download rights. It also runs them with a provider that declares no optional capabilities.

```
tools/dev/cargo nextest run -p wordperch-testkit -p wordperch-kavita -p wordperch-plugins
```

The Kotlin modules these checks first ran in were archived with the Kotlin server in M10; the Rust kit in `crates/wordperch-testkit/src/library` runs the same contract.

## Next deliverables

1. **Core reaches Kavita only through `LibraryProvider`** ([#173](https://github.com/StevenBuglione/wordperch/issues/173), done). `Library.kt` and `Catalog.kt` call the contract, and `LibraryWiring.kt` is the only server file that imports `wordperch.plugins.kavita`.
2. **A native protocol client and conformance kit** ([#174](https://github.com/StevenBuglione/wordperch/issues/174), done). `ProtocolLibraryProvider` in `plugins/library-protocol` speaks `contracts/library/v1.openapi.json`, and `LibraryProtocolServer` serves `ContractLibrary` over it. A library's developers run the suite against their own server as the [protocol's conformance section](library-protocol.md#conformance) describes.
3. String identifiers in core's mirror, and several libraries at once, are part of #90; see [Several libraries: work, edition and copy](library-identity.md). Account links in the vault are #91. Progress and annotation write-back are #92.

## Dependencies

- **Blocked by** #88, now closed, which settled the boundary.
- **Blocks** #90, #91, #92, #93, #97, #124, #125, #126, #127, #133 and #134, through the links recorded on #89.
- **Sub-issues:** #173 and #174, both done.
