# WordPerch Library Protocol 1.1

[Provider contract](library-provider.md) · [Core boundary](core-boundary.md) · [OpenAPI document](../../../contracts/library/v1.openapi.json)

A library server that speaks this protocol connects to WordPerch with no adapter. It is the HTTP form of [`LibraryProvider`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api/src/main/kotlin/wordperch/plugin/api/library/LibraryProvider.kt): one operation per method, the same capabilities and the same failure codes. [`contracts/library/v1.openapi.json`](../../../contracts/library/v1.openapi.json) is the normative description. `LibraryProtocolTest` fails when it and the Kotlin contract disagree.

This page explains the rules the schema cannot express. Where they differ, the OpenAPI document wins for shapes and this page wins for behaviour.

## Base, discovery and versions

- The protocol lives under one base URL, `{origin}/wordperch-library`. The owner enters that URL when connecting the library.
- `GET {base}/.well-known/wordperch-library` needs no credential and answers `{"protocol": "1.1", "kind": "…", "capabilities": […]}`.
  - `protocol` is major.minor.
  - `kind` names the server software, for example `"komga"`.
  - `capabilities` lists the optional groups the server implements.
- WordPerch refuses any major other than 1, ignores capabilities it does not know, and calls an optional operation only when its capability is listed.
- The major is in every path (`/v1/…`). A minor adds only optional operations or optional fields, so a 1.1 client works with a 1.0 server and the reverse.
- A server's capabilities stay fixed while it runs. WordPerch reads discovery when the library is connected and when the owner reconnects it.

## Credentials

- Every `/v1` request carries `Authorization: Bearer <reader link>`. A reader link is one account's credential on the library.
- WordPerch stores reader links encrypted and sends a link only on that reader's requests.
- With `PASSWORD_EXCHANGE`, `POST /v1/links` turns `{"username", "password"}` into `{"secret"}`. It is the one `/v1` request without a credential. WordPerch keeps the secret and never stores the password.
- The server answers every request with what that account may see: its sections, its age limit, its download right. An item the account cannot see answers 404, never 403, so a reader cannot learn that it exists.
- WordPerch applies the owner's own per-reader permissions on top. The library does not need to know them.

## Operations

| Operation | Request | Capability |
| --- | --- | --- |
| `installation` | `GET /v1/installation` | |
| `exchange` | `POST /v1/links` | `PASSWORD_EXCHANGE` |
| `account` | `GET /v1/account` | |
| `libraries` | `GET /v1/sections` | |
| `catalog` | `GET /v1/catalog?page&size` | |
| `series` | `GET /v1/series?page&size&author|collection` | |
| `seriesDetail`, `seriesMetadata`, `books`, `readingOrder`, `cover` | `GET /v1/series/{series}`, `…/metadata`, `…/books`, `…/reading-order`, `…/cover` | |
| `search`, `authors`, `collections` | `GET /v1/search?q`, `/v1/authors`, `/v1/collections` | |
| `content` | `GET /v1/books/{book}/content` | |
| `progress` | `GET /v1/books/{book}/progress` | |
| `writeProgress` | `PUT /v1/books/{book}/progress` | `PROGRESS_WRITE` |
| `changes` | `GET /v1/changes?since` | `CHANGE_FEED` |
| `readingLists`, `createReadingList`, `readingListItems`, `addToReadingList`, `removeFromReadingList` | `/v1/reading-lists…` | `READING_LISTS` |

`ANNOTATIONS` is a reserved capability name with no operation yet (see [#92](https://github.com/StevenBuglione/wordperch/issues/92)).

## Behaviour the schema does not show

**Identifiers.** All IDs are strings, unique within the library and stable for the item's whole life. A deleted and re-added book gets a new ID. Account IDs must not be reused. `createdAt` on the account lets WordPerch notice when one is.

**Paging.** `page` counts from 1 and `size` is 1 to 500. `catalog` returns every series the account can see, in an order that does not change between pages of one pass (creation order, then ID). `hasMore` is true until the last page.

**Revisions.** Each catalog row carries `revision`, an opaque string that changes whenever the series' books, their files or their metadata change. WordPerch refetches `books` only when it changes. Without `CHANGE_FEED`, a full catalog pass compared on revisions is how WordPerch notices changes.

**Change feed.** With `CHANGE_FEED`, `GET /v1/changes` without `since` returns everything. Each page returns a `cursor` for the next call. A server that can no longer honour an old cursor answers `upstream_contract`, and WordPerch falls back to a full pass.

**Content.**
- `content` answers with `Content-Length` and `Repr-Digest: sha-256=:<base64>:` (RFC 9530) for the whole file. A file sent without either, such as a chunked one, is `upstream_contract`.
- WordPerch streams the body into its own storage. It stops and reports `epub_size_limit` when `Content-Length` or the bytes read pass its limit.
- It reports `incomplete_epub` when the length or the digest does not match, including a connection that ends early. A download that goes 30 seconds without a byte is `upstream_unavailable`.
- WordPerch parses the EPUB itself. The server does not convert or repackage files on the way out.
- Range requests are optional and never required.

**Progress.**
- A position is `{book, section?, anchor?, fraction?, locator?, updatedAt?}`:
  - `section` is the spine index;
  - `anchor` is an element path in that section whose last step counts the block, such as `//BODY/P[4]` (Kavita's scroll anchor);
  - `fraction` is 0 to 1 through the book;
  - `locator` is an opaque position in the server's own format, such as a CFI or a Readium locator.
- A server returns whatever it knows, and answers 204 when the account never opened the book.
- WordPerch's own checkpoint wins. The library's position is a starting point for a book never opened in WordPerch.
- With `PROGRESS_WRITE`, WordPerch sends its position after reading. When the server already holds a newer position (a later `updatedAt`), it keeps that one and answers 409 with no body. That is not a failure: WordPerch's own place is unchanged.

**Failures.**
- Every error body is `{"code": "<code>"}` with one of the fifteen codes in the schema.
- The status follows the code: 401 for a rejected credential, 403 for `download_denied` or `upstream_access_denied`, 404 for anything unknown or invisible, 501 for `upstream_unsupported` and 503 for `upstream_unavailable`.
- WordPerch reads the body's code when it is one of the fifteen, and otherwise the status alone.
- WordPerch never calls an optional operation whose capability is unlisted. A listed one the server can't perform after all answers 501, which WordPerch reports as `upstream_unsupported`.
- Redirects are refused (`upstream_redirect_denied`): the owner enters the final base URL.
- Error messages are never shown to readers, so the server should not put private details in them.

## Conformance

`LibraryProviderContract` in [`plugins/testing/library-contract`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/testing/library-contract) is the conformance suite. It runs one synthetic library (`ContractLibrary`) through a provider and checks every rule above that a provider can break. It runs against:

- the in-memory reference provider;
- the Kavita provider, through a fake Kavita;
- the protocol client, `ProtocolLibraryProvider` in [`plugins/library-protocol`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/library-protocol), over HTTP against `LibraryProtocolServer`, the reference server.

The reference server serves the contract library through the in-memory provider. It checks every request and response against the OpenAPI document with `LibraryProtocolSchema`, and answers 500 to any exchange that breaks it. `ProtocolFaultsTest` covers what the contract library never does wrong: a mismatched digest, a short body, a length past the limit, another major version and unlisted operations.

### Running the suite against your own server

1. Start a test instance of your server that holds exactly the contract library. `ContractLibrary` lists every account with its secret and password, section, series, author, collection, reading list and saved position. `Book.content` holds each book's EPUB bytes and `Series.cover` each cover. All of it is synthetic.
2. Answer each account's secret as its reader link. Apply each account's sections, age limit and download right as the protocol describes.
3. From a checkout of the [archived Kotlin server](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7) (M10 removed this runner and it has no Rust port yet), run:

   ```
   tools/dev/gradlew :plugins:library-protocol:test --tests '*ExternalServerConformanceTest' -PlibraryUrl=http://127.0.0.1:8080/wordperch-library
   ```

   Without `-PlibraryUrl` the test is skipped.

The suite checks optional operations only when your discovery document lists their capability. It checks that the rest fail as unsupported without a request. To compare answers side by side, start `LibraryProtocolServer` from a test and send it the same requests: it is the reference for every shape and status.

## Survey sources

The [provider decision record](library-provider.md#fit-with-other-libraries-survey-december-2026) compares this contract with existing libraries. It used these sources:

- Kavita 0.9: [OpenAPI document](https://github.com/Kareadita/Kavita/blob/develop/openapi.json).
- Komga: [OpenAPI document](https://raw.githubusercontent.com/gotson/komga/refs/heads/master/komga/docs/openapi.json), [server-sent events](https://github.com/gotson/komga/blob/master/komga/src/main/kotlin/org/gotson/komga/interfaces/sse/SseController.kt), and its [OPDS](https://komga.org/docs/guides/opds) and [Kobo](https://komga.org/docs/guides/kobo) guides.
- Audiobookshelf: [API reference](https://api.audiobookshelf.org/) and [`MediaProgress`](https://github.com/advplyr/audiobookshelf/blob/master/server/models/MediaProgress.js).
- calibre: [content server](https://manual.calibre-ebook.com/server.html) and [`srv/ajax.py`](https://github.com/kovidgoyal/calibre/blob/master/src/calibre/srv/ajax.py). Calibre-Web: [`opds.py`](https://github.com/janeczku/calibre-web/blob/master/cps/opds.py) and [`kobo.py`](https://github.com/janeczku/calibre-web/blob/master/cps/kobo.py).
- OPDS: [1.2](https://specs.opds.io/opds-1.2), [2.0](https://drafts.opds.io/opds-2.0), [Progression 1.0 draft](https://drafts.opds.io/opds-progression-1.0.html) and [Authentication 1.0](https://drafts.opds.io/authentication-for-opds-1.0).
- [RFC 9530](https://www.rfc-editor.org/rfc/rfc9530) for `Repr-Digest`.
