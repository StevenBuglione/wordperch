# Library provider contract

For current Kavita operation, verification and rollback see the [Kavita plugin](kavita-component.md).
For the optional Stump provider, see [Connect Stump](stump-component.md).

[Core boundary](core-boundary.md) · [Native protocol](library-protocol.md) · [Server map](../../contributing/rust.md#server-map)

**Decision record · December 13, 2026 · [#89](https://github.com/StevenBuglione/wordperch/issues/89), under [#87](https://github.com/StevenBuglione/wordperch/issues/87), building on [#88](https://github.com/StevenBuglione/wordperch/issues/88).** It defines `LibraryProvider`, the contract every library implements, and the WordPerch Library Protocol that a library server can speak natively. [#90](https://github.com/StevenBuglione/wordperch/issues/90) (several libraries, work/edition/copy identity), [#91](https://github.com/StevenBuglione/wordperch/issues/91) (account linking), [#92](https://github.com/StevenBuglione/wordperch/issues/92) (two-way sync), [#133](https://github.com/StevenBuglione/wordperch/issues/133) (folders without Kavita), [#124](https://github.com/StevenBuglione/wordperch/issues/124), [#125](https://github.com/StevenBuglione/wordperch/issues/125) and [#127](https://github.com/StevenBuglione/wordperch/issues/127) build on it.

## Decision

1. **One contract, three forms.** The `LibraryProvider` trait in [`wordperch_library_provider_api::provider`](../../../crates/library-provider-api/src/provider.rs) is the definition the server compiles against. The WIT world in [`plugins/wit/library-provider.wit`](../../../plugins/wit/library-provider.wit) gives WebAssembly providers the same operations and records; the [component host](wasm-runtime.md#library-components) opens approved library components through this world (#209). The native protocol, [`contracts/library/v1.openapi.json`](../../../contracts/library/v1.openapi.json), has one operation per method, the same capabilities and the same failure codes.
2. **Core decides; the library answers.** Every call carries one reader's link. The provider answers only with what that account may see, using its own libraries, age ratings and download rights. Core then narrows the answer with the owner's per-reader permissions. A provider never sees another reader's link, never decides policy and never parses a book.
3. **A provider moves bytes; core reads them.** `content` streams a file into a sink core owns and reports its SHA-256. Core checks the hash and length, then parses the EPUB and builds anchors itself (`wordperch-content`). Positions, notes and fixture parity never depend on the provider. `part` gives a few bytes of a file, for a cover. A provider that can't do that answers `upstream_unsupported`, which is the default.
4. **Required operations, then declared capabilities.** Every provider implements the catalog, books, covers, search, authors, collections, content, account and progress reads. Password exchange, progress write-back, a change feed, reading lists and (later) annotations are capabilities. Core calls an optional operation only when the provider declares its capability. Without one, the operation fails with `upstream_unsupported`.
5. **Kavita is the first provider.** It was compiled in at first and is now [a plugin](kavita-component.md) that is installed like any other. [`crates/kavita`](../../../crates/kavita) holds the Kavita client, its CA trust and the provider (`provider.rs`).

## The contract

| Group | Operations | Notes |
| --- | --- | --- |
| Connection | `installation(owner)` | Installation ID (null when the account may not see it), version and whether the credential administers the library. Setup and source replacement use it. |
| Account linking | `account(link)`; `exchange(username, password)` with `PASSWORD_EXCHANGE` | A `ReaderLink` is one account's credential, kept encrypted by core. `account` returns a stable ID, the account's creation time (so a reused ID is caught), download rights and age limit. A limit whose rating is 0 is still a limit (only unrated books); an account without one returns none. Core owns reader identity; #91 moves links into the credential vault. |
| Catalog | `libraries`, `catalog(page)`, `books(series)`, `readingOrder(series)`, `series(page, filter)`, `seriesDetail`, `seriesMetadata`, `search`, `authors`, `collections`, `cover` | `catalog` pages through every visible series in a stable order, each row with a `revision`. Core refetches `books` only for series whose revision changed. |
| Writers | `people(link)`, `portrait(link, person)` | Optional. `people` lists every writer the account can see, with a biography where the library has one and whether it has a portrait. A library without them answers `upstream_unsupported`. A WebAssembly provider exports `library-people` through the `library-people-plugin` world. |
| Content | `content(link, book, limit, sink)` | At most `limit` bytes; failures `download_denied`, `book_not_found`, `epub_size_limit`, `incomplete_epub`. |
| Reading state | `progress(link, book)`; `writeProgress` with `PROGRESS_WRITE` | A `ProgressLocator`: spine section, anchor, a 0–1 fraction and an opaque locator (CFI or Readium), each optional. Core's own checkpoint wins; the library's is a fallback and, with #92, a copy. |
| Changes | `changes(since)` with `CHANGE_FEED` | Without the capability, core compares catalog revisions. |
| Reading lists | five operations with `READING_LISTS` | The library owns them. |
| Annotations | `ANNOTATIONS`, reserved | No operation until #92 settles how highlights map to core's anchors. |

**Identifiers** are opaque strings, unique within one library and stable for the item's life. Kavita's integers become decimal strings.

**Failures** are `LibraryFailure` with one of fifteen codes (`LibraryFailure.CODES`). The `upstream_` codes describe the library. Four content codes describe one book's file, and core passes those to the reader as they are.

## Answers to the research questions

### One source for the Rust, WIT and HTTP forms

| Option | Verdict |
| --- | --- |
| **The Rust trait as the definition, WIT and OpenAPI kept to it** | **Chosen.** The trait is what core and the Kavita provider compile against. It expresses async calls, streaming and closed failure codes directly. The contract kit runs the same checks against every form that has a provider. |
| OpenAPI as the source, with generated Rust | Generated clients don't produce streaming content or closed failure types without hand-written wrappers. |
| WIT as the source | WIT can't express a streaming sink, so the host performs content requests itself (below). It describes the guest's side only. |
| A separate IDL (Smithy, protobuf) | One more toolchain for three consumers, and none of them would be generated without wrappers. |

### Streaming content through the host

- **Built-in providers** push bytes into a sink core supplies, a chunk at a time (Kavita uses 32 KiB). Kavita streams straight from the HTTP response into core's staging file. The file is never held in memory, and the provider never sees where it goes.
- **WebAssembly providers** don't move bytes through guest memory. Their `content` asks the host's library service for the file under the provider's `network:` permission and gets back a `content-receipt`. The host performs the request, applies the limit, hashes and stores the bytes.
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

- **Plugin API:** the contract is part of the plugin API (`wordperch:plugin@2.0.0`). Adding to it raises the minor. A breaking change raises the major.
- **Native protocol:** the major is in the path (`/v1`). `GET /.well-known/wordperch-library` reports `protocol` as major.minor, the library's `kind` and its capabilities. Core refuses another major, ignores capabilities it does not know, and calls an optional operation only when its capability is listed. A minor only adds optional operations or optional fields.
- **Capabilities are fixed for a provider's lifetime.** A library that gains one is reconnected, not reconfigured mid-session.

## What is known about an author

The server keeps one row for each field (biography, portrait, years) and each place it came from, in `person_detail`. Readers see the first that has something:

1. **An admin's own choice.** Removing a biography or portrait is a choice too, and nothing found later brings it back until an admin asks for what was found.
2. **The reader's library.**
3. **[Outside sources](outside-sources.md)**, in their order, once an admin has turned one on.

After a reader's catalog sync, the server asks the library what it knows about its writers, at most once an hour for each reader. It then fetches missing portraits one at a time. A portrait is read again after seven days, because libraries don't say when a picture changed. An interrupted run goes on after the next sync.

Text is made plain before it is stored: no markup, no web addresses, at most 4,000 characters. Portraits are drawn in the content helper process, so a damaged picture can't harm the server. Each is stored as two JPEGs, at most 240 and 1,200 pixels wide, without the photo's metadata. A library's portraits are files under the assets folder and aren't in a backup, because the next sync fetches them again. An admin's own portraits are in the database, so a backup holds them.

A reader sees an author's details only if they may see one of the author's books. The same person in two libraries is two authors, each with their own details.

| Library | Biography | Portrait | Years |
| --- | --- | --- | --- |
| Kavita 0.8.5 or newer | Yes | Yes | No |
| Stump | No | No | No |
| Folders | No | No | No |

An admin who manages libraries uses `/api/v2/admin/authors/{id}`, with `biography` and `portrait` below it: `PUT` shows their own, `DELETE` shows none, and `POST …/found` goes back to what was found.

## Where the server stands

| Piece | State after this change |
| --- | --- |
| Kavita client | In `crates/kavita`, behind the provider. Failures are `LibraryFailure`s with unchanged codes. Content failures become reader failures at the one call that downloads. |
| Choosing the provider | The HTTP routes build the Kavita provider and check the library's URL and CA bundle. |
| Setup, source replacement and password sign-in | Through the contract: `installation`, `libraries` and `exchange` (#89). |
| Accounts, shelves, catalog sync, covers, preparing books, library progress and reading lists (`wordperch-library`) | Through the contract (#173). Core hashes each downloaded book itself and refuses one whose length or hash differs from the provider's receipt. Reading lists are hidden when the provider doesn't declare `READING_LISTS`. |
| Core's catalog mirror | Stored provider IDs in integer columns until V55. Since #90's [work and copy migration](library-identity.md#the-migration) the columns are text and core's types carry IDs as strings, so a library's IDs may be any text. `wordperch_library::catalog::text` refuses only empty IDs, IDs with control characters and IDs longer than 256 characters (`MAX_UPSTREAM_ID`). Kavita's revision is the later of its two change timestamps, which is what the mirror stored before the contract, so no series is read again after an upgrade. |
| Kavita's place (`wordperch_core::reading::kavita`) | **Decided: stays in core.** It turns a library position into a WordPerch place. That depends on core's anchors and fixture parity, so the conversion happens on core's side of the contract. See [Places from the library](library-place.md). |
| Plugin boundary | Plugins build against the SDK and WIT in `plugins/`, never against a server crate. |
| Native protocol client | Not built yet. The [WordPerch Library Protocol](library-protocol.md) is specified. The server can't connect one by itself; a library plugin made with `wordperch-plugin new library` can ([plugin kit](plugin-kit.md)). |

## Verification

- The contract kit, [`wordperch_testkit::library`](../../../crates/testkit/src/library), checks every provider against one synthetic library. It covers installation, account identity, sections, stable catalog paging and revisions, reading order and metadata, visibility by section and age limit, series filters, search, covers, exact content with its hash, the size limit and download rights, progress, optional operations and failure codes.
- It runs against the in-memory provider with every capability and with none, against the Kavita provider through a stand-in Kavita that serves the same library through Kavita's REST API, and against the Hello Library WebAssembly sample.
- The conformance suite runs sign-in, catalog sync, shelves, preparing books, covers, Kavita places, reading lists and source replacement through the server.

```
tools/dev/cargo nextest run -p wordperch-testkit -p wordperch-kavita -p wordperch-plugins
```

## Next deliverables

1. **Core reaches Kavita only through `LibraryProvider`** ([#173](https://github.com/StevenBuglione/wordperch/issues/173), done).
2. **A native protocol client and conformance kit** ([#174](https://github.com/StevenBuglione/wordperch/issues/174)). The contract kit exists. The HTTP client and a reference server for the protocol are still to build.
3. String identifiers in core's mirror, and several libraries at once, are part of #90; see [Several libraries: work, edition and copy](library-identity.md). Account links in the vault are #91. Progress and annotation write-back are #92.

## Dependencies

- **Blocked by** #88, now closed, which settled the boundary.
- **Blocks** #90, #91, #92, #93, #97, #124, #125, #126, #127, #133 and #134, through the links recorded on #89.
- **Sub-issues:** #173 and #174.
