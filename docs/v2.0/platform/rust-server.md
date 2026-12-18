# The Rust server

WordPerch's server is being rewritten from Kotlin/JVM to Rust ([#259](https://github.com/StevenBuglione/wordperch/issues/259)). The owner approved this record on 2026-12-17. It answers the research questions of [#97](https://github.com/StevenBuglione/wordperch/issues/97) (a systems-language server) and [#98](https://github.com/StevenBuglione/wordperch/issues/98) (separating the clients from the Kotlin server through contracts).

**Status:** Rust only since M10. The Rust server serves every request and runs every command, and WordPerch Preview runs it since build 216. The Kotlin server is archived at `337dcb69` (`tests/integration/kotlin_server_archive.py`). For how to build, see [Rust development](../../contributing/rust.md).

## Goals

- **Open what exists.** The Rust server opens existing installations unchanged: the SQLite database and its migration history, the Tink installation key, the vault, readers' sessions and cookies, display pairings, stored book text, and reading positions.
- **Keep the wire format.** The frozen Flutter build works against either server. The API contract, error bodies, cookies, headers, stream framing and OPDS documents stay byte-compatible. One change is planned: plugin uploads move from JVM archives to signed WebAssembly packages (M9).
- **Generate the client.** The Dart client is generated from the server. The checks refuse a stale contract or client.
- **Use fewer resources.** The targets are less memory and a faster start than the JVM, with response times no worse, measured against the Kotlin baseline recorded in M2.
- **Stay modular.** The crates are separate, their boundaries are checked, and heavy dependencies are kept to the one crate that adapts them.

## How the port proceeds

The port is gradual, behind a Rust front door.

- **The front door (M3).** From M3, the `wordperch` Rust binary is the only process that listens. It serves the routes it implements. It starts the unchanged Kotlin server as a child on a loopback port and passes every other request through, including NDJSON streams and the voice WebSocket.
- **The database.** Both processes share the SQLite database in WAL mode, with `BEGIN IMMEDIATE` and a busy timeout.
- **Moving routes.** Groups of routes move to Rust one milestone at a time. Each move is checked by the conformance suite and the Kotlin-versus-Rust differential runner, and ships as a numbered WordPerch Preview build.
- **Shared state.** [State the Kotlin server keeps in memory](rust-server-shared-state.md) lists what must move with each group and the hooks Rust calls to keep Kotlin consistent.
- **Performance.** The Kotlin server's start-up, memory and latency under a reader's load are recorded in [rust-baseline.md](rust-baseline.md), measured with `tests/integration/conformance.py --load`; each milestone is compared with it.
- **The switchover (M10).** The Kotlin child was removed once nothing was passed through any more ([Rust alone](#rust-alone-m10)). The front door below is the record of how the port ran until then.

### The front door (M3)

`wordperch` without a command serves. Since M10 slice S8 there is no Kotlin child, pass-through or `/internal/` hook ([Removing the Kotlin child](#removing-the-kotlin-child-slice-s8)); this section records the front door from M3 until then. Since M10 the commands run in Rust ([slice S2a](#the-admin-and-backup-commands-slice-s2a), [slice S2c](#the-relay-slice-s2c), [slice S2d](#agents-check-slice-s2d), [slice S2b](#reader-writes-after-a-snapshot-slice-s2b)); none runs on the Kotlin server. For serving, `WORDPERCH_KOTLIN_SERVER` named the Kotlin distribution's `bin/wordperch`. Rust reads the same `WORDPERCH_*` settings as Kotlin: bind address, port, base path and web folder.

- **What Rust answers.** Rust answers a request only when it can answer exactly as Kotlin does; everything else goes to Kotlin unchanged.
  - Rust answers only `GET` requests without an `Authorization` header, because Kotlin's API-key check runs on every path. From M7, a single `Basic` header under `{base}/opds` is the one exception ([OPDS](#opds-for-reading-apps-slice-s3)).
  - `/health/live`, `{base}/api/v2/release` and `{base}/release-notes`. The changelog renderer is a line-for-line port.
  - `{base}/reader/…` for files that exist: Kotlin's content types, `Cache-Control`, SHA-256 ETags, gzip copies and 304 replies.
  - A missing file, a folder, a path with `..` or a dot segment, or an unknown file type goes to Kotlin, which answers 404 as before.
- **What still goes to Kotlin.** `/health/ready` still goes to Kotlin, because readiness is about the database Kotlin migrates.
- **Pass-through.** A passed request keeps its method, path, query, `Host`, `Origin`, cookies and body; only hop-by-hop headers are dropped. Replies stream chunk by chunk, so NDJSON pings arrive when Kotlin sends them. A WebSocket upgrade is passed on, and the two connections are then joined byte for byte.
- **The child.** The Kotlin child listens on a free loopback port. It keeps the public port as `WORDPERCH_LOCAL_PORT`, so the origins it trusts don't change. While it starts or restarts, requests wait for it for up to 60 seconds. If it exits, it is started again after a pause that doubles from one second to 30. On `SIGTERM`, Rust stops accepting connections, drains them for up to ten seconds, sends the child `SIGTERM` and kills it if it is still running after 30 seconds.
- **Shared boot ID and invalidate hook.** Rust makes a new boot ID and internal secret at each start and passes them to the child as `WORDPERCH_BOOT_ID` and `WORDPERCH_INTERNAL_SECRET`.
  - Kotlin uses the boot ID for every lease it owns (S10).
  - It answers `POST /internal/invalidate` only to a caller that has the secret.
  - `WORDPERCH_KOTLIN_OFF` turns off each named background runner.
  - Rust calls the hook from M4, when it first writes data that Kotlin caches. Until then nothing calls it.
  - The front door answers every `/internal/` path with 404 itself, so the hook is never reachable from outside.
- **Equivalence.** `conformance.py --compare kotlin,rust` finds no difference in replies or database writes, and every reply header on the front door's routes matches, with one exception. On `HEAD`, which Kotlin answers with an empty 404 or 405, hyper adds `Content-Length: 0`. This is valid HTTP, and no client sends `HEAD`.

### Accounts and sign-in (M4)

From M4, Rust answers the account routes that only read and write WordPerch's own tables, plus Kavita sign-in. They live in `crates/wordperch-accounts` (the SQL, ported statement by statement) and `crates/wordperch-http/src/api` (the routes).

- **Routes.**
  - Setup and the owner's claim or recovery: `GET /setup`, `POST /setup/claim`, and the checklist, `GET` and `POST /admin/setup`.
  - Sessions: `GET /me`, `POST /auth/logout` and `GET /capabilities`.
  - Kavita sign-in, `POST /auth/kavita`, and the owner's invitations, `POST /admin/reader-invitations`.
  - TV pairing and displays: the five `display-pairings` routes, `GET` and `DELETE /display`, `GET /devices` and `DELETE /devices/{id}`.
  - OpenID Connect: `GET /auth/oidc/start`, `GET /auth/oidc/callback` and `POST /auth/oidc/backchannel-logout`; a reader's own `GET /me/sign-in` and `DELETE /me/sign-in/oidc`; the owner's `GET`, `PUT` and `DELETE /admin/sign-in`, `PUT /admin/sign-in/password` and `PUT /admin/sign-in/groups`. `PUT /admin/readers/{id}/sign-in` stayed in Kotlin until M10 slice S5d.
  - API key management: `GET` and `POST /admin/keys`, `DELETE /admin/keys/{id}`, `POST /me/keys` and `DELETE /me/keys/{id}`. Listing a reader's keys needs their Kavita libraries, so `GET /me/keys` stays in Kotlin until M5.
- **What still goes to Kotlin.** Rust takes one of these only on an exact method and path, and never with an `Authorization` header: checking and logging a script's key stays in Kotlin. `HEAD` always goes to Kotlin. A reader cookie that holds an API key (`wpk_…`) goes to Kotlin, which resolves it. `POST /auth/kavita` goes to Kotlin while the installation key or the Kavita CA bundle won't load.
- **"Library served".** Several routes answer 503 `reader_unavailable` when Kotlin serves no library, which depends on its key file, the library's address and its CA bundle. Rather than repeat those rules, Rust asks Kotlin's own `GET /api/v2/capabilities` on the loopback port. A yes is kept until the child restarts, because Kotlin never stops serving a library once it does. When Kotlin can't be asked, the request goes to Kotlin.
- **Kavita.** `crates/wordperch-kavita` is the Kavita client: `GET /api/Account` and `POST /api/Account/login`, with Kotlin's timeouts (3 s to connect, 8 s in all), no redirects, no proxy and the same failure codes. HTTPS uses rustls with ring, because aws-lc's OpenSSL licence isn't allowed. A `WORDPERCH_KAVITA_CA_FILE` bundle is the only trust for an `https` Kavita; without one, Mozilla's roots are used. The account's creation time is parsed and written as Java's `Instant` does, so a stored value compares equal.
- **OpenID Connect.** `wordperch_accounts::identity` reads the provider as Kotlin's `IdentityProvider` does: the environment's provider, or the one the owner saved, whose secret is in use only while the installation key opens it. Tokens are checked with ring (RSA up to 8192 bits, ECDSA, Ed25519) and the nonce compared in constant time. The provider round that ends sessions a provider has ended runs in Rust once a minute, and the supervisor adds `provider-sessions` to `WORDPERCH_KOTLIN_OFF` so Kotlin's stops. Password sign-in follows the same rule in both servers: `identity::password_sign_in`.
- **The vault.** A Kavita key is kept in the reader's vault (`reader_credential`, sealed with their data key, which the installation key wraps), with the same handles, contexts and audit rows as `CredentialVault`.
- **Rate limits.** Rust keeps its own installation-wide windows with Ktor's semantics and headers: `reader-sign-in` (15 a minute), `oidc-sign-in` (60 a minute, shared by start, callback and back-channel logout) and `display-pairing` (180 a minute). The four study polls that share Kotlin's `display-pairing` bucket stay in Kotlin, so the two windows are counted apart: a household gets slightly more room, never less.
- **Keeping Kotlin's caches right.** Signing a reader out ends the study answers Kotlin cached for that session: Rust calls `POST /internal/invalidate` with `{"scopes":["study"],"reader":…,"session":…}`, where `session` is the session's verifier in Base64. Saving or removing the provider, or changing password sign-in or groups, sends `{"scopes":["identity"]}`, so Kotlin's password gate and `GET /auth/methods` follow.
- **Turning it off.** `WORDPERCH_RUST_ROUTES=off` gives every route back to Kotlin; `on`, the default, keeps them in Rust.
- **Equivalence.** `conformance.py --compare kotlin,rust --oidc` covers each route's refusals in Kotlin's order, its headers (a private header sent twice must be sent twice) and the database rows it leaves.

### Library and reading (M5)

M5 moves the library and reading in slices. The first slice takes the routes that only read and write a reader's own rows. The storage is in `crates/wordperch-library` (shelves, fonts, loans, the Inbox, book titles) and `crates/wordperch-reading` (settings, Your data, the AI read log, statistics and goals, marks, feedback). The routes are in `crates/wordperch-http/src/api/account.rs`.

- **Routes.** Each has its paired-TV twin under `/display/me` where Kotlin has one.
  - Settings: `GET` and `PUT /me/preferences`, `GET /me/data` and `GET /me/ai-log`.
  - Statistics: `GET /me/stats` and `PUT /me/stats/goals`.
  - Fonts: `GET /me/fonts`, `GET /me/fonts/{id}`, `PUT /me/fonts/{id}` and `DELETE /me/fonts/{id}`.
  - Shelves: `GET`, `PUT` and `DELETE /me/shelves/{id}`, `POST /me/shelves`, `PUT /me/shelves/order`, `POST /me/shelves/{id}/books` and `PUT /me/shelves/{id}/books/order`.
  - Marks and the Inbox: `GET /me/books/{id}/marks`, `PUT /me/up-next` and `POST /me/inbox/seen`.
  - The owner's feedback: `GET /admin/feedback`, `PATCH /admin/feedback/{id}` and `POST /admin/feedback/{id}/reply`.
- **What still goes to Kotlin.**
  - Listing shelves and previewing a smart shelf, which need the reader's Kavita libraries and catalog.
  - Adding a font until M6 slice 1, which answers it in Rust.
  - Marking a book and sending feedback about one, which check the reader's access to the book.
  - Statistics for a zone named by region (`Europe/Paris`), which need a time-zone database, until M10 slice S5i; fixed offsets, `Z` and `UTC`/`GMT`/`UT` with an offset are answered in Rust.
  - A body that isn't UTF-8 or doesn't parse, so Kotlin's JSON reader and its 400 replies stay the reference.
- **Shared plumbing.** `reader::signed_in` finds the reader of a session or a paired TV (`display_grant`), renewing a reader's session as Kotlin's `grant` does. `reader::account` runs the work once the grant is still current, on a read connection or in one transaction. In the routes, `account::token` checks the library and the cookie, and `act` runs the work. `Private` records whether Kotlin made the reply private before the step that failed, which decides whether a refusal carries the private headers once or twice.
- **Loans** (`wordperch_library::loans`) are ported whole; renewing and ending one are answered from the second slice. Every read first ends past-due loans: it tells both readers in their Inbox and takes back the borrower's offline access, so a read must run on the writer connection. Kotlin formats due dates in the server's own zone. `day` takes that zone's offset, and the slice that ports lending must supply it.
- **Caches.** No table these routes write is cached in Kotlin, so they call no invalidation hook.

The second slice takes a reader's notes, notebook, highlights, bookmarks and loans once they exist. Their storage is in `crates/wordperch-library` (`notes`, `suggestions`, `notebook`, `highlights`, `bookmarks`) and the routes in `crates/wordperch-http/src/api/annotations.rs`.

- **Routes.**
  - Notes: `PATCH` and `DELETE /notes/{note}`, `GET /notes/{note}/revisions`, `POST /notes/{note}/restore`, `/leave` and `/place`, and `DELETE /note-drafts/{draft}`.
  - Suggestions: `POST /notes/suggestions/accept` and `POST /notes/suggestions/{id}/skip`.
  - The notebook: `GET /notebook` and `POST /notebook/review`, each with its twin under `/display`.
  - Highlights: `GET /highlights` and its twin, `POST /highlights/export-link` and `GET /highlights/export`.
  - Bookmarks and loans: `DELETE /bookmarks/{id}` and its twin, `POST /loans/{id}/renew` and `DELETE /loans/{id}`.
- **What still goes to Kotlin.**
  - Making a note, bookmark or draft, and the per-book lists, which may prepare the book.
  - Listing suggestions and drafts, and lending, which need the reader's Kavita libraries.
  - A request signed in with an API key, a query Rust can't decode as Ktor does, and numbers written in another script.
  - An export link Rust didn't issue. Rust keeps its own one-use links, five minutes each, in memory. A link Kotlin issued (to a script, say) is answered by Kotlin, and a link either server has used is refused by Kotlin. Kotlin forgets its links when the library restarts; Rust forgets its own only when the process restarts.
- **Accepting suggestions** works the suggestions out again over all the reader's notes, so `suggestions` ports Kotlin's merge, file and tag rules exactly. A suggestion's ID is `UUID.nameUUIDFromBytes` of its evidence (`java::name_uuid`), and the notes a merge removes are listed in the order a Java `HashSet` iterates (`java::hash_set_order`).
- **Text rules.** Kotlin counts lengths and offsets in UTF-16, folds case in its regular expressions for ASCII only, and asks `Char.isLetterOrDigit` of each UTF-16 unit. `wordperch_domain::kotlin` has these (`utf16_len`, `substring`, `compare`, `is_letter_or_digit`, `unit_is_letter_or_digit`, `lines`, `to_long`), with `from_units` writing a lone surrogate as `?` as the JVM's UTF-8 encoder does.
- **Stored JSON.** A note kept in `reader_note_revision.absorbed` and an accept kept in `note_operation.result` are written as Kotlin's database JSON writes them: defaults left out (a null chapter or placement, revision 1, empty lists).
- **Flashcards.** SQLite's triggers (V50) give a card its review row and renew it when the note changes; the store opens connections with foreign keys on, so a deleted note takes its review and grades with it.
- **Caches.** No table these routes write is cached in Kotlin. Ending a loan takes back offline access, which Kotlin reads fresh.

Slices 3 and 4 move the export, the phone's view of a TV, and the owner's libraries and works. The storage is in `wordperch_reading::{export, archive, remote}` and `wordperch_library::{matching, works, members}`; the owner's routes are in `crates/wordperch-http/src/api/owner.rs`.

- **Routes.**
  - `POST /me/export-link` and `GET /me/export`, together: a ticket is held by the server that issued it, so one Rust doesn't hold goes to Kotlin. The ZIP is written by hand with DEFLATE level 6, and the conformance suite compares its entries, not its bytes.
  - `GET /devices/{id}/now`.
  - The owner's works: `GET /admin/works/matches`, `POST /admin/works/decisions`, `DELETE /admin/works/decisions/{a}/{b}` and `POST /admin/works/{work}/copies/{copy}/split`. `wordperch_library::matching` is Kotlin's `BookMatching`, with Java's text rules: NFKC then NFD, `\p{L}`/`\p{N}`/`\p{M}` by general category, `\b` around a letter, digit or `_`, `\s` as ASCII, and IDs ordered by UTF-16 code unit.
  - The owner's libraries: `GET` and `POST /admin/libraries`, `PUT /admin/libraries/order`, `PUT` and `DELETE /admin/libraries/{id}`.
  - A reader's accounts on other libraries: `GET /me/libraries`, `PUT` and `DELETE /me/libraries/{id}`.
- **Only what production builds.** `LibraryWiring.shared` is `SharedLibraries.NONE`, so no library beside the first is ever served. Rust answers as Kotlin does with no kinds: the others are `disabled` or `unavailable`, adding one is always 422 `invalid_library` after the body is read, turning on readers' accounts is 422, `kinds` is empty, a reader lists no libraries and linking one is 404. Unlinking still removes the reader's row and the key in their vault, with its audit entry.
- **Caches.** A split sends `{"scopes":["catalog"]}`, which moves Kotlin's catalogue version as Kotlin's own split does. Ordering, changing or removing a library sends `{"scopes":["library"]}`, whose `rebuild` is the reload Kotlin's own change runs. Both are awaited before the reply. A change made while Kotlin doesn't serve the first library goes to Kotlin, and so does one Rust couldn't ask about. When the installation key won't load after the change is kept, the reply is 503 `installation_key_required` and nothing is rebuilt, as in Kotlin.
- **Conformance data.** `serve.py` adds two libraries beside the first, a reader's account on one, and books in a Kavita library no reader sees, so the works routes have links, likely pairs and IDs to decide on. A library beside the first has no catalog in production, and Kotlin can't name one it doesn't serve, so none is seeded.

Slice 5 connects the first library and replaces its source. The storage is in `wordperch_library::source` and `wordperch_accounts::household::record_found`, the Kavita calls in `wordperch_kavita::setup`, and the routes in `crates/wordperch-http/src/api/library_setup.rs`.

- **Routes.** `POST /admin/library`, `POST /admin/library/replacement/preview` and `POST /admin/library/replacement/activate`. Each refuses in Kotlin's order. Once setup starts the reply is private, so later refusals carry the private headers twice, Kavita's failures included.
- **Kavita.** Rust asks what Kotlin asks, in the same order: `Account`, then `Server/server-info-slim` for an administrator, then `Library/libraries`. Connecting also asks `Series/v2` for the six newest series, and the `Pagination` header gives the total. `setup::book_title` is Kotlin's `bookTitle`, with Java's ASCII `\w` and `\s`. `source::origin` checks an address as `Kavita.parse` does with `java.net.URI` (on `identity::java_server_uri`) and stores it as `toASCIIString()` writes it.
- **Kotlin's library.** Two changes send `{"scopes":["library"]}` before the reply: connecting while Kotlin serves no library, and every activation. Kotlin's `rebuild` reads the database and builds the library, as its own setup does. It starts serving a first library, or replaces the one it served and closes the old one with its syncs and caches. Reconnecting the library Kotlin already serves only records the installation, which Kotlin doesn't keep in memory, so it sends no hook. After a confirmed rebuild Rust remembers that Kotlin serves a library. One lock keeps setup and the owner's library changes apart, as Kotlin's `LibrarySetup.lock` does.
- **Kotlin's behaviour, kept.** A preview asks Kavita before it finds there is no library to replace. A preview never loads the installation key; an activation loads it after reading the review. A reconnect with a reader's key leaves the stored installation alone, and one that finds another installation is 409 `source_changed`. `version` is the `kavitaVersion` the account reports, unchanged. `found.books` is Kavita's count of series. Activating a review again answers with the generation it made.
- **What still goes to Kotlin.** An owner's API key (`Authorization`), a body that isn't UTF-8 or doesn't parse, and a connection Rust can't ask Kotlin about first.
- **Conformance data.** The Kavita stand-in has two administrators' keys: one for its own installation and one for another installation at the same address. `serve.py` also starts a fresh install for each server: claimed, with no library. There the owner connects the stand-in and then replaces it with the same Kavita under `localhost`. Each time an invited reader then reads their shelf and Home, which Kotlin answers only after hook `library` rebuilt its library. On the prepared install a replacement is reviewed but never activated.

Slice 6 moves the active library's catalogue syncs. The sync's storage is in `wordperch_library::catalog::{sync, text}`, `copies` and `events`; Kavita's catalogue calls in `wordperch_kavita` (`catalog.rs`); the queue's statements in `wordperch_jobs`; the runner in `crates/wordperch-http/src/api/catalog_sync.rs`.

- **The runner split.** Kotlin still queues every sync (a reader's request calls `Catalog.refresh`, which submits a `catalog_sync` job) and still lists and controls it in Admin → Jobs. With `catalog-sync-runs` in `WORDPERCH_KOTLIN_OFF`, Kotlin's queue never claims a `catalog_sync` row whose subject (`<connection>/<principal>`) names the active library, and that catalogue keeps no key in memory for a run. Other libraries' syncs stay Kotlin's; production serves none. The supervisor adds the switch while Rust's routes are on, as it adds `provider-sessions`. The broader `catalog-sync` switch leaves every `catalog_sync` row to another process.
- **The recover rule.** At start, each queue puts back only the running rows it runs itself: Kotlin's `Jobs` takes a condition per kind (`KotlinRunners.elsewhere`) and leaves rows matching it alone, so a Kotlin restart never requeues a sync the front door is running. The front door recovers the active library's `catalog_sync` rows, with Kotlin's statement and attempt limit, once per library it first runs syncs for.
- **A run.** Every second, while Kotlin serves a library, the runner claims waiting syncs with Kotlin's statements, up to Kotlin's eight lanes. It finds the reader's key as Kotlin's resume does (`with_upstream`: `grantForSchedule`, the key sealed in the reader's row or in their vault, the Kavita account and libraries at once, the account's creation time kept on first use, the owner's narrowing), then writes what `syncNow` and `storeBooks` write, in Kotlin's transactions and statement order. After each catalogue transaction it sends `{"scopes":["catalog"]}`. Progress goes through `report`; a run the owner paused or cancelled sees its token gone at the next report and records `paused` or `cancelled` as Kotlin does. Failure reasons are Kotlin's: `reader_signed_out`, `upstream_key_rejected`, `library_unreachable`, `library_changed`, `unexpected_error`, and in `catalog_sync.failure` the library's code or the name of the exception Kotlin would have thrown. A refused key signs the reader out as Kotlin's `withUpstream` does.
- **Text rules.** Titles, sort keys, summaries, genres and series tags follow Java's regular expressions (ASCII `\s`, `\d`, `\w` and `(?i)`, Java 17's `\b`), UTF-16 lengths and Kotlin's `Char` tests per UTF-16 unit; a release year reads digits of any script, as `toIntOrNull` does.
- **What still goes to Kotlin.** When it resumes a sync, Kotlin also refreshes the reader's other libraries; the runner leaves that to their next request, which changes nothing while production serves no other library.

Slice 6b moves the reads of the active library's catalogue. The query engine is `wordperch_library::catalog::query` (Kotlin's `Catalog`: visibility, conditions, full-text search, orders, keyset pages, counts, series, writers, smart-shelf rules, series totals) with `catalog::states` (where the reader is in each book). The routes are in `crates/wordperch-http/src/api/catalog.rs`, `browse.rs` and `lists.rs`.

- **Routes.** Each has its paired-TV twin under `/display` where Kotlin has one.
  - `GET /books`, `GET /series`, `GET /series/{id}`, `GET /authors` and `GET /authors/{id}`.
  - `GET /me/shelves`, `POST /me/shelves/preview`, `GET /me/lists` and `GET /me/lists/{list}`.
  - `GET /reader/capabilities`, `GET /me/keys`, `GET /note-drafts` and `GET /notes/suggestions`.
- **Reaching Kavita.** `catalog::with_upstream` is Kotlin's `withUpstream` for a session or a paired TV: the key, the account and its libraries at once, a refused key that signs the reader out (also when the route's own Kavita call refuses it, through `library_failed`), the creation time kept on first use, the owner's narrowing and the age limit. It ends in `refresh`, which is `Catalog.refresh` when Kotlin's queue doesn't run the syncs: the 15-minute freshness, the 2-minute back-off after a failure, a cancelled sync waiting the full 15 minutes, and `wordperch_jobs::submit`, which leaves an open row alone. `formatChecked` lives in the front door's memory, keyed by library and reader, and is forgotten when the Kotlin child restarts. A read Rust hands to Kotlin marks it too, since Kotlin's own `refresh` checks the format then; otherwise the first read Rust answers would check again and queue a second sync whenever a series can't be read in the current format. `refresh` writes nothing when `catalog-sync` is in `WORDPERCH_KOTLIN_OFF`.
- **One sync at a time, across two processes.** Kotlin alone never queues a reader's sync while one is under way, because its in-process `pending` holds the next back until the run ends. With the runs in Rust, a request that read the sync's state as under way and submitted just after the sync ended queued a second one. Three changes close that window. `refresh` reads the state and submits in one write. The runner ends the job in the same write that records the sync's end. Kotlin's `refresh`, when it doesn't run the syncs, submits with `unlessFinishedWithin` (fifteen minutes) whenever the state it read said a sync was under way, so the submit's own transaction sees a job that ended since (`FrontDoorTest.withCatalogSyncRunsOffASyncThatJustEndedIsNotQueuedAgain`).
- **Every read writes.** A read renews the session, may keep the account's creation time, may queue a sync, and a series' expected count and the notes' suggestions are kept as they are read. Each runs on the writer connection, in Kotlin's order.
- **Cursors.** A shelf cursor is Kotlin's: `<deadline>:{"p":…,"t":…,"k":[…]}` sealed with the installation's AEAD and bound to the library, the reader, their session (or `display`) and the list's filters, in unpadded base64url. A TV's cursors are also bound to the TV. Anything wrong with one is 422 `invalid_catalog_cursor`.
- **What still goes to Kotlin.**
  - A reader whose first catalogue sync hasn't finished: Kotlin lists their books, series and writers live from Kavita, with a per-process cache of writers. So does every page of such a list (`live.` cursors).
  - A request signed in with an API key, a body or query Rust can't read as Ktor does.
- **IDs.** A library's own ID (a series, a writer, a reading list) is written as Kotlin's `ProviderIdSerializer` writes it: a plain number of up to nine digits as a JSON number, anything else as a string.
- **Kotlin's behaviour, kept.** The ask is checked before the library on `/books`, after it on the TV's. A series or writer that isn't one is refused before the reply turns private; one not found, after. `/me/lists/{list}` reads the reader's view and then reaches Kavita again, so it refreshes twice. A series' expected count waits at most 2.5 s for Kavita and keeps the last count known when Kavita is slow or fails.
- **Conformance data.** When `serve.py` asks for one, the Kavita stand-in gives the second reader's library (Archive) a synthetic catalogue: forty series, eight of several volumes (one lacking a volume, with expected counts from `Series/metadata`), 64 books by eight writers with accented and lower-case names, five genres, books read in Kavita, and three reading lists. The first reader's library stays as it was, so the library's setup and replacement scenarios read what they did. That reader's first request opens a series before their sync has run, which is `catalog_not_ready`. The comparison masks a sealed cursor (`nextCursor` and a request's `cursor=`), whose nonce differs on every server, and a writer's cover in the list of writers, which is the book with the lowest ID and so depends on the IDs each server's sync made. `serve.py` passes `WORDPERCH_RUST_ROUTES` on to the Rust server, so a comparison can run with every route in Kotlin.

The Inbox joins slice 6b: `GET /me/inbox` and its twin `GET /display/me/inbox`, in `catalog.rs`, with the assembly in `wordperch_reading::inbox` (Kotlin's `ReaderAccountStore.inbox` and `Library.inboxFor`).

- **All in the database.** Every kind comes from rows: new books from `catalog_book`, an X-Ray's readiness from its published `enrichment_field_revision` rows, the admin's answers from `reader_feedback`, kept items (replies, loan notes) from `reader_inbox_item`, and the TV's notes from `note_draft`. Nothing depends on Kotlin's memory, so no request is forwarded beyond the usual cases (an API key, the library not served).
- **Order of work.** The library and the cookie, the reader (renewing a session), `with_upstream` (Kavita, perhaps a queued sync), then one write: `stillCurrent`, `Loans.borrowed` (which first ends every past-due loan, any reader's, with its Inbox notes and offline access), then the reads. A book lent to the reader counts as visible while the loan lasts.
- **A reply held to a chapter.** The chapter is `askScope(…).upTo`: chapter-length sections (1000 UTF-16 units or more) counted from 1 up to the section of the place, 0 for a place in no section. The reader has reached it when their confirmed reach (`ConfirmedReach`) is there; a whole book read is every chapter. A saved place there without the reading says so ("Your place is past Chapter …"). The edition is `loadEditionSummaries`' choice: the one with the reader's saved place, else the newest.
- **Kotlin's behaviour, kept.** Texts cut with `take(120)` and `take(160)` in UTF-16 units, a cut emoji written as `?`; curly quotes; the first newest book named for a busy day (`maxBy`); days grouped by UTC day in the order their first book came; a stable sort by whole seconds, so items of one second keep the order they were found in; a held reply that names no book fails with a 500, where Kotlin's `book!!` throws.
- **Conformance data.** The Kavita stand-in dates seven of the Archive's books relative to its start: four two days ago, two nine days ago and one forty days ago. The Inbox scenarios start each item in a new second.

Slice 7 serves a reader's place, reading evidence and chapters. Its rules come first, as pure functions in `wordperch_domain::reading` over the rows a route reads. Golden vectors recorded from Kotlin pin each rule, and the Rust tests (`crates/wordperch-domain/tests/reading_rules.rs`) must give the same answers.

| Module | Kotlin | Vectors |
| --- | --- | --- |
| `anchor`: `valid_offsets`, `anchor_quote` | `shared/core` `Anchor.kt` | `tests/fixtures/reading.json` `anchors`, `invalidOffsets` |
| `coverage`: `merge_read_ranges`, `confirmed_prefix_end` | `shared/core` `Coverage.kt` | `reading.json` `coverage.vectors` |
| `edition_map`: `locate`, `place`, `place_before`, `range`, `heading`, `section` | `shared/core` `EditionMap.kt` | `reading.json` `editions` |
| `reach`: `ConfirmedReach` (the spoiler fence and its front-matter allowance), `place_ahead`, `read_to_place` | `reading/ReadingEvidence.kt` | `tests/fixtures/reading-rules/reach.json` |
| `evidence`: `reading_dwell`, `writer_start`, `acknowledge`, `merged_range` (`saveRange`), `reading_time` (`ReadingStatsStore.record`) | `reading/ReadingEvidence.kt`, `reading/ReadingStatsStore.kt` | `reading-rules/evidence.json` |
| `checkpoint`: `device_label`, `preconditions`, `decide_save`, `opening_checkpoint` | `reading/Checkpoint.kt`, `reading/ReadingRoutes.kt` | `reading-rules/checkpoint.json` |
| `kavita`: `kavita_time`, `kavita_place`, `latest_place`, `furthest_place`, `anchor_offset`, `kavita_place_from` | `library/KavitaPlace.kt` | `reading-rules/kavita-place.json` |
| `chapters`: `read_through`, `completed_chapters`, `complete_chapter` | `reading/ChapterCompletion.kt` | `reading-rules/chapters.json` |
| `shared`: `change` (a command after `sharedSnapshot`'s reset), `Session::stale`, `Command::valid` and `payload`, `require_point` | `reading/SharedReading.kt` | `reading-rules/shared.json` |

- **Making the vectors.** `ReadingRuleVectorsTest` seeds a scratch database for each case, asks the Kotlin code and rolls back. It fails when a committed file differs from what Kotlin answers. Run it with `-Pwordperch.test.writeReadingRules=true` to write the files again. `./tools/verify fixture-parity` runs it, the shared vectors on the JVM and Wasm, and the Rust tests.
- **Kotlin's text rules, kept.** Offsets count UTF-16 units. `\S+` runs split only at ASCII whitespace, as Java's regular expressions do. `isBlank` and `trim` use Kotlin's whitespace. `kavita_time` follows `Instant.parse` and `LocalDateTime.parse` in full, including lowercase `t` and `z`, an empty fraction, `24:00:00`, a leap second and `±HH:MM[:SS]` offsets. `wordperch_reading::account::kavita_time` now calls it.
- **The caller does the IO.** Each function takes the rows Kotlin reads and says what to write: `Save::Write` and the receipt, `Acknowledgement::Recorded` with the range and reading time, `Completion::changed` (which also decides the `chapter.completed` event). Section texts are read through a closure only when Kotlin would read them.
- **Shared reading's commands (slice 8).** `changeShared` mixes its decisions with the checkpoint, evidence and receipt writes. `shared::change` keeps the decisions and asks for what it reads through `SharedBook`, in Kotlin's order: whether another writer plays, the next section, a section's text, the checkpoint save (whose receipt may answer a replay) and the place's revision. It answers with the row to write and the observed range to count. The vectors reset the row first, as `sharedSnapshot` does on every read, and save the place with `checkpoint::decide_save`. The display word and command rules (`DisplayReader.kt`) went with slice 7e.

Slice 7a moves the per-book access check and the routes for a reader's place, chapters and confirmed reading. The storage is in `wordperch_reading::{position, evidence}` and `wordperch_library::offline`; the access check is `crates/wordperch-http/src/api/book.rs`; the routes are in `reading.rs`.

- **Routes.** Each has its paired-TV twin under `/display` where Kotlin has one.
  - `GET` and `PUT /editions/{edition}/progress`, with the TV's `GET` and `PUT`.
  - `POST /editions/{edition}/checkpoint-recovery/export`, `/preview` and `/restore`.
  - `GET /editions/{edition}/chapters` and `POST …/chapters/complete`. A TV always completes as `tv`.
  - `GET /editions/{edition}/read-ranges/reach` and `GET /editions/{edition}/read-ranges?href=`.
- **The access check (Kotlin's `withCheckedEdition`).** `book::checked_edition` is the shared plumbing for every per-book route in slices 7b to 7e. In order:
  1. It finds the edition's book (`book_not_found`).
  2. `Loans.open` ends past-due loans in a write.
  3. It reads the active library's copy and the copy's catalogue row (`bookByCopy`, else `book`). Kotlin's `ownBook` would also try copies in other libraries (#187), but its build opens none (`LibraryWiring.shared` is `NONE`), so its `members` list is always empty.
  4. `catalog::with_upstream_and` asks for the reader's account, their libraries and the copy's series (`Series/{id}`) at once (#77). The series' answer is read only after the account is confirmed. A refused or unknown series hides the copy, as Kotlin's `CopyHidden` does, without signing the reader out.
  5. The book is readable when the series' library is one the reader may see, the catalogue allows the book's age rating and the reader may download (`download_denied`).
  6. With `live`, Kavita's own reader's place is read (`Reader/get-progress`, any failure taken as none). `stillCurrent` is checked.

  A refusal in `OfflineCopies.REFUSALS` deletes the reader's `offline_access` row. When the library doesn't answer at all (`upstream_unavailable`, `upstream_dns_error`), a book confirmed in the last 30 days is still readable: `stillCurrent`, `Loans.expire`, then the kept title. Otherwise the library's failure stands. `book::in_edition` runs the route's work in one transaction once the reader is still signed in the same way.
- **Offline access, kept per process.** A confirmation is written at most every ten minutes per reader and book. The time is held in the front door's memory, as Kotlin holds it in its own (`accessWritten`, S9). Each server may therefore write a confirmation the other would have skipped. Only `confirmed_at` changes, and either value keeps the book readable.
- **What still goes to Kotlin.**
  - A book the reader borrowed: its access is the lender's (`withLoan`, `grantForSchedule`). Rust checks for an open loan before it writes anything for the book.
  - A request signed in with an API key, and a body Rust can't read as Kotlin's `Json` does. Kotlin answers those bodies 400 (`invalid_checkpoint`, `invalid_completion`, `invalid_display_request`, `invalid_checkpoint_recovery`).
  - A precondition header that isn't text.
- **Reading leases and the boot ID (S10).** A reading lease is live only under the boot it was written in: an evidence writer's `server_epoch` or a shared session's `boot`. The front door already makes one boot ID per start and gives it to the Kotlin child as `WORDPERCH_BOOT_ID`. Kotlin's `BootId.current` takes it as it is (32 hex digits). Rust's routes get the same ID as `ApiConfig::boot`, so a lease either server takes holds for the other. Restarting the Kotlin child keeps the ID and its leases, as Kotlin's own restart would not. Restarting the front door ends them. `wordperch_reading::evidence::{solo_writer_active, shared_writer_active}` check a lease against it. Slice 7a writes no lease. `both_servers_share_one_boot_id` in `wordperch-server` and `a_writer_lease_is_live_only_under_its_boot` in `wordperch-reading` pin both points.
- **Kotlin's behaviour, kept.**
  - `PUT /progress` checks the `Origin` itself, then the library, its preconditions (428), the body (415, 413, 400), the reader, `WordPerch-Reader` (`checkpoint_reader_changed`) and the book. Each of those refusals is private once. A save another device overtook answers 412 `checkpoint_changed` with the newer place and its `ETag`. A reused operation answers 409, private twice. A replay answers the receipt's revision without `savedBy`.
  - `GET /progress` is private only once the place is known, so its refusals carry the private headers once. The TV's twin and every other route here make the reply private before the access check.
  - A TV's save is clamped to its section's length in code points (SQLite's `LENGTH`), not in UTF-16 units.
  - `saved_at` comes from SQLite's clock.
  - `chapter.completed` carries `{"href","edition"}` in that order.
- **Conformance data.** The Kavita stand-in takes `POST /stand-in/down` (`true` or `false`). While it is down, every Kavita call is answered 503, so a scenario can read a book offline. The scenarios ask each refusal in the server's order: preconditions, replays and conflicts, a stale save, a TV's saves, recovery codes, chapters, the reach and ranges.

Slice 7b moves the reads of an edition's stored text, and slice 7e the word a phone puts on its paired TV and the TV's reports. The storage is in `wordperch_reading::{edition, display, remote}`; the routes are in `crates/wordperch-http/src/api/edition.rs` and `tv.rs`.

- **Routes.**
  - An edition's text: `GET /editions/{edition}/manifest`, `GET …/blocks/{id}`, `GET …/publication` and `GET …/publication/export`, and the TV's `GET /display/editions/{edition}/section?href=`.
  - The display word: `POST` and `PUT /editions/{edition}/display`, and the TV's `GET /display/reading`.
  - The TV's reports and the phone as its remote: `PUT /display/now` and `POST /devices/{id}/commands`.
- **Stored text only.** These routes read the rows preparing wrote in one transaction (`reading_edition`, `reading_block`, `reading_resource`, `edition_metadata`), never a book's file, so they answer even after the original was evicted. Preparing, markup, images, pages and the original's download stay in Kotlin until M6.
- **No state in memory.** The attachment, its lease and its command receipts (`display_reader_session`, `display_command_receipt`), what a TV last reported (`display_now`) and the phone's waiting requests (`display_remote_command`) are rows. Whether a lease holds, a TV is live (20 seconds) or a request has lapsed (30 seconds) is read from their times on the next request, and none of them is tied to a boot. Kotlin's `DisplayReader.kt` and `DisplayRemote.kt` keep nothing between requests, so Rust could take every route here while Kotlin still served shared reading, which ends an attachment by deleting its row.
- **A book's check without an edition.** A TV's report naming another book than its last, and the phone's `open:<book>`, check the book as Kotlin's plain `withBook` does (`book::with_book`): the copy, its series and the reader's libraries and age rating, but no download check, no offline confirmation and no reading on while Kavita is down. A borrowed book goes to Kotlin.
- **What still goes to Kotlin.** A stored block whose range isn't a whole run of its section, and stored metadata Kotlin's `Json` wouldn't read as `PublicationMetadata`: Kotlin's own reply stays the reference, and the access check runs again there. An API key in the reader cookie, before the export's permission check. A body Rust can't read as Kotlin's `Json` does.
- **Kotlin's behaviour, kept.**
  - The manifest, a block and a TV's section make the reply private before the reader is read, so their later refusals carry the private headers twice. So does a TV's report. The publication, its export, the word routes and the phone's requests make it private only once they have their answer.
  - Exporting the metadata checks the download permission before anything else (Kotlin's `enforceReaderPermissions`): the reader a session cookie names, else the TV's.
  - A block is cut in UTF-16 units and its digest checked; a mismatch is a 500 with Kotlin's message.
  - `GET /display/reading` reads the word through the session of the phone that put it there, renewing it as Kotlin's `grantForDigest` does, and checks the attachment again inside the transaction.
  - A TV's report checks the book it names before the report itself, and nothing after the report checks the TV is still paired the same way. Its title and chapter are trimmed, ASCII whitespace runs become one space, and they are cut at 200 UTF-16 units, a split surrogate pair stored as `?`.
  - The phone's request checks the TV's ID before the reader, and the reader again after the book.
- **Conformance data.** The scenarios pair a TV, read every route's refusals in the server's order, let a shared reading take the TV from the word, turn the reader's downloads off for the export and back on, and send the TV requests before it reports, on Home and while reading.

Slices 7c and 7d move a reader's own things in one book: the routes are in `crates/wordperch-http/src/api/books.rs`, the storage in `wordperch_library::{notes, bookmarks, loans, events}` and `wordperch_reading::{marks, feedback, stats}`, and Kavita's reading-list writes in `wordperch_kavita::catalog`.

- **Routes.** Each has its paired-TV twin where Kotlin has one.
  - `GET /books/{id}/notes`, `…/notes/review` and `…/bookmarks`; `POST …/notes` and `…/bookmarks`; a TV's `POST /display/books/{id}/note-drafts`.
  - `GET` and `POST /books/{id}/loans` (lending).
  - `PUT /me/books/{id}/marks`, `POST …/start-over`, `POST /me/stats/finishes` and `POST /me/feedback`.
  - `POST /me/books/{id}/lists` and `DELETE …/lists/{list}`: Kavita's `ReadingList/create`, `update-by-chapter` or `update-by-series` and `delete-item`, in Kotlin's order, then the reader's lists again.
- **The book's access.** `book::with_book` (slice 7e) now ends past-due loans before the copy's check, as `withBook` does, rather than inside it, so that `book::opens_own` (`opensOwn`, asked of the lender and the borrower) reads no loans. A scheduled reader's grant (`grantForSchedule`) is `catalog::scheduled`.
- **What still goes to Kotlin.**
  - A book the reader borrowed (`withLoan`), except `GET …/loans`, which reads only the database.
  - A note, bookmark or draft for a book with no edition yet: Kotlin prepares the book (M6). Rust checks for an edition before any other work.
  - API keys, and bodies Rust can't read as Kotlin's `Json` does.
- **Kotlin's behaviour, kept.**
  - A note's own ID answers the note already kept; another reader's ID is `invalid_note`. A note saved with a draft's ID ends the draft. A highlight emits `highlight.created`, a note `note.created`; neither is emitted for a book the reader made private to AI.
  - A bookmark at a place already marked answers the one kept. An excerpt's ASCII whitespace runs become one space. A reader keeps at most 500 bookmarks in a book.
  - A TV marks a book, starts it over and sends feedback about it without the book's access check. Starting over is never private.
  - A loan's end is midnight in the server's zone, read through SQLite's `localtime` until M10 slice S5i, then `java::system_offset`.
  - Adding to or removing from a list answers 200 with the reader's lists, not the 204 the contract said.
- **Contract.** It now declares the 400, 413, 415 and 422 replies these routes send, a TV's note as 201, and the lists the list writes answer. The Dart client is generated again.
- **Conformance data.** The Kavita stand-in answers `Series/{id}` for its catalogue's series and `ReadingList/create`, so a second reader's Archive book can go onto lists. That book has no edition, so its notes and bookmarks show the Kotlin path.

Slice 8 moves the evidence writer and shared reading together, the two holders of S10 leases. The routes are in `crates/wordperch-http/src/api/writer.rs` and `shared.rs`; the storage is in `wordperch_reading::evidence` (`start_writer`, `acknowledge`, `stop_writer`, `save_range`, `record_time`) and `wordperch_reading::shared`.

- **Routes.**
  - The evidence writer: `POST /editions/{edition}/read-ranges/writer`, `POST …/read-ranges` (a batch) and `DELETE …/read-ranges/writer/{epoch}`, with their TV twins under `/display`.
  - Shared reading: `GET`, `POST` and `DELETE /editions/{edition}/shared-reading`, `GET …/shared-reading/text?href=` and `POST …/shared-reading/commands`; the TV's `GET /display/session`, `GET …/session/text` and `POST …/session/commands`.
- **Shared state: none in memory.** Every lease and session is a row (`reading_evidence_writer`, `shared_reading`, `shared_reading_receipt`), live only under the boot it was written in and while its time holds. Kotlin's `EvidenceWriter` and `SharedReading.kt` keep nothing between requests apart from the boot ID, and there is no stream, long poll or timer behind these routes. With the front door's one boot ID (S10), a lease either server took keeps the other's writers out, and neither resets the other's sessions. Rust can therefore take every route here, and a request it gives back still finds the same rows. Voice bookmark turns (`voice_bookmark_turn.boot`) use the boot ID for their own table only and stay with intelligence (M8).
- **Proved on a disposable front door.**
  - A browser lease taken through the Kotlin child refuses the TV through Rust, and Rust takes the batch and the release. A TV lease Rust gave refuses the browser through Kotlin.
  - After the Kotlin child is killed and restarted, it still refuses the browser and takes a batch of Rust's lease.
  - A session Kotlin started reads in Rust unreset. Rust's play keeps Kotlin's writers out, and Kotlin sees the play.
  - With the Kotlin child stopped (`SIGSTOP`), every route here answers from Rust.
- **What still goes to Kotlin.** A book the reader borrowed (`book::checked_edition`), an API key in the reader cookie or an `Authorization` header, and a body Rust can't read as Kotlin's `Json` does (400 `invalid_reading_batch` or `invalid_shared_command`). Everything is also given back while the front door has no boot ID.
- **Kotlin's behaviour, kept.**
  - The browser's writer start, batch and release make the reply private before the reader is read, so their later refusals carry the private headers twice. Their checks of the body (422 `invalid_reading_batch`) and of the epoch come first, once. A TV's start and batch check its cookie's shape first (401, once). A TV's release is made private only once it's done.
  - A release checks neither the book nor `stillCurrent`, and a lease that isn't the device's is no failure. A TV's lease is the TV's own pairing's, and starts from the place's revision now, whatever it sent.
  - Every shared reading route is private only once it has its answer. A TV's command doesn't check its cookie before the body. The browser's session is found by the cookie's verifier before the reader is read (and renewed). A TV's is found through `displaySelf`, then read as the phone that owns it (`grantForDigest`). Both are found again inside the transaction, where a changed session reads as none: 204 for a read, 404 `shared_session_missing` for its text or a command.
  - Stopping a session runs no book check. It refuses while the TV writes and plays (`shared_writer_busy`, after the read's reset), and having nothing to stop is no failure.
  - A command's receipt keeps the command as kotlinx writes it (`epoch, revision, operationId, action`, then `offset`, `wpm` and `observedEnd` when set). The same operation from another side or with another payload is a conflict. Receipts older than 1024 revisions go. `pending` is written as `null` when there is none.
- **Contract.** A TV's writer start and batch now declare 409, 413, 415 and 422, and its release 422. The Dart client is generated again (unchanged).
- **Conformance data.** The scenarios pair their own TV and remove it at the end. Each refusal is asked in the server's order. The writer scenario covers a batch sent too early, counted, replayed and conflicting, another device's batch, a stale epoch after release, and the TV's own lease. The shared reading scenario starts a session, reads it and its text from both sides, plays it while a writer is refused, counts a heartbeat, offers it to the TV and takes it back, and stops it. Waits are fixed and far from the dwell either way: a batch over many words is sent at once, and one over three words after 700 ms. Reading time's `hour` is masked as a time, as a run may cross an hour.

Slice 9 moves a book's cover and the sign-in wall, in one build. The routes are in `crates/wordperch-http/src/api/covers.rs`, Kavita's call in `wordperch_kavita::Kavita::cover` and the wall's files in `wordperch_library::showcase`.

- **Routes.** `GET /books/{id}/cover` and the TV's `GET /display/covers/{id}`; `GET /showcase` and `GET /showcase/{slot}`.
- **A cover is Kavita's.** `book::book_cover` is `withBook` with the cover as its action: `Image/chapter-cover` for a book that is one of several in its series, else `Image/series-cover`, asked once the reader may open the book and before the closing `stillCurrent`. Nothing is resized, re-encoded, cached on disk or given an `ETag`, so the bytes and type are Kavita's own and a conditional request is answered 200. Kotlin's cover mapping applies, not the JSON one: 401 signs the reader out, 403, 404, a type other than JPEG, PNG, WebP or GIF (cut at `;`), and an empty or oversized image (over 2 MiB) hide the book (404 `book_not_found`), and any other failure, a broken connection included, is 503 `upstream_unavailable`. The reply is private once.
- **One process writes the wall (N5-1).** Kotlin's `Showcase` loaded `index.json` once per library, so two writers could fill one slot twice or drop each other's entries. Now:
  - the front door records every cover either server serves. While Rust answers its routes, the supervisor adds `sign-in-wall` to the child's `WORDPERCH_KOTLIN_OFF`, and Kotlin never writes the wall. A cover Kotlin still serves (an API key, a borrowed book, a `wpk_` cookie) passes through `Api::keep_forwarded_cover`, which keeps a 200 of one of Kavita's types and at most 2 MiB on the wall before passing the reply on, as Kotlin's `showOnWall` would have.
  - Both servers read the wall from its files on every request (`Showcase` in Kotlin now does too). Kotlin's own reads, Admin's count of covers and a wall request it answers, see what Rust wrote at once, and a source replacement starts the new library's empty wall in both.
  - Files are written as Kotlin writes them: `{n}.img`, `{n}.type`, then a compact `index.json` in insertion order, each through an owner-only `.slot-<n>.part` file moved into place, under `WORDPERCH_ASSETS_DIR/showcase/<connection>`.
- **What still goes to Kotlin.** The cases above, a slot written in another script's digits, and a slot whose type file isn't one of Kavita's four types or can't be read.
- **Kotlin's behaviour, kept.** The wall lists slots in order with `Cache-Control: no-store` and the server's name, and is empty while no library is served or the owner turned it off (Admin still counts the slots kept). A slot answers `public, max-age=3600` and `nosniff`; an unknown, malformed or empty slot is 404 `book_not_found`, private. A cover opened while the wall is off isn't kept. A full wall (24) keeps its covers.
- **Contract.** The TV's cover declares Kavita's four image types, 403 and 409, as the reader's does. The Dart client is unchanged.
- **Conformance data.** The Kavita stand-in gives some of the Archive's one-book series a JPEG, a GIF, a WebP with a parameter on its type, an image of exactly 2 MiB, a 404, a 403, an SVG, an oversized and an empty image and a 500. The scenarios read the covers as the reader and a TV, fill the wall to 24 through both servers (an `Authorization` header that is no API key sends a request to Kotlin, which ignores it), compare each slot's bytes with its cover, turn the wall off and on, and check Admin's count without recording it. The fresh install's wall is empty before its library is connected and after its source is replaced. Non-JSON bodies are compared by length and FNV-1a hash of every byte.

### Book formats (M6)

M6 moves preparing a book, and every route that reads a book's file, to Rust: markup, images, PDF and comic pages, words, the original's download, and reader fonts. The code is in `crates/wordperch-content` (synchronous, no database), the helper program `crates/wordperch-content-helper`, and `wordperch_kavita::Kavita::download`.

| Slice | Scope | Ships routes |
| --- | --- | --- |
| P | Plumbing: the JDK 17 behaviour the formats depend on, `ZipFile`'s reading, reading blocks, the helper process, the format vectors, Kavita's original download | none |
| 1 | Fonts: sfnt, WOFF and WOFF2 checks and naming | `POST /me/fonts` |
| 2 | EPUB text, markup, images and metadata | none |
| 3 | KEPUB and FB2, and format sniffing | none |
| 4 | Comics: CBZ, CB7 and CBR, page sizes and order, ComicInfo, page drawing | none |
| 5 | PDF `wp-pdf-text-2` on pdfium | none |
| 6 | One build: preparing and every route that touches originals or prepared files, eviction, prefetch, the `pdf_pages` job | the rest |

Slices 1 to 5 can be built in parallel after P. Slice 6 needs all of them.

- **Byte for byte.** EPUB, KEPUB, FB2 and comics keep their text versions, so their text, blocks, metadata, markup and layout must match Kotlin's exactly. `FormatVectorsTest` records what Kotlin makes of every book in `tests/fixtures` and of a synthetic corpus of awkward inputs (`tests/fixtures/formats.py`), plus the JDK 17 behaviour underneath, in `tests/fixtures/formats/`. `wordperch-content` is checked against the same files, and `./tools/verify fixture-parity` runs both. Generated files (converted EPUBs, drawn pages) are caches and need not match.
- **The JDK underneath.** `wordperch_content::java` ports what the output depends on: `Float.toString` and `Double.toString` as JDK 17 writes them (not the shortest digits of JDK 19+), UTF-8 decoding with the JDK's replacements, Java's `\s`, `\p{Z}` and `Character.isDigit` from Unicode 13, simple case mapping and `compareToIgnoreCase`, `java.net.URI` and `URLDecoder` for hrefs, `TimSort` and `HashMap` key order for comic pages. `wordperch_content::zip` reads archives as `java.util.zip.ZipFile` does. The vectors check every code point and hundreds of thousands of sampled floats.
- **Native code runs in a helper process.** pdfium (PDF) and unRAR (CBR) are C and C++ libraries that read whatever a library holds, so the server never links them. For each such job it starts `wordperch-content-helper`, installed next to the `wordperch` binary (or named by `WORDPERCH_CONTENT_HELPER`). The server writes one JSON request on its standard input and reads one JSON reply from its standard output (`wordperch_content::helper`, protocol 1, refused on a mismatch). The helper caps its own address space, CPU time and file size and turns off core dumps before it reads anything. The server runs it with an empty environment, kills it at a timeout and stops reading past an output limit. A crash, a timeout or an unreadable reply is a failure of that job only. `xtask deps-check` keeps `pdfium-render` and `unrar` in the helper, and the helper away from IO crates and every workspace crate but `wordperch-content`. The helper does not yet confine what it can read (seccomp or Landlock); it is given paths the server checked.
- **PDF gets `wp-pdf-text-2`.** PDFBox can't run on pdfium, so PDF text gets a new text version, even where it comes out the same, and its layout and words files a new version in their names (`layout-2.json`, `words-<n>-2.json`), next to Kotlin's `-1` files. A book prepared as `-1` is carried to `-2` by the edition map, as any new edition is.
- **One preparer.** Kotlin must stop preparing in the same build that hands preparing to Rust. Kotlin's callers that still prepare (Ask, study, the metadata job, OPDS) ask Rust then, so two processes never prepare, evict or prefetch one book, and a PDF never flips between `-1` and `-2`.
- **Rollback keeps notes.** A rollback to Kotlin must never move or lose a note, highlight or place. See [PDF text and pages](#pdf-text-and-pages-slice-5) for how `-2` is stored so that it holds.
- **Kavita's original.** `Kavita::download` streams `Download/chapter` to a file the caller names, hashing as it writes, at most `MAX_ORIGINAL_BYTES` (512 MiB). 401 and 403 are `download_denied`, 404 `book_not_found`, more than the limit `epub_size_limit`, no bytes or a length other than `Content-Length` `incomplete_epub`, and anything else `upstream_unavailable`. As with Kotlin's Ktor client, whose request timeout runs until the body is read, the whole download must arrive within 8 seconds.

#### Reader fonts (slice 1)

`POST /me/fonts` answers in Rust. `wordperch_content::fonts` ports `FontFiles`, and `wordperch_library::fonts::add` ports `ReaderFontStore.add`.

- **The same files refused, the same bytes kept.** WOFF is inflated as `java.util.zip.Inflater` does. WOFF2's Brotli stream is decoded with `brotli-decompressor`, and its transformed `glyf`, `loca` and `hmtx` are rebuilt by Kotlin's rules. `fontbox` repeats how FontBox 3.0.8 reads every table it parses, up to the exception that refuses a font. That covers every table in the directory, the choice of `cmap` subtable, `name` decoding with the JDK's charsets, `GSUB`, `post`, `kern` and `VORG`, and for an OTF the whole CFF. Rust keeps the same plain bytes, names, weight, slant and writing systems.
- **Hostile files.** Where FontBox would loop or allocate without bound, Rust reads lazily and reaches the same answer. Two approximations are documented in the module. Bytes after a WOFF2's Brotli stream longer than 4 KB are refused by the JDK's buffering, and Rust only approximates where. A composite glyph 0 nested deep enough to overflow FontBox's stack is not followed.
- **Vectors.** `FormatVectorsTest` records the fixture fonts, a synthetic corpus written by `formats.py` (odd directories and names, every `cmap` format, composite glyphs, named and CID-keyed CFF, WOFF, WOFF2 with transformed tables, collections), 12 seeded damaged copies and two truncations of each: 315 vectors. They hold no exception text, so they're the same on every JDK 17 build. A one-off run of more than 10,000 damaged copies agreed too.
- **The route.** It refuses in Kotlin's order: the origin, then `Content-Length` and then the bytes against 10 MiB (both before the reply is private), the library, sign-in, then the check, on a blocking thread. The store's deduplication, 40-file and 200 MiB limits run in one transaction. Whatever Rust answers, it reads and drops the rest of the upload first (up to 64 MiB), as Ktor does, so a client still sending gets the answer. A `name` query that Ktor would refuse or decode its own way goes to Kotlin: a malformed escape, bytes that aren't UTF-8, or more than 1,000 parameters.
- **Shared state.** Fonts are rows in the database that both processes read, so listing and reading a font need no invalidation.
- **Contract.** The route now also declares 400 (a query Ktor can't decode) and 503.

#### PDF text and pages (slice 5)

- **pdfium.** The flake takes `pdfium` from the pinned nixpkgs (build 8110, Apache-2.0 with BSD-3-Clause and MIT parts; about 139 MiB of closure). `pdfium-render` 0.9.7 (MIT or Apache-2.0) loads it at run time from the path in `WORDPERCH_PDFIUM_LIBRARY`. The server's Nix build bakes that path into the helper, and the development and CI shells export it. The server passes the variable on to the helper, so another library can be named. Without a library the helper answers `pdfium_unavailable`. `pdfium-render` needs its `thread_safe` feature even in a single-threaded helper, because only then does `Pdfium::new` initialise the library. The server package builds `wordperch` and `wordperch-content-helper` together, so the helper sits next to the server.
- **Helper jobs.** `Pdfium` names the library loaded. `PdfRead` gives every page's size, rotation and stripped text, plus the outline, title, author and language. `PdfWords` gives one page's text and word boxes. `PdfRender` draws one page at a width to a file the server names. Encrypted files are `unsupported_pdf_encryption`, files with more than 5,000 pages `pdf_text_limit`, and anything pdfium can't open or a panic `invalid_pdf`. The usual helper limits apply: past the timeout the job is killed; past the memory or file-size limit the helper aborts and only that job fails. The helper tests cover each case and a 5,001-page file.
- **Text.** pdfium gives glyphs; `wordperch_content::pdf::strip` is a port of PDFBox's `PDFTextStripper` over them. It ports the position sort (with TimSort's fallback), overlapping and duplicate glyphs, diacritics, word and line separation, paragraph starts and indents, list items, NFKC and bidi word order. The chapter plan, page-number lines, hyphen joins, title and limits are Kotlin's `Pdf.kt` exactly, and so are the scan rule, metadata and markup. pdfium reports no font height or space width, so standard-14 fonts that aren't embedded use PDFBox's AFM heights and space widths. Other fonts use the glyph box height × 0.625, and the page's own space advance.
- **Files.** The text version is `wp-pdf-text-2`, the layout `pages/<sha>/layout-2.json` and the words `words-<n>-2.json`, next to Kotlin's `-1` files and never in place of them. Page images keep Kotlin's sizes: the target width, and a height that is the page's aspect ratio floored, with the same width ladder and height cap. Text pages are PNG and scans JPEG at quality 85, on white, with annotations and form fields drawn. The pixels are pdfium's, not PDFBox's, and the PNG compression differs from ImageIO's. Drawn pages are a cache, so slice 6 names them with the version (for example `<page>-<width>-2.png`) and their ETag carries it, so a `-1` page is never served for `-2`.
- **Parity.** `crates/wordperch-content-helper/tests/pdf.rs` records what pdfium reads from every PDF in `tests/fixtures` in `tests/fixtures/formats/pdfium/`. `tests/vectors/pdf.rs` checks what `wordperch-content` makes of those recordings against Kotlin's `-1` vectors and records `-2` in `tests/fixtures/formats/pdf-2/`. On every fixture — `text.pdf`, `scanned.pdf` and the new corpus of columns, indents and a list, hyphenation, ligatures, Hebrew, rotated pages, pictures only, an encrypted file and a damaged file — `-2`'s text, plan, layout, metadata, markup and refusals equal Kotlin's. Word boxes differ only in the fourth decimal on some pages, because pdfium's standard-14 widths differ slightly from the AFM's and the floats add up in a different order.
- **Carry-over gate.** For each fixture, the vector test places one note, one bookmark and one confirmed range at every 10th word of Kotlin's `-1` text, with lengths of 1 to 12 words from a seeded generator. It carries them to `-2` with `EditionMap.locate`, `place` and `range`, as `NoteCarryOver` does.

  | Fixture | Notes | Places | Ranges |
  | --- | --- | --- | --- |
  | `text.pdf` | 183/183 | 183/183 | 183/183 |
  | `columns.pdf` | 249/249 | 249/249 | 249/249 |
  | `hyphenation.pdf` | 89/89 | 89/89 | 89/89 |
  | `indents.pdf` | 131/131 | 131/131 | 131/131 |
  | `ligatures.pdf` | 53/53 | 53/53 | 53/53 |
  | `rotated.pdf` | 124/124 | 124/124 | 124/124 |
  | `rtl.pdf` | 45/45 | 45/45 | 45/45 |
  | `scanned.pdf`, `images.pdf` | no text | | |

  The gate is 100% for a fixture whose `-2` words equal `-1`'s, and at least 98% over all fixtures. A note that doesn't carry is marked for review, never lost.
- **Rollback.** `-2` is stored so that Kotlin never reads it as its own:
  - **Separate edition.** `-2` is its own `reading_edition` row, with its own resources, blocks, metadata and `-2` files. Rust never changes a `-1` row or file. Kotlin's prepare looks up its edition by `(series, file, wp-pdf-text-1)`, so after a rollback it opens its own `-1` edition, and `NoteCarryOver` brings every note made on `-2` back by its quote.
  - **Kotlin guard (this slice).** In the current Kotlin build:
    - markup, images, layout, pages and words refuse a `wp-pdf-text-*` edition other than `-1` with `edition_requires_prepare`, so Kotlin's layout and words are never applied to `-2` text;
    - choosing a book's edition for notes, bookmarks, summaries and the offline copy prefers editions whose pages Kotlin reads;
    - `carryPlaces` brings back a place saved more recently on another text version of the same file. It matches the place word for word, never by guess, and raises the revision so devices see the change.
  - **Slice-6 duty.** While a build without the guard is a rollback target, Rust writes every `-2` checkpoint through to the `-1` edition, mapped with `EditionMap.place`.
  - **The test.** `PdfRollbackTest` builds a `-2` edition from the recorded vector, with a running header that shifts one chapter's offsets. The reader reads on `-1`, then on `-2`, then goes back. It checks:
    - every note sits on its own quote in `-1` text;
    - the bookmark and the newest place are kept;
    - the `-2` rows and files are unchanged.

    Results:

    | Build | Build-agnostic test | Guard tests |
    | --- | --- | --- |
    | Current build | Pass | Pass |
    | Shipping revision `db864662` | Pass | Fail as expected: it has no guard |

  - **Residual risk on the shipping revision.** It picks the edition with the newest row, so after a rollback, a note made there, or a client still holding a `-2` edition ID, can meet `-2` text with `-1` offsets. This only matters where the two texts differ, and they are identical on every fixture. Notes and places that exist at the rollback are not moved.
- **API for slice 6.**
  - Rust prepares with `pdf::read(&helper, path)`, which gives `PdfBook { resources, layout, metadata, headings }` ready for the existing tables. `Layout::to_json` writes `layout-2.json`.
  - Rust gets words with `pdf::read_words(&helper, path, page)`, which gives one group's `words-<n>-2.json` contents, and pages with `pdf::render(&helper, path, page, width, text, output)`.
  - `pdf::drawn_size`, `PAGE_WIDTHS` and `PdfError::code` give the route answers.

#### EPUB (slice 2)

- **Crates.** `wordperch_content::epub` ports `Epub.kt` (`wp-epub-text-1`). Chapters are parsed by html5ever 0.40 (MIT or Apache-2.0) into our own tree (`wordperch_content::html`), which follows jsoup 1.24's model: its tag sets, `text()` rules and errors. The container and package go through `wordperch_content::xml`, which decodes bytes as Xerces does and parses with roxmltree 0.21 (MIT or Apache-2.0), DOCTYPE refused. Hrefs go through the slice-P `java.net.URI` and `URLDecoder` ports, and archives through `wordperch_content::zip`.
- **Where jsoup leaves the HTML standard.** html5ever follows the standard, so a wrapper between its tokenizer and tree builder (`html/tokens.rs`) does what jsoup does instead:
  - CR and CRLF stay as written (the standard turns them into LF). This matters where whitespace is kept (`pre`, notes, `alt`).
  - The first line break after `<pre>`, `<listing>` or `<textarea>` is dropped however it was written.
  - Whitespace after `</body>` goes to the `html` element, and after `</html>` to the document, not into the body.
  - A `<noscript>` holds markup, not raw text, until its own `</noscript>` (`html/island.rs`, after jsoup's `processNoscriptToken`). A `</noscript>` inside a comment or an attribute there does not end it.
  - Lone surrogates written as references survive, and `<template>` contents are ordinary children.
- **Where Xerces leaves roxmltree.** `xml` picks the reader from the byte order mark or first four bytes (UTF-8, UTF-16, UCS-4, EBCDIC) and switches right after `?>` to the declared encoding:
  - UTF-8 is Xerces's strict reader, with overlong forms refused; `US-ASCII` and its names refuse bytes from 0x80 up.
  - A declared UTF-16 after an 8-bit declaration is Java's decoder.
  - Every single-byte charset Xerces names maps to the JDK's table (`xml/charsets.rs`): ISO-8859-x, windows-125x, KOI8-R and the IBM PC and EBCDIC code pages. Slice 3 adds the multi-byte charsets and Java's own names.
  - The declaration's order, spacing and version are checked, and so are XML 1.1's line ends and control references.
  - XML 1.0 names follow the fourth edition's tables (`xml/names.rs`), narrower than roxmltree's fifth edition.
  - Secure processing's name and attribute limits apply.
- **Corpus.** `tests/fixtures/formats.py` adds 85 EPUBs to the repository's own (103 corpus files, 1.4 MiB, plus 668 KiB of vectors):
  - `html-rules.epub`: 46 chapters of misnesting, tables, ruby, `pre` and `textarea`, comments, `noscript`, `template`, `iframe`, hidden elements, SVG and MathML, entities, odd spaces, 600-deep nesting, text after `</body>`, a doctype and `<meta charset>`, frameset, CRLF, `plaintext`.
  - `notes.epub`: note references across chapters, duplicate and encoded ids, figures and `alt`.
  - Metadata: 3 books of limits, duplicates, controls and XML 1.1, and 8 seeded random ones.
  - 25 encodings and declarations, and 28 package and archive rules (spine, hrefs, rootfile, size limits, encryption, 4,097 entries).
  - 16 seeded random books of 24 chapters each, with mixed line endings.
  `every_epub_reads_as_kotlin_reads_it` checks text, blocks, metadata, markup, images and refusals for all 104 EPUB vectors (the corpus's 103 and `tests/fixtures/ebooks/orchard.epub`). `epub_fuzz.rs` runs 8,000 seeded random HTML and XML inputs through the readers.
- **Inputs that don't match.** Three classes read differently from Kotlin. Each has a `residual-*.epub` vector, which the test requires to differ exactly there:
  - **Nesting deeper than 512 elements.** jsoup closes the deepest open element when its stack reaches 512 (`Parser.setMaxDepth`). html5ever has no limit and keeps its stack private, so the wrapper can't trim it. For `<div>` × 600 then `<p>a<b>b</b></p>`, Kotlin gives `"a\n\nb"` and Rust `"ab"`.
  - **A tag that mixes line-break forms around a broken attribute value.** html5ever reports no positions inside a tag, so a CR inside an attribute value comes back only when every break in that tag is written the same way. For `<img\nsrc='…' alt='one\r\ntwo'/>`, the `alt` in markup is `one\r\ntwo` in Kotlin and `one\ntwo` in Rust.
  - **Charsets Rust has no decoder for.** Slice 3 closed the multi-byte gap (see [KEPUB and FB2](#kepub-and-fb2-slice-3)). What remains is a package or container in a Java charset that no decoder here reads, such as Big5-HKSCS (`residual-opf-big5-hkscs.epub`). Rust refuses it as `invalid_epub`, where Kotlin reads it.
- **API for slices 3 and 6.**
  - `epub::extract(path)` gives `Publication { resources, metadata }` or a `Failure` whose `code()` is Kotlin's error code. `Publication::texts()` feeds `blocks::reading_blocks`, and `Metadata::to_json` is the stored JSON.
  - `epub::markup(path, href)` and `ChapterMarkup::to_json` give the markup route's body. `epub::image(path, entry)` gives an image's bytes and type, or `None`.
  - KEPUB and FB2 build on `html::parse` (jsoup's `Jsoup.parse`), `html::text` (`text()`, block tags) and `xml::with_document` (namespace-aware DOM reads: `elements_by_tag_name_ns`, `attribute`, `text_content`).

#### KEPUB and FB2 (slice 3)

- **Crates.** `wordperch_content::ebooks` ports `Ebooks.kt`, `Kepub` and `Fb2`. KEPUB keeps `wp-kepub-1` and FB2 and FB2 in a zip keep `wp-fb2-1`. The converted EPUB goes through `epub::extract`, so text, blocks, metadata, markup and images come from the same code as any EPUB. Rust writes the zip itself (`ebooks/write.rs`, `flate2`). The archive bytes are a cache and differ from `ZipOutputStream`'s, but every file in it is the one Kotlin writes, byte for byte. The vectors record each converted file's SHA-256.
- **The JDK underneath.**
  - `java::base64::mime_decode` is `Base64.getMimeDecoder()`. It skips characters outside the alphabet, and treats a `=` that comes too early, a lone `=` or an alphabet character after the padding as an error.
  - `Kepub.unwrap` finds tags with three Java regexes. Rust matches them by hand over UTF-16 units: ASCII-only case folding, Java's `\s`, and `\b` as JDK 17 sees it. In `\b`, a word character is `_` or a Unicode 13 letter or digit, and a non-spacing mark after one counts too (`Pattern.hasBaseCharacter`). `java::chars::is_letter_or_digit` and `is_non_spacing_mark` correct Rust's newer tables back to Unicode 13: 88 letter and digit ranges and 34 mark ranges, plus U+1734 and U+1171E, which were marks in Unicode 13.
  - FB2 attribute lookups follow the DOM's attribute order. Xerces sorts attributes by qualified name, with namespace declarations included, so `l:href` and `b:href` on one element give the first in that order.
- **Charsets.** The lead decision was to close the multi-byte gap, so that Rust never refuses a book Kotlin reads, for FB2 and for the EPUB container and package alike (`xml/multibyte`).
  - **Decoders.** Each of Java's decoders is ported: `DoubleByte` (Shift_JIS, windows-31j, EUC-KR, GB2312, GBK, Big5), `DBCSONLY` (JIS X 0208, JIS X 0212), EUC-JP, GB18030 (2022 mappings, four-byte and supplementary ranges), ISO-2022-JP, ISO-2022-KR and ISO-2022-CN. A malformed or unmappable sequence takes exactly as many bytes as in Java, which decides what follows it. A short tail at the end becomes one U+FFFD, as `StreamDecoder` does.
  - **Mappings.** The mappings are `encoding_rs` 0.8 ((Apache-2.0 OR MIT) AND BSD-3-Clause), corrected where JDK 17 differs. `xml/multibyte/tables.rs` holds 197 runs of corrections, generated from the JDK's own tables. Examples: the WHATWG extensions Java lacks (NEC and IBM rows, HKSCS, UHC, GBK beyond GB 2312) and Java's own choices (Shift_JIS `0x815C` as U+2014 and `0x8160` as U+301C, Big5's kana rows, GB18030-2022's PUA moves). The CNS 11643 planes for ISO-2022-CN, which `encoding_rs` lacks, are the JDK's (`cns11643.bin`, 30 KB deflated).
  - **Names.** The JDK's Xerces allows Java encoding names. A name its `EncodingMap` lacks goes to `Charset.forName` as written, so `Cp1252`, `UTF8`, `SJIS`, `x-MacRoman` and `UnicodeBigUnmarked` all read. `xml/java_names.rs` holds every name and alias of the 173 JDK 17 charsets, and the 38 single-byte tables Xerces's map doesn't name (Mac, KOI8-U, ISO-8859-16, the other IBM pages). Java's UTF-8, US-ASCII and UTF-16 decoders back their Java names.
  - **Proof (`java-charsets.json`).**
    - For each of the 13 multi-byte decoders: every two-byte input, every EUC-JP `0x8F` triple, every GB18030 four-byte sequence, and 100,000 seeded random byte strings of up to 16 bytes from a palette of escapes, shifts and lead and trail bytes, all decoded with Java's REPLACE action.
    - Every Java charset's aliases, and the 256 characters of each of the 106 single-byte charsets.
    - 164 documents parsed by Xerces in 82 declared names: IANA names, Java names and unknown names, each once clean and once with bad bytes.
    - Rust matches every one. The exception is Java charsets with no decoder here: `undecoded` lists 51 (Big5-HKSCS, EUC-TW, ISO-2022-JP-2, `x-windows-949`, `x-mswin-936`, the IBM double-byte pages, `x-JISAutoDetect`, UTF-32, CESU-8 and the like), and the test requires exactly those refusals.
  - The vectors hold decoded text and outcomes only. JDK 17 patch releases share these tables, so they are the same on 17.0.20 and 17.0.21.
- **Corpus.** `formats.py` adds 52 files to `corpus/ebooks` (55 in all), 11 EPUB packages in multi-byte and Java-named charsets, a Big5-HKSCS package and a Shift_JIS container:
  - FB2 structure: every element `Fb2.epub` maps, metadata rules, binaries kept, skipped and replaced, notes bodies, attribute order.
  - FB2 refusals: no body, a wrong root, malformed XML, a DOCTYPE, an unknown charset, US-ASCII with high bytes.
  - 13 FB2 charsets, with malformed bytes in Shift_JIS and GB18030.
  - Sniffing: byte order mark and space, `<FictionBook` after 4 KB, UTF-16.
  - FB2 in a zip: upper-case extension, stored, two entries, malformed inside.
  - Kindle headers: a short record, DRM, a negative offset.
  - KEPUB:
    - `koboSpan` only in the ninth chapter;
    - `.HTML` and `.htm` chapters;
    - mimetype not first;
    - directories, which are dropped;
    - two entries of one name, which Kotlin's `ZipOutputStream` refuses (`io`);
    - an unknown compression method;
    - 4,097 entries;
    - tricky spans, comments, CDATA and bad UTF-8.

  All 50 KEPUB and FB2 vectors convert to the same files. Of the 177 vectors that reach format sniffing, all sniff as Kotlin does. Every EPUB vector still matches.
- **Inputs that don't match.**
  - A document in a Java charset with no decoder here (the 51 above) is `invalid_fb2` or `invalid_epub` in Rust, where Kotlin reads it.
  - Two Kotlin failures are not reader failures. A KEPUB with two entries of one name fails in `ZipOutputStream`. A Kindle header cut short before its record offset (78 to 81 bytes), or whose offset is within 14 of `Int.MAX_VALUE`, fails with an index exception. Rust answers both as `Failure::Io` with code `io`. Slice 6 answers them as Kotlin's route does for an unexpected exception: a 500.
- **API for slice 6.**
  - `ebooks::format(path)` gives `Option<Format>` or a `Failure`: `unsupported_kindle_book` or `unsupported_ebook_drm`.
  - `ebooks::convert(original, format, target)` writes the EPUB through a temporary file and a rename, as Kotlin does. `ebooks::converted` gives the bytes.
  - `Format::text_version`, `extension` and `content_type` give the stored text version and the original's download headers. `Failure::code` gives the reader error code.
  - Then `epub::extract(target)` reads the result.
  - `xml::java_decode` and `xml::java_charset` expose the charset layer.

#### Comics (slice 4)

- **Crates.** `wordperch_content::comic` ports `Comic.kt` (`wp-comic-1`). CBZ goes through `wordperch_content::zip`. CB7 is read by sevenz-rust2 0.28 (Apache-2.0, pure Rust, LZMA, LZMA2, BZip2, Deflate, BCJ and Delta) the way Commons Compress 1.27.1's `SevenZFile` reads it. CBR is read by RARLAB's UnRAR through `unrar` 0.5.8 (MIT or Apache-2.0 bindings), only in `wordperch-content-helper`. `deny.toml` clarifies that `unrar_sys` compiles code under the UnRAR licence and admits that licence for that crate alone. The UnRAR licence allows any program to read RAR with it and to ship it, but not to write RAR. ComicInfo.xml goes through `xml::with_document_without_namespaces`, Xerces with namespaces off.
- **Page sizes are ImageIO's.** A page is a picture whose size ImageIO can read, so `comic::size` reads headers as the JDK 17 readers and TwelveMonkeys WebP 3.12 do. It picks the reader in ImageIO's order (TIFF, BMP, WBMP, WebP, GIF, PNG, JPEG) by each one's `canDecode`, including what a short read leaves behind for the next reader, and refuses where `getWidth`/`getHeight` would throw:
  - PNG's IHDR checks, GIF's blocks before the first image, BMP's whole header, palette and colour model (with the ICC check of an embedded profile);
  - WBMP's header, WebP's VP8, VP8L and VP8X headers bit for bit, and an animation's first frame;
  - JPEG's markers as libjpeg-turbo 3.1 reads them under the JDK's source manager, the JDK's ICC chunks, and a tables-only stream followed by the image;
  - TIFF's first IFD with the baseline tag table, including the JDK's bug of skipping 4 bytes for a field of unknown type.
  `formats/images.json` records 1,358 pictures: the 49 corpus files and their damaged or cut copies. Rust matches all of them. A one-off run of 41,850 seeded damaged copies against the JDK agreed on every one.
- **The JDK's libjpeg.** Kotlin's own answer for some JPEGs depends on its JDK. Nix's JDK 17, which the household and Preview servers run, links libjpeg-turbo 3.1. It reads 12-bit and lossless JPEGs and refuses an unknown marker code where a marker should be. Temurin's JDK, in the Docker image, bundles IJG libjpeg 6b, which does the reverse. Rust follows libjpeg-turbo, as the servers being replaced do. So a CBZ with such a page, prepared by the Docker image's Kotlin, gets a different page list from Rust. `FormatVectorsTest` leaves those answers out (`LIBJPEG_DEPENDENT`), so the vectors are the same on both JDKs (checked on Temurin 17.0.21.1). `jpegs_only_libjpeg_turbo_reads_read_as_it_reads_them` keeps Rust's answers for them.
- **Order.** Pages are kept in a `HashMap` and sorted with Kotlin's natural order by `TimSort`, both ported in slice P. The order only depends on them for names whose digit runs aren't ASCII. `hash_map_order` doesn't model a bucket that turns into a tree, which takes 9 names whose hashes collide while the table has 64 buckets or more. `realistic_page_names_never_make_a_hash_map_bucket_a_tree` checks 12 naming schemes up to 2,000 pages and finds at most 8.
- **Drawn pages.** Kotlin drew page *n* by counting every picture whose name looks like a page, while the layout counts only pictures ImageIO can size. So after an unreadable picture, every later page was drawn from the wrong picture. Both servers now draw exactly the picture the layout lists: the last entry with that name whose size can be read. That is `Comic.pageBytes`, tested by `ComicTest.eachPageDrawnIsThePictureItsLayoutSizes`, and `comic::page_bytes` in Rust. `COMIC_PAGES_VERSION` (2) is in the cached page's name (`<page>-<width>-2.jpg`) and its ETag, so no page drawn the old way is served.
  The helper draws a page as Kotlin does: the width cap, the 6,480-pixel height cap, halving and then a bilinear step, on white, JPEG at quality 0.88. A 120-megapixel picture is `comic_page_limit` by its header size. The JPEG bytes are a cache and differ from Java's.
  Where the decoders disagree, the helper still draws every page the layout lists at its size: what the image crate decodes, else a blank page. In the corpus, ImageIO draws nine damaged pictures in part that the image crate can't decode, and those are drawn blank. Nine pictures Kotlin sizes but fails to draw (`invalid_comic`) are drawn by Rust. These are listed in `DRAWN_WHERE_KOTLIN_FAILS`: header-only PNG, TIFF and WebP files, and a broken progressive JPEG. WBMP is decoded by the helper itself.
- **Vectors.** The corpus has 21 synthetic comics: ComicInfo in several encodings and with prefixes, DOCTYPE, bad UTF-8 and writer lists; odd names and duplicates; every picture format; solid, PPMd and other 7z coders; nested, encrypted, RAR 5, damaged and truncated CBRs. With the repository's 3 comics that makes 24 vectors. `every_zip_and_7z_comic_reads_as_kotlin_reads_it` checks text, blocks, metadata, markup, layout and refusals for the 17 CBZ and CB7 vectors in process. The helper's `every_comic_reads_and_draws_as_kotlin_does` checks the layout, metadata, refusals and every page's drawn size for all 24, CBR included. The helper's tests also cover a CBR past its time, past its memory limit, damaged, encrypted (entries or headers), RAR 5, and a 65 MiB page that is refused before it is unpacked.
- **Inputs that don't match.** No vector differs. Besides the libjpeg answers above, these inputs can read differently, and are documented in the modules:
  - **7z.** Commons Compress decodes Deflate64, and sevenz-rust2 doesn't, so such a CB7 is `invalid_comic`. An empty file between unread files of a solid block makes Commons Compress read later files from the wrong place. Rust refuses those files as `invalid_comic`, which is what Commons Compress's CRC check gives when the file has a CRC. Without one, Commons Compress reads the wrong bytes. A damaged header, an LZMA dictionary over 1.5 GiB, or a name with a lone surrogate may fail differently.
  - **RAR.** junrar reads every header before any page, so the helper lists every header first and any damage there is `invalid_comic`. UnRAR and junrar may disagree on what counts as damage. Files split over volumes are `invalid_comic`.
  - **Pictures.** LittleCMS's own checks of an embedded ICC profile aren't modelled, only the JDK's (`ProfileDataVerifier` and the header). A JPEG tables-only stream is checked by an approximation of `JPEGMetadata`. A TIFF with no dimensions but tag 513 is refused.
  If one of these ever needs to match, `wp-comic-2` would let Rust's reading become the new edition, as `wp-pdf-text-2` did. No fixture needs it.
- **API for slice 6.**
  - `comic::kind(path)` sniffs a comic.
  - `comic::read(&helper, path, extract)` gives `ComicBook { kind, pages, info }`. It reads CBZ and CB7 in process and hands CBR to the helper. When `extract` is given, it writes 7z and RAR pages there under `comic::source_name`.
  - `ComicBook` gives `resources()` (for `blocks::reading_blocks`), `metadata()`, `layout_json()` (the stored layout) and `markup_json(href)`.
  - `comic::render(&helper, path, page, width, extracted, output)` draws a page into a file and gives a `DrawnPage`.
  - `ComicError::code` gives Kotlin's error codes.
  - `TEXT_VERSION` and `PAGES_VERSION` name the files.

#### One build: preparing and every route (slice 6)

- **Routes Rust answers.** `POST /books/{id}/prepare`, and for an edition `GET markup`, `GET image`, `GET pages`, `GET pages/{page}`, `GET pages/{page}/words`, with the paired TV's `display/editions/...` twins, `POST content-link` and `GET content`. A note, draft or bookmark on a book with no edition yet now prepares the book in Rust instead of going to Kotlin. Each route refuses in Kotlin's order and sends the private headers once or twice as Kotlin does. Layout and markup replies carry what Ktor's `json()` writes and the stored files leave out: a layout's `comic`, `direction`, `series` and `number`, and a mark's `level`, `note`, `image` and `alt`, as `false` or `null`. The code is in `crates/wordperch-http/src/api/prepare/`.
- **Preparing** (`prepare/mod.rs`, `access.rs`, `format.rs`) ports `prepareForGrant`:
  - the reader's access, a loan's lender and borrower, and `download_denied`;
  - the hour-long verified copy (S12) with its background check every 10 seconds;
  - the reading order (`Kavita::reading_order`, `Series/volumes`);
  - `Kavita::download` to a temporary file, then the 32 MiB limit;
  - a prepared digest's edition reused without reading the file again (EPUB, KEPUB, FB2: `prepared::REUSABLE_TEXT_VERSIONS`);
  - reading through `format::read`, the one interface every format plugs into, detected in Kotlin's order (`Pdf.isPdf`, `Comic.kind`, `Ebooks.format`):
    - `Pdf`, through the helper;
    - `Comic`, a CBZ or CB7 in process and a CBR through the helper, with a 7z or RAR comic's pages unpacked to `pages/<sha>/src`. Only a comic may pass 32 MiB;
    - `Ebook`, a KEPUB or FB2 read through `converted/<sha>.epub`;
    - `Refused`, which holds a Kindle book's refusal until after the size check, as Kotlin's order has it;
    - `Epub`, everything else, refused as Kotlin refuses it;
  - the original kept under `originals/<sha>.epub` with `offline_original`, and the edition, resources, blocks and metadata in one transaction with `NoteCarryOver`'s carry-over and `carryPlaces` (`wordperch_reading::prepared`);
  - the offline copy while Kavita is down, the next book prepared ahead, and eviction within the owner's cap (S13), all in this process alone.
- **Every format.** No book is handed back to Kotlin. A comic's `wp-comic-1` edition is read alike by both servers, so its layout is Kotlin's `layout-1.json` and its pages are `<page>-<width>-2.jpg`, with `comic::PAGES_VERSION` in the tag, as Kotlin now draws them. Its markup has no marks, and it has no words or EPUB pictures. Its original downloads as `.cbz`, `.cb7` or `.cbr` with Kotlin's type.
- **`pdf_pages`.** The front door runs every `pdf_pages` job, a PDF's or a comic's (`prepare/pages.rs`). It runs one lane, claimed with `wordperch_jobs`, and puts back only its own kind at start. It draws each page with progress and a checkpoint, and fails a job with `original_missing` as Kotlin does. A page drawn on demand queues the rest once a day at most (`wants`, `submit_unless_finished`).
- **Kotlin stops preparing.** Two runner switches, both set by the front door while it answers its routes:
  - `originals`: `prepareForGrant` asks `POST /internal/prepare` (`frontdoor/RustPrepare.kt`) and rethrows its answer as Kotlin's own failure. Every Kotlin caller goes through it: a TV's open, a book's next issue, note reviews, the OPDS original, the chapter-summary job, study plans, imports and the X-ray. Kotlin also skips its start-up eviction and never evicts. The switch refuses to start without `WORDPERCH_FRONT_DOOR_URL` (a loopback `http://host:port`) and the internal secret. An unreachable front door is an error, never a reason to prepare in Kotlin.
  - `pdf-pages-runs`: Kotlin neither claims nor puts back `pdf_pages` jobs (`KotlinRunners.elsewhere`), and queues none itself.
- **`POST /internal/prepare`.** It is served on its own loopback listener, which the front door binds before it starts Kotlin and names in `WORDPERCH_FRONT_DOOR_URL`. It never runs on the public port, and the front door still answers `/internal/` there with 404. It needs `X-WordPerch-Internal`, compared in constant time; without it the answer is 404. The body is the grant Kotlin checked: `reader`, `name`, `fence` (Base64), the session or TV verifier (Base64) or neither for a reader found without one, `keyLibraries`, `book` and `next`. The answer is `{"copy": ReadingCopy}`, `{"reader": code}`, `{"library": code}`, or `{"error": …}` for a failure of the server's own. That includes a front door that can't reach the library itself (no key, no client for its address). Kotlin treats any other answer as an error too, and never prepares the book itself.
- **The original.** `content` keeps Kotlin's single-range `PartialContent`: a 206 for one range (several are merged into the one covering them), a 416 for a range outside the file, the whole file when `If-Range` names another tag, and `Accept-Ranges`, `ETag` and `Content-Disposition` as Ktor writes them. A one-time link lives in the process that issued it (S11). A ticket the front door doesn't know goes to Kotlin, which refuses it as before. A KEPUB, FB2 or comic downloads as it came, with its own type and extension.
- **What stays in Kotlin, and why.** Routes reached with an API key (`Authorization` or a `wpk_` cookie) go to Kotlin, as in M4 and M5. Kotlin prepares nothing for them, and asks `/internal/prepare`. So a client using a key can't read `-2` pages, which Kotlin refuses with `edition_requires_prepare`. It reads a comic's pages from the same files, which either server may have drawn: the same picture at the same size. A `wp-pdf-text-1` edition's markup, images, layout, pages and words answer `edition_requires_prepare` in Rust, as Kotlin answers for `-2`, so the reader prepares again and opens the front door's edition. Display opening, next issue, note reviews, OPDS, study and the metadata job stay in Kotlin (M7, M8) and prepare through `/internal/prepare`.
- **Rollback duties.**
  - Rust writes every `-2` checkpoint, from a reader or a TV, through to the `-1` edition of the same file while one exists (`prepared::write_through`, mapped with `EditionMap.place`, revision raised). `crates/wordperch-reading/tests/prepared.rs` covers it, and that nothing is written for another file or a format other than `-2`.
  - Drawn pages carry the text version in their names and ETags (`"<sha>-<page>-<width>-2"`), so Kotlin's `-1` page is never served for `-2`, nor the other way round.
  - Rust's own edition choices mirror Kotlin's guard (notes, bookmarks, summaries, Inbox, offline copy): an edition whose pages Rust reads comes before a `-1` one.
  - `PdfRollbackTest` adds a book the Rust server prepared first. With no `-1` edition to write through to, the rolled-back build makes its own `-1` edition, newer by row, and carries the note and place onto it on the same words. The `-2` rows and files are left untouched.
- **Comparison masks.**
  - The `-2` reading differs from Kotlin's `-1` only where pdfium differs from PDFBox. The comparison (`compare::pdf_text`) masks exactly that, and only in the scenarios named `a PDF…`: `textVersion` and `reading_edition.text_version` for the two PDF versions, a drawn page's bytes and its ETag's version suffix, and the `x`, `y`, `w` and `h` of word boxes.
  - A comic's drawn page is the same picture at the same size, but Java's JPEG writer and the helper's give different bytes. `compare::comic_page` masks only those bytes, in the scenarios named `a comic…`.

  Text, offsets, page sizes, statuses and every other header are compared.
- **Conformance.** `suite/prepare.rs` runs late, as it leaves the book with an edition of each format. The stand-in's `POST /stand-in/download` switches what the book downloads as. A server keeps the file it verified for an hour and checks it in the background, so each scenario first opens the book, unrecorded, until the server reads the new file. The scenarios cover:
  - refusals: no sign-in, a cross-site origin, an unknown book;
  - Kavita's 404 and 403, an empty answer, an EPUB over 32 MiB, and a damaged CBR;
  - a text PDF prepared first by a TV's open (a Kotlin route, so through `/internal/prepare`), then by the reader on the same edition, which is `-2` behind the front door;
  - its layout, pages with tags and 304s, words and markup, for the reader and the TV, with each refusal, and its `pdf_pages` job drawn to the end;
  - the original by one-time link and by session, with ranges, `If-Range` and a 416;
  - KEPUB, FB2 and FB2 in a zip, each its own edition read through its EPUB, and both Kindle refusals;
  - the repository's CBZ, CB7 and CBR, each with its layout, drawn pages with tags and a 304, empty words and marks, refusals, and its original;
  - a prepared EPUB reused, with its markup refusals;
  - the offline copy while the library is down.

- **Limits.**
  - The conformance suite can't make eviction run: the smallest cap the owner can set is 1 GB. `originals_are_evicted_least_recently_read_first` covers the rows, the start-up reconcile and the race with a read, and the front door runs it after each preparation and at start.
  - Where the front door can't reach the library itself (no key file, no client for the library's address), it prepares nothing, and nor does Kotlin. Before this build, Kotlin prepared such a book. Every other library route of the front door hands such a request to Kotlin, as before.
  - Kotlin's `pdf_pages` jobs, PDF or comic, are queued and run only by the front door. A job Kotlin queued before the switch is run by the front door.

- **Results.**

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 103 of 103 scenarios, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 2,675 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences. Repeated: the same |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 2,675 exchanges, 0 differences; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | The front door prepares a PDF (`-2`) and a CBR, and answers their layout, pages, words, markup, the original and a one-time link |
  | Kotlin prepares nothing with `originals` set | `FrontDoorTest`: the session or TV verifier goes to the front door and no edition or original is written; an unknown answer and an unreachable front door fail without preparing |
  | Rollback | `PdfRollbackTest` passes, including a book the front door prepared first |
  | `tools/dev/rust-gate` and `rust-gate conformance` (release builds, which now build the content helper too) | Pass; 2,675 exchanges, 0 differences |

### Background services (M7)

#### Jobs and backups (slice 2)

- **Routes Rust answers.** `GET /admin/jobs`, `POST /admin/jobs/backup`, `POST /admin/jobs/{id}/{action}`, `GET /jobs` and the paired TV's `GET /display/jobs` (`crates/wordperch-http/src/api/jobs.rs`). Each refuses in Kotlin's order, before the reply is private: the owner's session (with a trusted `Origin` for a POST), then `job_action_unknown` (404) for an action other than `pause`, `resume`, `cancel`, `up` and `down`, then `job_action_unavailable` (409). A reader's list needs a served library (`reader_unavailable`), as Kotlin's does.
- **`wordperch-jobs` for later lanes.** Push, automations and the other loops use the same pieces:
  - the queue's statements, narrowed to the kind a process runs (`Share`): `claim`, `report`, `finish`, `release`, `recover`, `waiting`, with `submit`, `submit_unless_finished`, `wants` and `open_state`;
  - `view::list` and `view::for_reader`, Kotlin's `ServerJob` with its actions, advice and estimate;
  - `control::control` (`Action`, `Controlled`) and `control::prune`;
  - `kinds`, the table of the kinds Kotlin registers, with their lanes, whether they pause, and their advice. `Registered` says which exist now: `backup` always, `pdf_pages` once Kotlin serves a library, and `catalog_sync` too unless its syncs are off. A new kind goes in that table, with the same advice texts as Kotlin's.
- **What a job offers depends on Kotlin's kinds.** Kotlin registers its catalogue and pages kinds only while it serves a library, and without one a running `pdf_pages` job can't pause and a failure gets the shared advice. Rust asks Kotlin whether it serves a library, as its other library routes do, and hands the request to Kotlin when it can't ask.
- **A control changes only the row.** Pausing or cancelling a running job clears its run token. The run, in either process, sees that at its next report and stops. Rust's runner stops between a backup's steps, as Kotlin's does. Kotlin's queue notices a control made in Rust within its 5-second poll.
- **Backups.** The front door runs every `backup` job (`wordperch_jobs::backup`), one at a time, as Kotlin's single lane does. Kotlin's `backup-runs` switch, set by the front door while it answers its routes, makes Kotlin neither claim nor put back a `backup` job (`KotlinRunners.elsewhere`), though it still queues, lists and controls them. The backup is Kotlin's `create-with-originals` folder, written by `wordperch_store::snapshot`:
  - the backup directory (`WORDPERCH_BACKUP_DIR`, else `backups` in the state folder), made owner-only, with abandoned `.wordperch-snapshot-*` staging folders removed first;
  - a new `wordperch-yyyyMMdd-HHmmss` folder in UTC, with `-2`, `-3` and so on when taken;
  - SQLite's online backup, then each original the editions name (`originals/<sha>.epub`, up to 512 MiB, checked by digest), each a progress step;
  - the integrity and foreign-key checks, the schema version and the manifest, written byte for byte as kotlinx writes it, then one rename into place and a verification.

  A failure is recorded with Kotlin's reasons: `backup_write_failed` for a file error, `backup_check_failed` for a refused check, and `unexpected_error` for a database error. `tests/fixtures/store/backup-manifest-*.json` hold the manifests; `BackupRecoveryTest` checks Kotlin writes them, and the store's tests check Rust does.
- **Pruning.** Both processes delete finished jobs after a week and failures after a month, at start and hourly. The delete is the same, so running it twice is harmless.
- **What stays in Kotlin.** The `backup` commands moved to Rust in M10 ([slice S2a](#the-admin-and-backup-commands-slice-s2a)). The whole-queue `jobs` switch is unused: each kind moves with its own switch.
- **Comparison mask.** The list an owner's request replies with is read while the runner wakes, in either process, so a new or resumed backup may still wait or already run. `compare::open_backup` masks only a `queued` or `running` backup's state, progress, estimate, actions and start, and only in the scenarios named `a backup…`.
- **Conformance.** `serve.py` seeds jobs titled `Seeded: …`: a failure of each kind, one two days old of a kind no server runs, and three waiting jobs of that kind. The other scenarios' waits pass them by. `suite/jobs.rs` covers:
  - refusals for nobody, a reader, a cross-site owner, an unknown action and an unavailable one, and the reader and TV routes signed out;
  - each kind's advice, reordering, pausing, resuming a paused job and a failure, and cancelling;
  - a reader's own jobs and the server's, without names or actions, and the same on their paired TV;
  - a backup the owner starts and a failed one resumed, each run to the end.

  Finished jobs list by when they ended, then by when they were made. So the scenarios end their jobs in a new second, newest first, and they run before `prepare`, whose pages jobs end in whichever second each server draws them; that way both servers list them alike.
- **Limits.**
  - Kotlin and Rust both fail a backup when an original is over 512 MiB. Comics can be larger.
  - An estimate needs two seconds of progress, so the conformance suite can't see one. `wordperch-jobs`' tests cover it with the rest of `JobsTest`.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 107 of 107 scenarios, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 2,721 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 2,721 exchanges, 0 differences; fresh pair 0 differences |
  | `database_backup.py` with `WORDPERCH_TEST_SERVER=rust` | A backup the owner starts, and one queued while the Kotlin child is stopped (`SIGSTOP`), each verify and restore with Kotlin's `backup verify` and `backup restore`, and every table restore keeps equals the live one |
  | Kotlin runs no backup with `backup-runs` set | `FrontDoorTest`: a queued backup stays queued, and one running in the front door isn't put back at start |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### Database routes (slice 1)

The routes that only read and write rows answer in Rust. The storage code is in `crates/wordperch-study` (study notes and jobs, metadata batches, jobs and schedules, an edition's fields and their bundles, curator and local-model grants) and `wordperch_accounts::reading_apps`; the routes are in `wordperch-http`'s `api/study.rs`, `api/metadata.rs` and `api/reading_apps.rs`.

- **Routes.**
  - Reading-app passwords: `GET`, `POST /me/reading-apps`, `DELETE /me/reading-apps/{id}`.
  - Study: `GET`, `POST …/study-notes`, `GET …/study-notes/{note}/history`, `POST …/revisions`, `GET …/markdown`; `GET …/study-jobs` (the latest), `GET`, `DELETE …/study-jobs/{job}`; `GET /admin/intelligence`, `GET /admin/local-provider/grants?model=`, `PUT /admin/local-provider/grants/{reader}`.
  - Metadata: `GET /metadata/batches`, `…/batches/{id}`, `GET /metadata/jobs/{id}`, `POST …/jobs/{id}/cancel|retry`, `GET /metadata/schedules`, `GET`, `PATCH`, `DELETE /metadata/schedules/{id}`, `POST /metadata/exports`, `POST /metadata/imports`; `GET`, `PATCH /editions/{edition}/enrichments[/{field…}]`; `GET /admin/metadata/jobs`, `POST /admin/metadata/jobs/{id}/cancel|retry`, `GET /admin/curator-grants`, `PUT /admin/curator-grants/{reader}`.
- **The expiry sweep.** The front door runs the study and metadata half of Kotlin's sweep (expired study jobs deleted, stopped runs failed or blocked) once Kotlin is ready and every minute after. Kotlin's sweep keeps running; every step is a conditional update or delete, so running both is harmless.
- **What stays in Kotlin, and why.**
  - Starting AI work: `POST …/study-prompt`, `POST …/study-jobs`, and creating a metadata batch or schedule, which need the model registry (M8). M10 slice S5g answers the last two without a provider.
  - With a local model configured (`WORDPERCH_LOCAL_OLLAMA_MODEL`), `GET /admin/intelligence` and the grant routes, which ask the model (M8). Without one, Rust gives Kotlin's answers: no models, `provider_not_found`, `local_provider_unavailable`.
  - Until M10 slice S5i, a schedule whose zone, stored or new, is a region (`Europe/Paris`): Rust had no time-zone database, so it handed the request on before writing. Offsets and fixed zones (`UTC`, `GMT+2`, `+01:00`) answer in Rust, with Java's `ZonedDateTime.toString` for `nextRunLocal`.
  - A bundle laid out in a way only `ZipInputStream` should judge (a data descriptor, encryption, another compression method, a bad checksum, sizes that don't add up), and a manifest `serde` refuses, before anything is written.
  - As before, anything reached with an API key, and a JSON body that isn't UTF-8 or doesn't parse, which Kotlin refuses with 400 and the route's code.
- **Contract.** Kotlin's undeclared replies are now declared: `latestStudyJob` 422; `saveStudyNote` 400, 413, 415, 422; `listProviderGrants` 404; `readingAppCreate` 400, 413, 415; `updateMetadataSchedule` 403, 422; `deleteMetadataSchedule` and `cancelMetadataJob` 403; `exportMetadataBundle` 404, 422; `getAdminMetadataJobs` and `getAdminCuratorGrants` 403; 401 on every reader metadata route. `PUT /admin/curator-grants/{reader}` answers the one changed grant, not a list, so the generated Dart `putAdminCuratorGrantsId` now returns a `CuratorGrant` (nothing called it).
- **Conformance.** `tests/integration/serve.py` seeds study jobs, notes and reading-app passwords (`study_rows`), and metadata batches, jobs, schedules (one in a region's zone), a local-model grant and an edition's fields (`metadata_rows`). Ten scenarios in `suite/study.rs` and `suite/metadata.rs` cover each route's success, every error code, permissions (Intelligence, Metadata, Upload), owner, reader and no session, and untrusted origins.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 117 of 117 scenarios, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 2,964 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 2,964 exchanges, 0 differences; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | The front door answers metadata batches, jobs and schedules, reading-app passwords, study notes and jobs, an edition's fields, an export, the owner's metadata jobs, curators and Intelligence page |
  | `tools/dev/rust-gate`, `fixture-parity`, `ContractCoverage`, `flutter-review check` | Pass |

#### OPDS for reading apps (slice 3)

- **Routes Rust answers.** Every route under `{base}/opds` (`opds/Opds.kt`): the redirect from `/opds`, the root feed, `reading`, `recent`, `series`, `series/{id}`, `authors`, `authors/{id}`, `search.xml`, `search`, `books/{id}/cover` and `books/{id}/file`. The feeds are written by `crates/wordperch-opds` as the JDK's `XMLStreamWriter` writes them, byte for byte; the routes are in `crates/wordperch-http/src/api/opds.rs`. A path Kotlin's routing wouldn't match (a trailing slash, another method) goes to Kotlin, which answers 404.
- **The `Authorization` exception.** Everywhere else a request with `Authorization` goes to Kotlin, because Kotlin's API-key check runs on every path. That check reads only `Bearer` values, so under `/opds` Rust takes a request with no `Authorization` header or exactly one `Basic` header (any case, visible ASCII). It reads the password as `ReadingApps.basic` does (at most 300 characters, Java's Base64 decoder, strict UTF-8, login and password trimmed and lower-cased, both in WordPerch's form) and checks it as `ReadingApps.authenticate` does, in one transaction: an unrevoked login whose reader is active in this library, the password's SHA-256 compared in constant time, the same work for an unknown login, and `last_used_at` written at most once a minute. Any other `Authorization`, a `Bearer` one included, still goes to Kotlin.
- **Rate limit.** The `reading-apps` bucket (600 a minute for the installation) moved with the routes: every route spends from it before anything else, a refused sign-in and the redirect included, and the 429 is Kotlin's.
- **Readers and cursors.** An app's reader is found without a session (`grantForSchedule`), and checked still current by their key fence alone, as Kotlin's `appGrant` is. Shelf cursors are sealed with the `app` marker in their context, so an app's cursor never opens a reader's screen or the other way round; a cursor longer than 200 characters starts the shelf again.
- **What still goes to Kotlin.** A reader whose first catalogue sync hasn't finished is listed live from Kavita, so their shelves, series, writers and searches go to Kotlin, as `browse.rs` hands over a reader's own screens; so does a `live.` cursor. A book the reader borrowed goes to Kotlin. A query Ktor wouldn't decode (a bad escape, bytes that aren't UTF-8) goes to Kotlin. A request handed over this way also spends from Kotlin's own bucket.
- **Downloads.** `books/{id}/file` prepares the book as the reader's own screens do (`prepare::prepare`, with the next book), sends the kept original whole with `application/epub+zip`, a file name from `Opds.fileName` and `ETag` from its digest, and notes the download against the password. As in Kotlin, a PDF, KEPUB or comic is named and typed as an EPUB here. A cover is Kavita's, as the reader's own, and never goes on the sign-in wall.
- **Vectors.** `OpdsVectorsTest` writes `tests/fixtures/opds/vectors.json` with `-Pwordperch.test.writeOpdsVectors=true` and checks it otherwise: seven feeds (an empty one, the root, a page with a `next` link, markup in every field, control characters, Unicode, empty strings), the OpenSearch document, path segments, download names, series numbers, Basic headers, and every route served by a synthetic library with IDs, cursors and times masked. They hold nothing that depends on the JDK's patch release. `crates/wordperch-opds/tests/vectors.rs` renders every feed and checks every rule against them, and `api::opds` checks the download names' `Content-Disposition`. `tools/verify fixture-parity` runs both.
- **Residuals.** Search shows only `SearchResults.books`, so Rust doesn't work out the series, writers, spelling or people Kotlin computes beside them: Kotlin's people search may ask Kavita about a started book the catalogue doesn't list, which Rust never does. Kotlin's `peopleNamed` swallows every failure, so no reply differs.
- **Conformance.** `suite/opds.rs` makes reading-app passwords for the Archive reader and the first reader, then covers the redirect, refusals (none, a wrong password, an unknown login, a Basic header that isn't WordPerch's), the scheme in any case with the password in capitals and without Base64 padding, the root and OpenSearch, `recent` page by page through its own `next` links, a cursor that doesn't open and one too long, `reading`, series and writers with one of each and ones that aren't there, searches (accents, markup, blanks, too long), covers Kavita has and lacks, the first reader's download and its log, and a revoked password. A late scenario runs the bucket out. The client compares a feed element by element, with its times and sealed cursors masked, and masks reading-app logins. The first reader's list of passwords is read unrecorded, because `study` makes and revokes theirs in one second and the list then orders them by random ID; the download's row is compared with the database.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `OpdsVectorsTest` on the workstation (Nix JDK 17.0.20) and on venus (Temurin 17.0.21) | Pass |
  | Kotlin alone (`--server kotlin --oidc`) | 121 of 121 scenarios, 3,010 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,010 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,010 exchanges, 0 differences; fresh pair 0 differences |
  | `tools/dev/rust-gate`, `rust-gate conformance`, `fixture-parity` | Pass; 3,010 exchanges, 0 differences |

#### Push (slice 4)

- **Routes Rust answers.** `GET /me/push/config`, `PUT` and `DELETE /me/push/devices/{id}` and `POST /me/push/devices/{id}/test` (`crates/wordperch-http/src/api/push.rs`), in Kotlin's order: a trusted `Origin` for a change, the body (`invalid_push_device`, 4,000 bytes), the reader's session, the device's id and form, then the endpoint's check (`invalid_push_endpoint`, before the session's account is asked) and the save. `too_many_push_devices` (429) after 20, `push_device_not_found` (404), `push_relay_off` (503). A request with an API key goes to Kotlin, as in M4.
- **The push round.** The front door runs it at start and every minute (`WORDPERCH_PUSH_ROUND_SECONDS`, 1 to 60, for tests; Kotlin reads the same variable), only while a library is served. For each reader with a device it builds the Inbox as `GET /me/inbox` does, and tells each device what is new since its last message, as Kotlin's `PushDevices.due` does: quiet hours, the reader's `notify.*` choices, the count message or the one item, the reading window. Answers are Kotlin's: 2xx sent; 404 or 410 ends the subscription; 400, 403 and 413 are refusals tried again; after 20 failures in a row, 60 days unused or the end of its sign-in, the device is removed. Kotlin's `push` switch is set by the front door whenever it answers its own routes, so Kotlin starts no round (S15). With `WORDPERCH_RUST_ROUTES=off`, Kotlin keeps the round and the routes.
- **Web Push** (`wordperch-crypto::webpush`, `wordperch-notify::sender`). RFC 8291 `aes128gcm` and RFC 8292 VAPID, written on ring, `hmac`, `sha2` and `aes-gcm`: no `web-push` or `ece` crate, which bring OpenSSL. The headers, `TTL`, `Urgency` and `Topic` are Kotlin's. `tests/fixtures/crypto/webpush.json` holds messages encrypted with fixed keys and salts; `CryptoVectorsTest` checks Kotlin writes them byte for byte, and Rust's tests check it does too, then opens them.
- **The relay** stayed Kotlin until M10 ([slice S2c](#the-relay-slice-s2c)). The front door is only its client: `POST {relay}v1/wake` with `{"token","collapse"}` and the shared secret, as Kotlin sends it.
- **The VAPID key** (S18). The first round or route that needs it reads `push.vapid.private` and `push.vapid.public` and, when either is missing, makes both and writes them in one transaction, so two processes can never store halves of different pairs. A pair Kotlin made is used unchanged.
- **One address guard** (`wordperch-notify::guard`) for push endpoints and, in slice 5, webhooks. It resolves the name once, checks every address by Kotlin's rules (never this machine, link-local or multicast; the home network only with `WORDPERCH_PUSH_ALLOW_PRIVATE` or `WORDPERCH_AUTOMATION_ALLOW_PRIVATE`), and connects to exactly those addresses. Kotlin resolves again to connect, so a name that changes in between could reach an address its check refused; Rust closes that gap. The refusals and codes are the same. Redirects are never followed.
- **Differences left.** A device's `last_error` after a network failure is reqwest's message, not Java's. It is never shown in an answer. Kotlin's requests carry Java's default `User-Agent` and Rust's none; neither server sets one.
- **Conformance.** `serve.py` starts local stand-in receivers (`tests/integration/receivers.py`): a push service on the machine's network address, since Kotlin refuses loopback endpoints, and a relay on loopback. They record each request and answer what a scenario asks. `suite/push.rs` covers registration and every refusal, the 20-device limit, a test alert opened with the device's key and its VAPID signature checked, each kind of failure from the service and the relay, and a round that delivers, ends a subscription, retries a refusal and wakes a relay device. The VAPID key is made before the servers are copied, so both share it. Masks: the salt, sender key and signature are checked and then left out, and `Topic` is recorded as present.
- **No duplicate sends.** `tests/integration/notify_frozen.py` stops the Kotlin child with `SIGSTOP`, adds an Inbox item, and checks the front door sends it to a Web Push device and a relay device exactly once.

#### Automations (slice 5)

- **Routes Rust answers** (`crates/wordperch-http/src/api/automations.rs`): adding an automation (`POST /me/automations`), changing (`PATCH`) and deleting one, its receipts (`GET …/deliveries`), its test (`POST …/test`) and putting failed sends back (`POST …/retry`). Each refuses in Kotlin's order, and its refusals are private exactly where Kotlin's are: the trusted `Origin`, the served library (`reader_unavailable`), the reader's cookie (`sign_in_required`), the body (`invalid_automation`, 4,000 or 1,000 bytes), then the automation (`automation_not_found`, also for an ID over 64 characters), `automation_limit` (429) after 20, `automation_target_unavailable` (409) for Markdown when the owner set no folder. The statements are Kotlin's (`wordperch-notify::automations`), so either process reads what the other wrote. A webhook's `whsec_` secret and a Readwise token are sealed with the installation key under Kotlin's associated data.
- **What stays with Kotlin until M9: plugin hooks.** The list (`GET /me/automations`) offers each running plugin's hooks, so it stays Kotlin's, as do adding, changing or testing a hook automation, and delivering to one. Rust hands those requests to Kotlin after reading only what it must to know the target. With `WORDPERCH_RUST_PLUGINS=on` the front door answers all of them (see [Hooks in the automations](#hooks-in-the-automations-slice-7c)).
- **The delivery round.** The front door runs it every two seconds while a library is served: the next waiting event of each automation, oldest first, at most 20 a round, as `AutomationService.round` does. The event is built as Kotlin builds it: the book as the reader may see it now (`automationBook`, through their Kavita account), their note as it is now, nothing from a book they keep private. Outcomes, retries with Kotlin's backoff (30 seconds doubling to six hours, a quarter more at random, `Retry-After` up to a day), giving up after 10 tries and pruning to 100 receipts are Kotlin's, word for word in what the reader sees.
- **Kotlin's `automation-sends` switch** (S16), set by the front door whenever it answers its own routes, makes Kotlin's round take only deliveries to plugin hooks (`AutomationService.hooksOnly`), and the front door's round takes all the others. Each automation's queue is sent by exactly one process. `AutomationsTest.withAutomationSendsOffOnlyHooksAreSentHere` shows Kotlin sends nothing else with the switch set; `tests/integration/notify_frozen.py` shows the front door sends a webhook event exactly once with the Kotlin child stopped. The whole-round `automations` switch stays unused until M9.
- **Targets** (`wordperch-notify::targets`):
  - a signed webhook: the address checked again before every send by the shared guard (never this machine, link-local or multicast; the home network only with `WORDPERCH_AUTOMATION_ALLOW_PRIVATE`), resolved once and connected to exactly the checked addresses; Kotlin's headers and its HMAC-SHA256 over `<timestamp>.<body>`; the event as Kotlin's `eventJson` writes it;
  - Readwise's highlights API, at `WORDPERCH_AUTOMATION_READWISE_URL` for tests (Kotlin reads it too; Readwise's own address otherwise);
  - a Markdown file per book under `WORDPERCH_AUTOMATION_EXPORT_DIR`, written byte for byte as Kotlin writes it: the file name, its YAML, the notes in reading order, an owner-only temporary file renamed into place.
- **Differences left.** Only the transport's own headers can differ: Java's HTTP client may offer HTTP/2 on a plain `http://` address (`Upgrade: h2c`), and reqwest sends HTTP/1.1. The receiver gets the same method, path, body and every header WordPerch sets; Kotlin sets no `User-Agent` for Readwise, so Java's default goes with Kotlin's requests and none with Rust's (the conformance suite doesn't record it). A webhook whose name doesn't resolve is refused as Kotlin refuses it; Rust then connects only to the addresses it checked (see the push guard).
- **Conformance.** `serve.py` gives each server its own export folder (`exports` in the descriptor) and points Readwise at the stand-in. `suite/automations.rs` covers every refusal, the limit, changes, each target's test with the stand-in's answers (refused, to retry, an address inside this machine), and a round that sends a note and a highlight to all three targets, a refused webhook send and its retry. What a stand-in received and each export folder's files are recorded and compared. Masks: a webhook's signature and timestamp are checked against the secret and the time and recorded as whether they hold; the secret in the reply is masked as `secret`; a Markdown file's `updated:` line is written `updated: <time>`.
- **Results** (push and automations, rebased on the OPDS slice).

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 126 of 126 scenarios, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,277 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,277 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | `notify_frozen.py`, Kotlin child stopped with `SIGSTOP` | One Web Push and one relay send of the Inbox item, one webhook send of the event, none repeated |
  | Kotlin sends nothing with `push` or `automation-sends` set | `FrontDoorTest.withPushOffNoRoundRuns`, `AutomationsTest.withAutomationSendsOffOnlyHooksAreSentHere` |
  | `CryptoVectorsTest` in check mode (Web Push vectors), locally and on venus | Pass |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

### Intelligence (M8)

M8 moves AI tasks, threads, readers' AI accounts, study operations, the agent runtime and `/mcp` together (see the [shared-state audit](rust-server-shared-state.md#intelligence-m8)). Slices that run a model land dark behind the front door's `WORDPERCH_RUST_INTELLIGENCE` until the last one turns it on. Local Ollama is not ported.

#### Vectors, stand-ins and plumbing (slice 0)

No route moves in slice 0. It gives the later slices what they compare against and test with.

- **Kotlin's `intelligence-runs` switch** (`WORDPERCH_KOTLIN_OFF`). When it is set, Kotlin starts no model or agent run: a strict question is refused with the account's reason (`openrouter_unavailable`, `claude_unavailable`, `codex_unavailable`, `local_provider_unavailable`, otherwise `provider_unavailable`), other questions, words and study pages fall back to the book, no agent runtime is built and the start-up task sweep doesn't run. The front door doesn't set it yet; the slice that turns Intelligence on does. `FrontDoorTest.withIntelligenceRunsOffNoModelRunStarts` and `…NoAgentRuntimeIsBuilt` prove it.
- **OpenRouter addresses for tests.** `WORDPERCH_OPENROUTER_BASE` (the API) and `WORDPERCH_OPENROUTER_MODELS_URL` (the public model list) point both servers at a stand-in. Each must be `https`, or `http` to this machine (`127.0.0.1`, `localhost`, `[::1]`). Kotlin reads them in `Main.kt` and `OpenRouterModels.address`; Rust's reader is `wordperch_intelligence::openrouter::Addresses::read(&var)`, which also refuses user info, a query or a fragment in the API address. `serve.py` points both at `tests/integration/router.py` (`receivers.openrouter` in the descriptor), which serves `/models` from `tests/fixtures/intelligence/openrouter-models.json`, `/key`, `/models/user` and `/models/{id}/endpoints` for the synthetic keys, 401 for any other key and 404 for anything else.
- **Vectors** (`tests/fixtures/intelligence/`, `tests/fixtures/crypto/agents.json`). Every test checks the file byte for byte and rewrites it only with `-Pwordperch.test.writeIntelligenceVectors`. `IntelligenceVectors.render` writes one key per line, and one compact element per line for arrays.

  | Test | File | What it holds |
  | --- | --- | --- |
  | `McpVectorsTest` | `mcp.json` | The tool lists for a reader's token, one that may change things and a chat turn's token, the instructions, protocol versions and every refusal's `explain`; then 93 requests to `/mcp` as sent (headers, body) and answered (status, headers, body) |
  | `CatalogVectorsTest` | `catalog.json` | OpenRouter's model list as parsed, broken bodies, and the account lines Settings shows with the catalogue on and off |
  | `TaskStreamVectorsTest` | `stream.json` | Every task-stream frame, status and part as one NDJSON line, defaults left out |
  | `SandboxVectorsTest` | `sandbox.json` | The engine's container-create bodies for 14 runs on Podman and Docker, and the gate's verdict on each and on 30 weakened bodies |
  | `CryptoVectorsTest` | `crypto/agents.json` | Volume names for 2 keys, 7 providers and 6 readers, refusals included, and study seals under a fixed key |

  Masks in `mcp.json`: tokens are written `<reader token>`, `<changes token>`, `<turn token>` and `<session>`, the server's version `<version>`, and a body over 2,048 bytes as its pattern.
- **Contract.** The study operations' status and cancel `intelligence_conflict` (409) and 403, which Kotlin already answers, are declared (the Debrief's 422 came with slice 1).
- **Rust tests are sealed.** nextest runs every test through `tools/dev/sealed-test`: a new home (mode 700) with its own XDG folders, `WORDPERCH_TEST=1`, no provider keys or tokens (`*_API_KEY`, `*_AUTH_TOKEN`, `*_OAUTH_TOKEN`, `*_ACCESS_TOKEN` and the named ones), removed afterwards. `wordperch_testkit::seal::problems()` lists what isn't sealed; a test that reaches for an account calls it first.
- **Stand-ins** (`wordperch-testkit`):
  - `engine::FakeEngine::start(Kind::Podman | Kind::Docker, dir)` serves the engine API on a Unix socket (`dir/podman/podman.sock` or `dir/docker.sock`) and runs nothing. `image(reference, labels)` adds an image; `script(image, Transcript)` sets what attaching to a container of that image replays (stdout and stderr frames, then the exit code); `requests()` and `created()` return what it was asked and the create bodies. `Transcript::from_json` reads `tests/fixtures/intelligence/engine/*.json`.
  - `mcp::Agent::connect(url, token)` is an MCP client (rmcp) for `/mcp`: `server()`, `tools()`, `call(name, arguments)`, `close()`.
- **Conformance helpers** (`crates/wordperch-conformance/src/client/live.rs`):
  - `Client::stream(who, target, lines, seconds, until)` reads an NDJSON stream until `until` accepts a line, then hangs up, and records `{"lines": […]}` without pings (`PING`);
  - `Client::websocket(who, target, origin, send, frames, seconds)` sends `Frame::Text`, `Binary` or `Close` and records `{"frames": […]}` (binary as its length and SHA-256, a close as its code and reason), or the HTTP refusal;
  - `Client::mcp(token, message, headers)` posts one JSON-RPC message to `/mcp`.

  Mask: `serverInfo.version` is compared as `<version>`. `serve.py`'s `ai_rows` seeds finished AI work for the prepared reader (two conversations, three tasks, a usage receipt, a revoked agent token, ids `5eed7000-…`). `suite/intelligence.rs` reads them through all three helpers.
- **Workspace.** bollard 0.22 (Apache-2.0) in `wordperch-agents`, rmcp 3.16 (Apache-2.0) in `wordperch-mcp` and the testkit, axum's `ws` feature in `wordperch-http`, tungstenite 0.29 (MIT or Apache-2.0) in the conformance suite. Each is used without default features, and `cargo deny` passes. The testkit is left out of `workspace-hack` (`.config/hakari.toml`), so rmcp's client is built only for tests and never with the server's crates.
- **Go helpers.** `nix build .#wordperch-agent-helpers` builds the egress proxy, volume helper, Claude's launcher, OpenCode's relay and WordPerch's tools (`tools/dev/opencode`) statically for `linux/amd64` and `linux/arm64`, and the server package links them in at `libexec/wordperch/agent/<program>-linux-<arch>`.

- **Results** (rebased on slices 1 and 4).

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 134 of 134 scenarios, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,454 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,454 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | The vector tests in check mode, `FrontDoorTest`, `OpenRouterModelsTest`, `AiTaskTest`, `IntelligenceAccessTest`, `AgentMcpTest`, locally and on venus | Pass |
  | `tools/dev/rust-gate`, `fixture-parity`, `nix build .#wordperch-agent-helpers` | Pass |

#### The reader's no-model Intelligence (slice 1)

- **Routes Rust answers** (`crates/wordperch-http/src/api/assistant.rs`), live as they land, in Kotlin's order and with their refusals private exactly where Kotlin's are:
  - `GET /books/{id}/xray` and `GET /display/books/{id}/xray`: X-Ray's index of the page, the chapter or the book so far, with `behind` when the reader's saved place is ahead of what they've read. Not `xray/person`, which asks a model.
  - `GET /books/{id}/debrief?chapter=` and its TV twin: the chapter's moments (`invalid_xray` for a chapter that isn't a number, before the reply is private, or isn't 1 to 2,000, after).
  - `GET /books/{id}/recap-scopes` and its TV twin: the reader's chapter, their latest sitting and the people named so far, private from the start.
  - `GET /notes/search?q=`: the reader's saved study notes FTS5 ranks first, at most 25, only those inside what they've read (`invalid_assistant_turn` past 200 characters).
  - `POST /assistant/turns`: the assistant's rule-based turns, after the Intelligence permission and a trusted `Origin` (16,384 bytes): a choice between editions and its answer by number, ID or label, cancelling it, a reading pace, a lookup in what the reader may read (and a chapter opened for this turn only), and a reply kept for an operation sent again. A turn naming an edition runs as `withEdition` does, any other on the reader's account.
  - `DELETE /me/ask-history`: Rust asks Kotlin to drop the reader's study memory (hook `study` with the reader and no book), then deletes their finished model runs, voice bookmark turns and questions in one transaction.
- **The rules** (`wordperch_domain::intelligence`): the reader's scope (`askScope`, its paragraphs and notes), the name index (`NameIndex`'s patterns hand-ported over UTF-16 with Java's `\b`, `$`, `(?i)` and greedy backtracking), X-Ray, debriefs, recap scopes and chapter titles, and the turns' patterns (`paceRegex`, `chapterRegex`, `ordinalRegex`, Kotlin's `ignoreCase` with `ı`, `İ`, `ſ` and the Kelvin sign). `wordperch_intelligence::assistant` reads and writes the rows statement for statement; a kept reply is stored as kotlinx's default `Json` writes it (no defaults), so either process replays what the other kept.
- **What stays in Kotlin.** Every route that runs a model, `xray/person` included. While a local model is configured (`WORDPERCH_LOCAL_OLLAMA_MODEL`), these routes stay too, with the rest of Intelligence. Where Kotlin answers with its own exception, the request goes to it: a block outside its section's text, a stored reply or choice it couldn't read, a lookup past a section's end, and a search whose words FTS5 reads as its own syntax (`or`, `and`, `not`, which Kotlin answers with a 500). So does a body Kotlin's JSON reader refuses, a query Ktor would read its own way, digits of another script, a borrowed book and an API key, as elsewhere.
- **Shared state.** Only clearing the ask history touches Kotlin's memory (S23); the hook comes first, as Kotlin's own clearing drops its memory first. One difference is left: Kotlin also deletes the unfinished `ai_operation` rows of the study tickets it drops, which only it knows. Rust can't, so a model run Kotlin has in flight while the reader clears keeps its row until it settles. Nothing else is kept in memory by either server; the turns' pending choices, kept replies and the search index are rows.
- **Contract.** The debriefs declared 400 for `invalid_xray`, which is 422: they now declare 403, 404, 422 and 503 like X-Ray. `/notes/search` adds 422; `/assistant/turns` adds 409 (`clarification_expired`, `screen_revision_changed`), 413, 415 and 422.
- **Vectors.** `AssistantVectorsTest` writes `tests/fixtures/assistant/vectors.json` with `-Pwordperch.test.writeAssistantVectors=true` and checks it otherwise. It reads `askScope` from scratch rows for four hand-made books and 48 a seeded generator writes (names of several words, apostrophes, places after `in` and `to`, sentence openers, `\u0085`, `\u00A0`, combining marks, astral letters, blocks past their text, notes that don't match), and records each scope, X-Ray in every scope with `invalid_xray`, the debrief of every chapter, chapter titles, the recap and sentences; then 228 queries through the turns' patterns, cancelling and `open`. `crates/wordperch-domain/tests/assistant_vectors.rs` checks all of them; `tools/verify fixture-parity` runs both sides.
- **Conformance.** `serve.py` seeds `assistant_rows`: the study notes' search index (with entries for a note past what was read, one that is gone and one under another edition), questions, a finished and an unfinished model run and a voice bookmark turn to clear, and the assistant's turns (an expired choice, an answered one and a reply kept for an operation). `suite/assistant.rs` covers X-Ray, debriefs and recaps for the reader and a paired TV (every scope, every refusal, signed out, forged and owner cookies, a book that isn't there, the TV unpaired), searches, turns (choices answered each way, cancelled, refused for a changed screen, expired or unknown; paces; lookups; replays, including Kotlin's kept reply), their refusals (415, 413, Kotlin's 400s, an untrusted `Origin`, the permission before the `Origin`) and clearing. The seeded model runs put `intelligence.json` in the reader's export, which `suite/export.rs` now expects. No mask was added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `AssistantVectorsTest` on the workstation (Nix JDK 17) and on venus | Pass, with `DebriefTest`, `XrayTest`, `RecapTimelineTest`, `AssistantNotebookTest`, `ReaderSignInTest` and `ContractCoverageTest` |
  | `wordperch-domain` assistant vectors | 52 books and 228 queries: 0 differences |
  | Kotlin alone (`--server kotlin --oidc`) | 133 of 133 scenarios, 3,444 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,444 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,444 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | The front door answers X-Ray, the debrief, the recap, the search and a turn at once; clearing the ask history waits out the `study` hook (30 seconds, three tries) and answers 204 |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### Settings and accounts without runs (slice 2)

- **Routes Rust answers** (`crates/wordperch-http/src/api/ai_settings/`), live as they land, in Kotlin's order and with their refusals private exactly where Kotlin's are:
  - `PUT /me/books/{id}/intelligence`: a book kept away from remote models, after the Intelligence permission and a trusted `Origin`, with the revision it was read at (`intelligence_conflict` otherwise).
  - `GET /me/intelligence/usage` and `GET /me/intelligence/usage/{id}`: the reader's receipts. Reading one whose charge is unknown first asks OpenRouter for its record with the reader's own key from the vault (`GET {WORDPERCH_OPENROUTER_BASE}/generation?id=`, 15 seconds, 1 MiB, no redirects or proxy), only while readers' OpenRouter route exists and only for a `gen-` reference. A record for the route's model settles the charge (the cost in millionths, rounded up); a 401 marks the key `needs_relink` with an audit row; anything else leaves the receipt as it was. `X-WordPerch-Reader` naming someone else is `checkpoint_reader_changed`.
  - `PUT /me/intelligence/usage/{id}`: the reader settles a receipt OpenRouter can't, or takes it back.
  - `GET`, `PUT` and `DELETE /me/ai/{provider}/consent`: spending consents for OpenRouter (metered, with per-task and daily bounds) and OpenAI's API. A TV is told `ai_sign_in_on_tv`.
  - `GET /me/agents`, `POST /me/agents`, `PATCH` and `DELETE /me/agents/{id}`: agent tokens (`wpa_`, at most ten active, only their SHA-256 kept). Making one or allowing changes needs the Intelligence permission, checked before the `Origin`; revoking doesn't.
  - `GET /me/credentials`, `GET /display/me/credentials`, `PUT /me/credentials/intelligence/{openrouter|openai}` and `DELETE /me/credentials/{handle}`: the vault's AI slots, sealed per reader as Kotlin seals them (`wordperch_accounts::vault`). Kotlin doesn't check an OpenRouter key when it is linked here (only the sign-in flow asks `/key`), so neither does Rust.
  - `GET /admin/intelligence/usage` and `GET`, `PUT /admin/settings`: every reader's usage, and the owner's server settings.
- **What stays in Kotlin.** Every route that starts a sign-in, a run or a provider call other than the receipt's lookup; the Kavita slot's link and removal; while `WORDPERCH_LOCAL_OLLAMA_MODEL` is set, all of these routes. Where Kotlin answers with its own exception, the request goes to it: a readers' OpenRouter model Kotlin can't build a route for (an `openrouter/` model, which Kotlin saves and then answers 500), a generation record whose cost overflows a `Long`, and an invalid `WORDPERCH_OPENROUTER_BASE`. So does a body Kotlin's JSON reader refuses and an API key, as elsewhere.
- **Shared state (S19).** Kotlin builds readers' AI routes when it starts and again after its own settings change. After a Rust `PUT /admin/settings` whose body names `readerOpenCode`, the front door calls hook `accounts`, so Kotlin rebuilds them; Rust itself reads `ai.*` on every request, and builds the receipt's route model from the environment and the settings each time. The Claude and Codex switches and the operator are read per request by both.
- **Shared with slice 7a.** Receipts take S7a's `gate::report`, `gate::Usage`, `gate::spent` and its `DAY`, `MONTH` and `CURRENCY`, so a receipt is settled and a spend bound counted one way.
- **Environment.** `AiOptions::read` reads `WORDPERCH_AI_PROVIDERS` (which providers the owner offers, and a fixed OpenRouter route's model, as Kotlin's `listed()` does) and `WORDPERCH_OPENROUTER_BASE`.
- **Contract.** `agentTokenCreate` adds 400, 413 and 415; `agentTokenChange` 400; `readerModelReceipt` 403; `resolveModelReceipt` 400 and 404; `updateAdminSettings` 400 and 409.
- **Conformance.** `serve.py` seeds `settings_rows` (ids `5eed8000-…`): six receipts (three OpenRouter requests of unknown charge whose records the scenarios answer through `router.py`, one with a reference OpenRouter never gives, one through OpenAI, one confirmed), a consent for OpenAI, an expired OpenAI key in the vault (synthetic sealed bytes, never opened) and nine agent tokens, one short of the limit, the first with a change and a quoted passage. `suite/vault.rs` lists keys as the reader and a paired TV, links, replaces and removes one, refuses every slot, secret, body, `Origin` and cookie it can't take, and then looks for every key it linked, whole and its characters 19 to 43, in every reply and header of the run and every file of the server's state folder (Kotlin's `CredentialVaultTest`), and for the key's handle in the owner's reader list. `suite/ai_settings.rs` covers the settings (each invalid value, the Codex operator's two 409s, the owner-only and untrusted refusals, the settings restored), turning readers' OpenRouter on (a paid model refused, and `GET /me/ai`, Kotlin's, changing after the hook), receipts (billed, absent, refused key, unshaped reference, OpenAI, settled, the request's `Authorization`, nothing asked once the route is off), resolving, the book's privacy with the permission off, consents and the owner's usage. `suite/agent_tokens.rs` covers the list, the lifecycle up to the limit, every refusal and the permission, then revokes the seeded tokens it no longer needs so `suite/mcp.rs` can make its own. No mask was added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Kotlin alone (`--server kotlin --oidc`) | 160 of 160 scenarios, 3,900 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,900 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,900 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | The front door answers every slice 2 route at once (receipts, resolving, the book's privacy, consents, the vault, agent tokens, the owner's usage and settings). A settings change that names `readerOpenCode` waits out hook `accounts` (30 seconds, three tries) and answers 200; the hook's requests reach Kotlin when it resumes, and `GET /me/ai` then offers OpenRouter |
  | `wordperch-intelligence`, `wordperch-accounts` and `wordperch-http` unit tests; `nextest --workspace` | 383 passed |
  | `CredentialVaultTest`, `AiConsentRoutesTest`, `ReaderOpenCodeTest`, `AccountRoutingTest`, `IntelligenceAccessTest`, `PaidComparisonTest`, `ContractCoverageTest`, `AgentMcpTest`, `ApiKeysTest`, `FrontDoorTest` on venus | Pass (no Kotlin change) |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass, and the main gate passed on venus |

#### MCP for a reader's agents (slice 3)

- **Route Rust answers.** `{base}/mcp` (`mcp/Mcp.kt`), live as it lands: `POST` with Kotlin's checks in Kotlin's order, and `GET` and `DELETE` with 405 and `Allow: POST`. The protocol is hand-written in `crates/wordperch-mcp` (rmcp supplies only types for a test and the test client): the private headers, a cross-site `Origin` (403), the token (401 with `WWW-Authenticate`), the reader's Intelligence permission (403), `MCP-Protocol-Version` against Kotlin's list (400), 64 KiB (413), the body (`-32700`, batches refused, `-32600`), notifications and answers (202), then `initialize`, `ping`, `tools/list` and `tools/call` (`-32601`, `-32602`). The tool lists, instructions, schemas and every refusal's explanation are Kotlin's byte for byte; `crates/wordperch-mcp/tests/vectors.rs` checks them and all 90 served requests of `tests/fixtures/intelligence/mcp.json`. The route is in `crates/wordperch-http/src/api/mcp.rs`, its tools in `mcp/tools.rs`.
- **The `Authorization` exception.** Under `{base}/mcp` Rust takes a request with no `Authorization` header or exactly one `Bearer wpa_…` (an agent's token) or `Bearer wpt_…` (a chat turn's). Kotlin's API-key check reads only `wpk_` keys, so neither passes through it in Kotlin either. Rust checks an agent token as `AgentTokens.authenticate` does, in one transaction: unrevoked, its reader active in this library, the verifier compared in constant time, `last_used_at` written at most once a minute, and the reader's Intelligence permission read with it. Any other `Authorization` still goes to Kotlin.
- **Rate limit.** The `agents` bucket (300 a minute for the installation, S4) moved with the route: every request spends from it first, a `GET`, a refused token and a cross-site one included, and the 429 is Kotlin's. A request handed to Kotlin, whatever its `Authorization`, spends from it too, and Kotlin's reply carries the front door's `X-RateLimit-*` headers in place of its own (`limit::recount`), so the count is the installation's as Kotlin alone keeps it. Only a first `Authorization` that is an API key in `ApiKeys.bearer`'s form isn't counted, since Kotlin's API-key check answers it before the bucket. A 429 from Kotlin's own bucket, which sees only what is handed to it, keeps Kotlin's headers.
- **Tools.** `search_library`, `list_notes`, `list_highlights`, `get_note`, `get_study_cards`, `get_passage` and, for a token that may change things, `create_note` and `add_bookmark`, as `Library.agent*` runs them: the reader's catalogue and shelf, their notes newest first or in one book, none from a book they keep private from AI or may no longer see. `get_book` and `get_reading_position` read Kotlin's book page, which hasn't moved, so those calls go to Kotlin.
- **The spoiler fence.** `get_passage` quotes only what the reader has read without a gap from the section's start (`confirmedReach`), at most 2,000 characters a call and 12,000 for each token, book and day, summed from `agent_activity` in the same transaction that logs the quote. A quote for `create_note` or `add_bookmark` must be found in that same text. A book kept private from AI gives `book_private_from_ai`; changes need the token's Allow changes (`agent_changes_off`). Lengths, offsets and searches count UTF-16 units, and a cut never splits a surrogate pair, as in Kotlin.
- **Chat turns' tokens.** `TurnTokens` is ported (`wordperch_mcp::turn`: budgets, events, revoking, the 30-second grace), with `render_card` as Kotlin checks it. Nothing mints a turn token in either server yet (S27), so a `wpt_` token is always refused with 401; the book tools a turn offers come with chat turns (#215). MCP runs no model, so a configured local model changes nothing here.
- **What still goes to Kotlin.** Besides the two tools above: a body kotlinx would read its own way (a literal that isn't canonical JSON, a duplicate key, a lone surrogate escape, nesting past 64, text after an array), an integer argument that isn't plain digits, an `Origin` `java.net.URI` might read differently, a repeated or non-ASCII header, a borrowed book, a reader whose first catalogue sync hasn't finished or a book the catalogue doesn't list, and the library not served. Rust's reading of a body and an `Origin` was checked against kotlinx 1.11 and `java.net.URI` with 90,000 generated bodies and 20,000 origins: every one Rust answers is read as Kotlin reads it.
- **Conformance.** `suite/mcp.rs` makes an agent token for the reader and one with Allow changes through Settings, then covers `initialize`, the notification, ids of each kind, the protocol header, every refusal of the body and the method, a cross-site `Origin`, `GET` and `DELETE`; every tool with good and wrong arguments; the fence page by page until the day's allowance runs out; notes and bookmarks made and refused; a revoked token, a made-up turn token, no token, `Basic`, an API key and two headers; the owner turning AI off for the reader and on again. The official client (`wordperch_testkit::mcp::Agent`) connects, lists the tools and calls two; its own requests aren't recorded. A late scenario runs the `agents` bucket out. `suite/intelligence.rs` now paces its `/mcp` requests. No mask was added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-mcp` vectors | Tool lists and instructions byte for byte; 90 requests, 0 differences |
  | Kotlin alone (`--server kotlin --oidc`) | 140 of 140 scenarios, 3,547 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` | 3,547 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,547 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | The front door answers `initialize`, `tools/list`, `search_library`, `list_notes` and `get_passage` at once; `get_book`, which goes to Kotlin, waits |
  | `AgentMcpTest`, `McpVectorsTest`, `FrontDoorTest`, locally and on venus | Pass (no Kotlin change) |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### OpenUI parser (slice 4)

- **What Rust adds.** `crates/wordperch-openui`, a pure crate (no IO, no async) that reads openui-lang as the JVM library `com.openui:openui-lang:1.3.0` does, with `ReadingUi`'s catalogue and checks. It is written by hand, stage by stage: trimming and comments (`ParserPreprocess`), closing what an unfinished program left open and splitting statements (`Statements`), tokens (`Lexer`), expressions with the 128-level nesting cut (`ExpressionParser`), and references, components and schema checks with the library's memo, depth accounting and error replay (`Materialize`, `SchemaValidation`). No route moves; slice 7b uses it.
- **One deliberate difference.** The port reads the language's static fragment: statements, references, components, arrays, objects, strings, numbers, booleans and `null`. That is every program WordPerch writes (`compose`, `forms`) and every program an answer layout can be, since `answer` first requires `root = Stack([X(), ...])`. A program that uses more — state, operators, member or index access, ternaries, builtin or reserved calls (`@X(…)`, `Action`, `Query`, `Mutation`), an object with an action's `steps` or an AST's `k`, half a surrogate pair, or a code fence — is refused with `Unsupported` where the library would read it. Refusing is the safe side: the model's text never reaches more of the language than before.
- **API for slice 7b.**

  | Item | What it does |
  | --- | --- |
  | `tree(program) -> Result<Vec<Arc<Element>>, Rejection>` | `ReadingUi.tree`: the root `Stack`'s components, or the step that refused the program (`Unsupported`, `Parse`, `Root`, `Children`; `Rejection::stage` names it) |
  | `answer(Option<&str>) -> Vec<String>` | `ReadingUi.answer`: the blocks of an answer layout, empty when it isn't one WordPerch shows |
  | `compose(blocks: &[&str], questions: &[&str]) -> Result<Composed, Refused>` | `ReadingUi.compose` on the parts' kinds; `Composed { blocks, questions }` holds indices into the two lists in the page's order, so the caller reorders its own `StudyBlock`s and `Challenge`s |
  | `forms() -> &'static [Form]` | `ReadingUi.forms`: `Form { name, fields }` for note, reflection and card, read from the same program |
  | `parse(program) -> Result<Parsed, Unsupported>` | The library's own result: `root: Option<Arc<Element>>` and `meta` (`incomplete`, `errors` as `ErrorCode`s with `wire()` codes, `unresolved`, `orphaned`) |
  | `Value`, `Element` | `Element { name, props }` with props in catalogue order and `prop`, `text` and `children` helpers; a `Value` is `Null`, `Bool`, `Number(f64)`, `String`, `Array`, `Object` (JavaScript's key order) or `Element` |
  | `STUDY_COMPONENTS`, `QUIZ_TYPES` | `StudyPage.components` and `StudyPage.quizTypes`, which `compose` accepts |

- **Vectors.** `OpenUiVectorsTest` writes `tests/fixtures/openui/vectors.json` with `-Pwordperch.test.writeOpenUiVectors=true` and checks it otherwise. It records, from the library and `ReadingUi`, 162 named programs (the shipped layouts, forms and study pages, valid programs, every error the catalogue can produce, escapes, Unicode, comments, line endings, references reused with errors, cycles and depth limits, the nesting limits on both sides, and 22 dynamic programs), nine large ones (20,000 children or statements, a 200,000-character slot, 5,000 nested brackets), 1,500 programs mutated from the corpus with a fixed seed, 1,357 answer layouts (every arrangement of two to four blocks among others), 15 study pages (46 and 47 parts, wrong kinds) and the forms. Each program records the decision, the step that refused it, the library's diagnostics and every value. A Java helper (`OpenUiFragment`), using the library's own lexer and parser, marks the dynamic programs; the test checks that every program the corpus lists as static is static and every dynamic one is dynamic. `crates/wordperch-openui/tests/vectors.rs` refuses every dynamic program and reads every other one exactly as recorded, diagnostics included. A proptest checks that reading never panics and gives the same result twice, for any text and for nesting up to 3,000 deep. `tools/verify fixture-parity` runs both sides.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `OpenUiVectorsTest` on the workstation (Nix JDK 17) and on venus | Pass |
  | `wordperch-openui` vectors | 162 named, 9 large and 1,500 fuzzed programs, 1,357 layouts, 15 pages and the forms: 0 differences |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### The agent runtime, built dark (slice 5)

- **What Rust adds.** `crates/wordperch-agents`, a port of Kotlin's agent runtime (`shared/intelligence/…/sandbox`, `providers/AgentHost.kt`, `AgentImages`, `AgentEgress`, `AgentRuns`): engine discovery (rootless only for agents, rootful only reported), the sandbox spec, gate and read-back check, readers' volumes (the same `agent-volume.key` and names), the image ledger (`agent-images.json`, byte for byte), recipe image builds with their smoke test and rollback, the daily image updates, the egress proxy (the Nix-built Go helper) and its supervisor, the run log, and the owner's status view. Container-create bodies are written as Kotlin writes them, so the gate checks the bytes the engine gets. JSON calls go through a small HTTP/1.1 client on the engine's socket (`/v1.41`, libpod's `/v4.0.0/libpod/info` and `…/containers/{id}/json` on Podman); bollard is used only to attach to a container's streams. `AgentRuntime::start` runs every program as a container: nothing in the crate starts a host process.
- **Routes Rust answers, dark** (`crates/wordperch-http/src/api/agents.rs`): `GET /admin/agent-runtime`, `POST /admin/agent-runtime/{program}/update` and `…/rollback`, with Kotlin's owner check, private headers (twice on `harness_not_found`, as Kotlin's), `202 {"status":"checking"}`, `200 {"status":"rolled_back","image":…}` and `409 rollback_unavailable`. Only with `WORDPERCH_RUST_INTELLIGENCE=on` (`off`, unset or empty leaves them to Kotlin; anything else stops the server) and no `WORDPERCH_LOCAL_OLLAMA_MODEL`. With it on, the front door builds its agent host when it starts, from the engine it finds then, as Kotlin does: no engine then means no image management until a restart. Its update plans all wait (`host::waiting_plans`) until slice 6 supplies the programs' layouts and smoke tests, so an update records `failed` with the reason and builds nothing.
- **Dark means both hosts exist.** Until slice 9 sets `intelligence-runs`, the Kotlin child keeps its own agent host and runs every agent. With Rust's switch on, both read the same engine and ledger file: Rust's waiting plans only read images, its proxies start only when asked (no Rust route asks yet), and a rollback through Rust writes the ledger Kotlin reads at its next use. Never run Rust's switch on with a household engine before slice 9.
- **The sweep.** `AgentRuntime::sweep` removes every container labelled `dev.wordperch.agent`, as Kotlin's `AgentRuntime.sweep` would (nothing calls either). It must never run while a Kotlin child could run agents, or it kills that child's containers. Slice 9 may call it once, at the front door's start, before the Kotlin child starts and only when the front door gives that child `intelligence-runs`; a Kotlin child started without it (`WORDPERCH_RUST_INTELLIGENCE` off, a local model, `WORDPERCH_RUST_ROUTES=off`) rules the sweep out for that run.
- **No host process.** `cargo xtask deps-check` now also runs Kotlin's `NoHostProcessTest` as a lint (`xtask/src/processes.rs`): no shipped Rust source (`crates/*/src/**`) names a process launcher (`std::process::Command`, `tokio::process`, `CommandExt`, `pre_exec`, `posix_spawn`, `fork`/`exec` calls) except `wordperch-server/src/kotlin.rs` (the Kotlin child) and `wordperch-content/src/helper.rs` (the content helper), each a fixed WordPerch program. The lint checks that it scanned `wordperch-agents`. bollard stays confined to `wordperch-agents` and the testkit.
- **API for slice 6 (providers).**

  | Item | What it does |
  | --- | --- |
  | `host::AgentHost::system(env, state, plans).await` | The server's host: `runtime: Option<AgentRuntime>` (a rootless engine found at start), `images: Images`, `egress: Egress`, `runs: Arc<AgentRuns>`, `probe`, `prepare` (the volume helper image, built once). `view()` is the owner's status |
  | `host::PlanSource`, `updates::HarnessPlan { recipe, source, layout, smoke }` | What slice 6 supplies per program: `images::ProgramSource::{Local(path), Bytes, Refused(reason)}`, a `LayoutFn` (program bytes to `ImageLayout { files, entrypoint, user, labels }`) and a `SmokeFn` (image to problems, empty when it passes) |
  | `Images::verified(program)` | `ImageFacts` of the image to run, checked against its build record just before use; `Images::request`/`rollback` back the routes |
  | `Egress::url(provider)` | The provider's proxy (`http://<address>:3128`), started on first use from `recipes::EgressPlans` (declared hosts, hook hosts, `WORDPERCH_AGENT_OPEN_WEB`) |
  | `runtime::AgentRuntime` | `volume(provider, reader, prepare_image)` (made once, prepared by the helper; the name never shows the reader), `has_volume`, `remove_volume`, `import_volume`, `read_file`, `stage` (Podman), `internal_network`, `egress_network`, `start(&Run) -> ContainerProcess`, `count`, `labels`, `build_image` |
  | `sandbox::Run::new(role, image, command, provider)` | Kotlin's `SandboxRun`, with `network` (`Network::None`, `Network::internal(name, proxy, direct)`, `Outbound`), `env`, `volume`, `workdir`, `staged`, limits; every run passes `sandbox::check` before it exists and is read back after |
  | `process::ContainerProcess` | `write`, `close_input`, `stdout()`/`stderr()` (taken once), `wait`, `wait_for`, `destroy` (`KILLED` = 137); the container is removed when it exits |
  | `runs::AgentRuns` | `started`/`exited`/`finish`, `refused`, `credentials`, `ended`: the run log the status shows |
  | `recipes::{claude, codex, open_code, built_in}` | The declarations and recipes (revisions `3d566614c313`, `99af18787f0e`, `489914d57036`), with `HarnessRecipe::image_recipe()` and `ImageRecipe::tag()` |

- **Vectors.** `AgentRuntimeVectorsTest` writes `tests/fixtures/intelligence/runtime.json` (with the slice 0 flag): the declarations, each recipe's JSON, SHA-256, revision and tag, egress policies with and without open web, the owner's view with no engine, a silent engine, rootless Podman with images, runs and proxies, and rootful Docker in a virtual machine, and the ledger file after two writes. `crates/wordperch-agents/tests/vectors.rs` checks them with `sandbox.json` (every create body as a string and the gate's verdicts) and `crypto/agents.json` (volume names and refusals). `tools/verify fixture-parity` now runs `SandboxVectorsTest`, `AgentRuntimeVectorsTest` and the crate.
- **Fake engine tests.** `crates/wordperch-agents/tests/runtime.rs` runs against the testkit's `FakeEngine` as rootless Podman and Docker: a run replayed from `engine/hello.json` (its create body equal to Kotlin's, the container removed, libpod's read-back on Podman), refusals before a container exists, volumes prepared once (and removed after a failed preparation), staging on Podman only, images built, verified, updated, refused for a wrong SHA-256 or failed smoke test, and rolled back both ways, the egress proxy on both networks with its log counted, networks and counts, and the host on a rootless engine. The testkit's fake now also builds, lists and removes images, and keeps a `held()` transcript's container running until it is killed.
- **Conformance.** The servers start with only `HOME`, `PATH` and `LANG` from the environment, so they look only at the fixed rootful places and find no engine they may use, and nothing contacts the user's rootless one. `suite/agents.rs` reads the view as the owner (no engine, Claude `needs_engine`, no proxies), posts update and rollback for known, unknown, badly named, encoded and foreign-origin programs (`harness_not_found`) and checks the reader and the signed-out are refused. Views with an engine are compared through the vectors instead, which fix the clock and the engine's answers. No mask was added.
- **Live engine check (owner-approved, not run).** Nothing here ran a real engine or agent program. The manual check needs: a disposable install on a machine with rootless Podman (4.x or later, `podman system service` on `$XDG_RUNTIME_DIR/podman/podman.sock`), the Go helpers from `nix build .#wordperch-agent-helpers` at `WORDPERCH_AGENT_HELPERS`, `WORDPERCH_RUST_INTELLIGENCE=on` with `WORDPERCH_KOTLIN_OFF=intelligence-runs` on the Kotlin child, and a synthetic `claudestub` program in place of Claude. It would build the PREPARE (volume helper) and PROXY (egress) images, prepare a reader's volume, start the proxy and read its address and log, run `claudestub` in an AGENT container on the internal network through the proxy, compare `podman inspect` with the gate's read-back, roll an image back, and list containers afterwards to see none left. Each run needs the owner's approval.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `AgentRuntimeVectorsTest`, `SandboxVectorsTest`, `CryptoVectorsTest`, `AgentRuntimeStatusTest`, `NoHostProcessTest` on the workstation (Nix JDK 17) and on venus | Pass, with `FrontDoorTest` |
  | `wordperch-agents` (vectors, fake engine) | 20 tests: 0 differences from the vectors; every fake-engine run passes on Podman and Docker |
  | Kotlin alone (`--server kotlin --oidc`) | 146 of 146 scenarios, 3,697 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` with `WORDPERCH_RUST_INTELLIGENCE=on` | 3,697 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with it off, and with `WORDPERCH_RUST_ROUTES=off` | 3,697 exchanges, 0 differences, 0 contract problems each; fresh pairs 0 differences |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### Readers' AI accounts and their programs, built dark (slice 6)

- **What Rust adds.** `wordperch-intelligence::providers`, a port of Kotlin's `server/providers` account side and `shared/intelligence/{claude,codex,opencode}`, covering only what production builds:
  - `readers`: `ReaderProviders`, the policy every account shares. Sign-ins last 600 s, one per reader. QR handoffs last 300 s, at most three per reader, keyed by the reference's first eight characters with a SHA-256 verifier. One task per reader, stopped by Stop. Only tasks the inference path qualifies run. Receipts are settled as Kotlin settles them: refused for `signed_out`, `account`, `unsupported`, `credit` and `quota`; otherwise reconciled from the provider's own record, `unknown` or unsent.
  - `router`: OpenRouter's JSON client (30 s a request, 10 s to connect, no redirects, no proxy, 1 MiB replies) and key sign-in (`GET /key`, which refuses management, provisioning and organisation keys and a key without credit). It also covers the vault's `intelligence/openrouter` slot, generation lookups, the route's checks, and `router::catalogue`, the public list's fetch for `catalog::OpenRouterList`.
  - `opencode`: readers' keys run through OpenCode with the key relay. The key goes to the relay on its standard input only. ACP runs through a pipe, and the relay's log must show exactly one completion, matching OpenRouter's record. Once OpenCode is gone the relay is stopped with the engine's stop (`ContainerProcess::stop`, a grace of ten seconds) and drains: each request in flight writes its line, and the log, read to its end, must close with `"event":"drained"`, or the outcome is unknown ([#270](https://github.com/StevenBuglione/wordperch/issues/270)).
  - `claude`: each reader's Claude plan. `auth status --json`, the paste-code `auth login --claudeai` and `auth logout` run in the reader's volume. Explain runs through `/opt/claude/launch run` with the volume read-only. Its nonce-marked credentials report is written back by `launch store <from>` under a per-volume lock: 0 means refreshed, 3 means discarded.
  - `codex`: the operator's ChatGPT plan through Codex. It covers device-code sign-in, `exec --json`, `models_cache.json`, one step per reader, and `auth.json` written back to the vault's `intelligence/codex` slot by compare-and-swap (`vault::replace_if`, new).
  - `accounts`: the entries from `WORDPERCH_AI_PROVIDERS`, then the owner's readers' OpenCode. The owner's Claude and Codex switches are read on every request.
  - `plans`: each program's image plan (layout, Anthropic's published builds for Claude, qualification), which the agent host now builds from in place of `host::waiting_plans`.

  Every program runs in a container through `providers::hosting::Hosting` (the agent host's runtime, verified images, proxies, volume helper and run log). Nothing starts a host process; without an engine every step is refused with the reason. Credentials live only in the vault or the reader's volume and appear in no reply, failure detail, `Debug` output, run-log reason or container settings.
- **Routes Rust answers, dark** (`crates/wordperch-http/src/api/ai_accounts.rs`):
  - `GET /me/ai`, for the reader or their paired TV;
  - `POST /me/ai/{provider}/sign-in`;
  - `GET`, `POST` and `DELETE …/sign-in/{flow}`;
  - `POST …/handoff`, which a TV may also make;
  - `POST …/handoff/redeem`;
  - `DELETE /me/ai/{provider}`.

  Kotlin's order of checks holds: `Origin`, then the signer (`ai_sign_in_on_tv` for a TV, `sign_in_required`), then the provider (`ai_provider_not_found`), then a flow of 16 to 128 characters, then the body (415, 413, and Kotlin's own 400 for a body that isn't a code). The private headers are the same. They are answered only with `WORDPERCH_RUST_INTELLIGENCE=on` and no `WORDPERCH_LOCAL_OLLAMA_MODEL`. The accounts are made on first use. The owner's readers' OpenCode entry is rebuilt when the owner's choice changes, which ends a sign-in under way, as Kotlin's `refreshAccounts` does.
- **Not ported**, as the lead decided: the in-process OpenRouter run (the lab's), OpenAI keys, device-code accounts (`DeviceCode.kt`, S25), Antigravity, OpenCode's tools container and the Claude lab's transcript hook. Two parts are left to later slices:
  - **S7b (model-running features):** `AccountRoute`'s Explain-only wrapping, the model menu's account entries and `run_local` over `ReaderProviders::run`.
  - **S8:** Codex's voice (`CodexRealtime`, `CodexVoiceSession`), now in slice 8.
- **Shared state.** With the switch on, sign-ins and handoffs (S24) are Rust's alone. Runs stay in Kotlin until S7b, so a reader's Claude volume can have a Rust sign-in or sign-out and a Kotlin Explain at once, each under its own process's lock (S26). Codex's write-back is a compare-and-swap on the vault, so it holds across processes. Never turn the switch on with a household engine before S9.
- **API for S7b and S8.**

  | Item | What it does |
  | --- | --- |
  | `providers::accounts::Accounts::new(env, Wiring { store, aead, hosting, openrouter_api, relay })` | The entries readers may use now (`entries()`, `get(id)`), each with `connections: Arc<ReaderProviders>`, method, slot, `not_for`, harness, cost and data text |
  | `ReaderProviders::run(reader, TaskRequest, &dyn gate::Receipt) -> TaskResult` | One task with the reader's own account, through `gate`'s receipt; `cancel(reader)`, `busy(reader)`, `usage(reader, reference)` |
  | `providers::{TaskRequest, Draft, TaskResult, task::check}` | Kotlin's `TaskRequest` (callbacks for reference, text, reasoning and partial study sets) and `Grounding.check` |
  | `claude::ClaudeProvider::models()`, `codex::CodexProvider::{route_model, choices, models}` | The chat's model menu for each account |
  | `opencode::OpenCodeProvider` with `accounts::readers_open_code` | Readers' free or zero-retention route per answer (`ReaderRoute`), the free-terms precheck and `openrouter_free_busy` |
  | `router::catalogue(url)` | The public list's fetch for `catalog::OpenRouterList` (`Addresses::read(..).models`) |
  | `codex::CodexProvider::step(reader, arguments) -> Step` | S8's seam: the reader's sign-in revealed into a fresh volume, the verified image and the reader's step lock; `Step::process()` gives the App Server's standard input and output, `close(kill)` writes back and cleans up |

- **Tests on stand-ins only.** Nothing here ran a real agent program or container engine, or reached a real account, anthropic.com, openai.com, chatgpt.com or openrouter.ai. Every key is synthetic and built from pieces.
  - The testkit's `FakeEngine` now plays queued transcripts, one per container (`queue`). It also reads a line of standard input where a transcript says (`input`, kept in `inputs`), serves files from a container's archive (`file`), and reports volumes.
  - `tests/providers_{claude,codex,opencode}.rs` run each program's flows on scripted transcripts: status, sign-in, Explain, write-back races, sign-out, image plans and qualification, the no-engine refusal, and leak checks over failures, `Debug`, run-log reasons and container settings.
  - `tests/providers_router.rs` runs against a loopback stand-in shaped like `router.py`. `tests/providers_readers.rs` covers sign-ins, handoffs, one task per reader, Stop and receipt settling.
  - In all, 56 provider tests and 9 unit tests.
- **Conformance.** `suite/ai_accounts.rs` runs after the agent runtime's scenarios.
  - The owner turns on readers' OpenCode, and the reader and a paired TV read `/me/ai`. Claude, Codex and unknown providers are not found.
  - The sign-in is begun and its progress read. Then come a misshapen key (`openrouter_sign_in_code_format`, flow kept), short and long flows, a 415, a key `router.py` refuses (`openrouter_sign_in_failed`, flow used up), the good key (`connected`, never echoed) and a used flow.
  - A sign-in is cancelled. The reader signs out, including the untrusted, signed-out and TV refusals.
  - A TV makes a handoff that the TV can't redeem and the reader redeems once. Then come a bad reference, three waiting handoffs and the fourth `openrouter_sign_in_busy`, and the owner turning it off again.
  - No mask was added. Over-long bodies (413) aren't compared, because the API contract doesn't declare them for these operations.
- **Live check (owner-approved, not run).** Each needs a disposable install with a rootless engine, the egress proxy and the agent helpers, `WORDPERCH_RUST_INTELLIGENCE=on`, and disposable accounts.
  - **Claude:** Anthropic's 2.1.337 binary (`WORDPERCH_CLAUDE_PROGRAM`, `WORDPERCH_CLAUDE_GLIBC`, the bundled `claudelaunch`) and a throwaway Claude plan. It would confirm `auth status --json`, the printed login address and code prompt, the stream-json frames, the launcher's `wordperch-result` report and `store` exit codes, and `--version`.
  - **Codex:** the 0.177.4 archive (`WORDPERCH_CODEX_ARCHIVE`) and a throwaway ChatGPT account. It would confirm the device-code wording, `auth.json`'s shape and refresh, the `exec --json` events and `models_cache.json`.
  - **OpenCode:** the 2.5.1 archive with its glibc, the bundled relay and a credit-limited OpenRouter key on a `:free` route.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-intelligence`, `wordperch-agents`, `wordperch-accounts`, `wordperch-testkit` and the rest of the workspace (`nextest --workspace`) | 469 passed |
  | Kotlin alone (`--server kotlin --oidc`) | 164 of 164 scenarios, 3,977 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc` with `WORDPERCH_RUST_INTELLIGENCE=on` | 3,977 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with it off | 3,977 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP`, switch on | The front door listed `/me/ai`, began a sign-in, made a handoff, refused an unknown provider and signed the reader out, each at once |
  | `tools/dev/rust-gate check` | Pass |

#### AI tasks, conversations and the model menu (slice 7a)

- **Built dark.** With `WORDPERCH_RUST_INTELLIGENCE=on` the front door answers these routes; unset or `off` (the default until S9) they go to Kotlin untouched, as does every one of them while `WORDPERCH_LOCAL_OLLAMA_MODEL` is set. Any other value refuses to start.
- **Routes Rust answers** (`crates/wordperch-http/src/api/ai.rs`), each also under `/api/v2/display` for a paired TV, in Kotlin's order, with the private headers twice wherever Kotlin made the reply private before it failed:
  - `GET /me/ai/tasks`, `GET /me/ai/tasks/{id}` and `POST /me/ai/tasks/{id}/cancel` (Stop, which also stops a conversation's answer still waiting for its model);
  - `GET /me/ai/tasks/events`: the NDJSON stream, the snapshot first, then each change, step, piece of text, reasoning, tool call, conversation and message, and `{"type":"ping"}` after 25 quiet seconds; a reader who falls 256 lines behind loses the oldest;
  - `GET` and `POST /me/ai/threads` (`?book=`, `?mode=`, `?q=`, `?archived=true`), `GET`, `PATCH` and `DELETE /me/ai/threads/{id}`, `POST /me/ai/threads/{id}/stop`;
  - `GET /me/ai/models` and `PUT /me/ai/models/favorites` (#241).
  - A request whose `Accept` takes no JSON (only `application/x-ndjson`, say) gets Ktor's `406` with no body wherever Kotlin's reply, refusal or success, would be JSON; the stream itself is unaffected.
- **What stays in Kotlin.** Sending a message (`POST …/threads/{id}/messages`) and the owner's background tasks (`/admin/ai/tasks`) until S7b; readers' own AI accounts (S6). While the operator lists a provider in `WORDPERCH_AI_PROVIDERS` or the owner turned on readers' OpenCode in Admin (`ai.reader_opencode`), every route that lists or resolves an account goes to Kotlin — all but the task list, one task, the stream and the favourites. With no account, a conversation's model resolves to none and the menu lists no account, as Kotlin's do. A stored row Kotlin couldn't read (an unknown status, JSON that doesn't parse, settings with an unknown key) goes to Kotlin, which answers 500.
- **The crate** (`wordperch-intelligence`): `tasks` (the shapes in Kotlin's field order, both encodings — `Full` for replies, `Lean` for the stream and the stored JSON columns, defaults and nulls left out with `type` first — what a reader is told about each problem, and the store: `ai_task` rows, the live tasks with Stop, a broadcast of 512 events, trails of reasoning and tool calls, retention and the sweep), `threads` (conversations, their messages and the one answer being written per conversation), `catalog` (the menu, accounts' model lists, prices and OpenRouter's public list, cached six hours), `preferences` (the reader's model settings, read strictly as Kotlin's `Json` does) and `gate` (below).
- **The model-call gate** (`gate::run_local`, Kotlin's `runLocal` and `dispatchLocal`): one call as one AI task, or within the task the caller runs. The provider calls `Receipt::sending` at the moment it would send; that checks the reader's choice still holds (settings and the book's privacy revisions, the book not private), the caller's evidence, a comparison's confirmation, then in the same transaction the request limits, the Free-models acceptance, the consent and spend bound (`reserve`: the per-call bound less what the compared call cost, against the day's), and writes the `ai_operation` receipt. The receipt is settled as the call ends: completed, cancelled (Stop, or a fenced job), unknown, failed, refused (no charge) or withdrawn when nothing was sent. Where models don't run (`runs` false) the call is refused with its provider's `*_unavailable` before any task starts. Nothing in this slice calls the gate; `gate::scripted` is a provider that sends nothing, for tests.
- **The sweep.** With the setting on, the front door marks the tasks the last start left queued or running failed (`server_restarted`) before it starts Kotlin, and tells Kotlin not to (`ai-sweep` in `WORDPERCH_KOTLIN_OFF`), which is where S9 puts it. If its sweep fails, Kotlin sweeps as before.
- **Dark-mode limits, until S7b.** Tasks live in each process's memory. While messages are still Kotlin's, an answer Kotlin writes is listed by Rust from its row, but Rust's stream doesn't carry its live steps or text, and Rust's Stop doesn't reach it. That is why the setting stays off.
- **API for S7b and S8.**

  | Item | What it does |
  | --- | --- |
  | `Tasks::new(store) -> Arc<Tasks>`; `Tasks::start(Start) -> Arc<Handle>` | A task (`Start { reader, id, kind, title, origin, book, provider, thread, message, … }`); an operation id another reader used is `operation_reused`, the same reader's running one is handed back |
  | `Tasks::run(&handle, work)`, `Tasks::within(current, link, start, work)` | Runs `work` until it ends or Stop; the task ends done, stopped, refused or failed by the error's code (`problems::outcome`) |
  | `Handle::{running, queued, step, sent, text, reasoning, tool, provider, book_title, set_cancellable, stop_signal, end}` | What the task shows as it runs; every change is written and published |
  | `Tasks::subscribe(reader) -> Subscription`, `Tasks::announce(reader, Event)` | The stream's snapshot and events; a conversation or message event for the reader |
  | `Tasks::trail(id)` | The reasoning and tool calls an answer keeps, read once |
  | `Threads::send(reader, id, &Outgoing, accounts, Answerer)` | Saves the reader's message and writes the answer in the background as the operation's task; `Answerer` is the model's turn (`Question` in, `Answer` out) |
  | `gate::run_local(tasks, current, library, provider, Call, Request, runs)` | One model call through the gate; `Provider::run(reader, request, receipt)`, `Receipt::{sending, ceiling, reference, settle, task}`, `Library::{book_title, evidence}` |
  | `catalog::{of, OpenRouterList, account, open_router_account}` | The menu, once accounts move; `OpenRouterList::new(fetch)` takes the download of `openrouter::Addresses::read().models` |

- **Contract.** Every task, conversation and menu route, the reader's and the TV's, declares `406`. A message part's citation fields (`chapter`, `quote`, `href`, `start`, `end`, `n`), a reasoning part's `seconds` and `startedAt`, and a tool call's `result`, `count`, `chars` and `seconds` may be `null`, as Kotlin writes them. The Dart client is unchanged.
- **Vectors.** `crates/wordperch-intelligence/tests/vectors.rs` writes every one of the 52 frames of `tests/fixtures/intelligence/stream.json` byte for byte, and reads OpenRouter's list (25 models), its seven broken bodies, the 15 accounts and the 40 OpenRouter accounts of `catalog.json` exactly as Kotlin does. `tests/tasks.rs` runs the store, conversations and the gate on the real schema with the scripted provider.
- **Conformance.** `serve.py` passes `WORDPERCH_RUST_INTELLIGENCE` to the front door and seeds `ai_task_rows` beside slice 0's `ai_rows` (ids `5eedb000-…`): a refused, a stopped, an unknown kind's and a week-old task, a conversation in each other mode, one with another account chosen, and messages with every kind of part and context. `suite/ai_tasks.rs` covers the list, each task, the stream, Stop, conversations listed every way, read, made (about a book or not), changed, stopped and deleted, the menu and favourites, every refusal (signed out, forged cookies, untrusted `Origin`, 415, missing and over-long ids, a book that isn't there), the 406s and a paired TV. No mask was added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-intelligence` vectors and store tests | 52 stream frames and every catalogue case: 0 differences; 23 tests pass |
  | Kotlin alone (`--server kotlin --oidc`) | 145 of 145 scenarios, 3,678 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc`, `WORDPERCH_RUST_INTELLIGENCE=on` | 3,678 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with the setting off | 3,678 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 3,678 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP` | With the setting on, the front door answers the task list, one task, the conversations, the menu and the stream's snapshot at once; off, each waits on Kotlin |
  | `TaskStreamVectorsTest`, `CatalogVectorsTest`, `AiTaskTest`, `AiThreadTest`, `OpenRouterModelsTest`, `FrontDoorTest`, `ContractCoverageTest` locally and on venus | Pass |
  | `tools/dev/rust-gate`, `fixture-parity` | Pass |

#### Ask, Word, X-Ray's people and conversations' answers, built dark (slice 7b)

- **Built dark, without a model.** With `WORDPERCH_RUST_INTELLIGENCE=on` the front door answers these routes only while no model can answer them: no `WORDPERCH_LOCAL_OLLAMA_MODEL`, no provider in `WORDPERCH_AI_PROVIDERS` and readers' OpenCode off in Admin. Every answer is then the book's own (its passages, the built views, the operator's dictionary) or a refusal for the model or account asked for. Wherever a reader could have an account, Kotlin answers, as for slice 7a's account routes.
- **Routes Rust answers** (`crates/wordperch-http/src/api/ask.rs`, and `ai.rs` for the last three), in Kotlin's order of checks, with the Intelligence permission where Kotlin's `bookAi` asks for it:
  - `POST /books/{id}/ask` and `/display/books/{id}/ask`: the question checked (2 to 300 characters, no control characters, a previous question of up to 300, a note id of 1 to 256), the book's built view (table, glossary, chart, chapter by chapter, notes, quiz) or the passages' answer, a note explained, and the question kept in the reader's Ask history (`ask_history`, pruned to their `ask.keepDays`) after the scope is checked again. A model named in `choice` is refused as Kotlin's `Intelligence.resolve` refuses it with no providers: `intelligence_account_required` for an account (also when the reader's settings name one for the task), `provider_grant_required` for any other name but `auto` and `source`.
  - `POST /books/{id}/word`: the word's places in what was read and the dictionary's definition (`WORDPERCH_DICTIONARY`, read once; a file that isn't UTF-8 goes to Kotlin), with the reasons Define and Translate need an account.
  - `GET` and `POST /books/{id}/xray/person` and their TV twins: a person's or place's mentions up to the reader's place. With no model there is no offer, so describing someone (`POST`) is `intelligence_conflict`, as Kotlin's stale offer is.
  - `POST /me/ai/threads/{id}/messages` and its TV twin: the message saved and answered in the background as Kotlin's `threadAnswers` does (Ask and Explain through Ask with the previous question and the attached quote, Words through Word; a TV has no Words). A message must name an account (`ai_model_required`), which then resolves to none, so only a built view is answered and anything else ends in the account's refusal.
  - `GET /admin/ai/tasks` and `POST /admin/ai/tasks/{id}/cancel`: the owner's view of this process's background tasks.
- **The domain** (`wordperch_domain::intelligence::{ask, words, xray, pattern, random}`): Ask's planner (subjects, terms, positions such as "the last three chapters"), passage search and grounding, the built views, the quiz (study sources, challenges, Kotlin's seeded `Random` for its draws), structured drafts and prose answers with their citations renumbered, note explanations, the word lookup and X-Ray's person view, as pure rules over UTF-16. Java's regular expressions are matched by a small backtracking matcher (`pattern`) with Java's ASCII `\s`, `\d` and `\b`, its two kinds of case folding and its lookbehind. Each model call is a phase of its own (`Asked::Pending`, `Lookup::define`/`translate`), so a caller with a model runs it between the phases. The domain may not use `wordperch-openui` (a pure crate uses only the domain), so `Pending::finish` takes the layout reader (`wordperch_openui::answer`) as an argument, and an explanation's three fixed layouts carry their blocks, which `ask_vectors` checks against the parser. `wordperch_intelligence::assistant::answers` turns an answer into a conversation's parts and cards; `assistant::{no_model, check_scope, record_ask}` are the rows around it.
- **What stays in Kotlin.** Every answer a model writes: the gate (`gate::run_local`) is not yet connected to `ReaderProviders::run`, and an account's Explain-only wrapping, the menu's account entries and the OpenRouter list route wait with it (part 2, below, moves them). Compare, Study and the model settings moved in part 3, below. See the follow-ups below.
- **Dark-mode limits.** As in slice 7a, tasks live in each process. With the setting on and no account possible, conversations' answers are Rust's, so their stream and Stop are whole; the owner's background list shows only Rust's background tasks, and Kotlin's are listed by Kotlin alone.
- **Vectors.** `AskVectorsTest` (with the slice 0 flag) writes `tests/fixtures/assistant/ask.json`: for synthetic books (one read to Chapter 16 with notes, one of names, one not started, and eight drawn from `Random(2681)`), each question's subjects, terms, position, plan and passages, built views, the answer with no model, the brief, answers from good, partial and junk drafts (strict and not), failures and prose replies, each note explained, each word looked up with no model, the dictionary, a model, a busy or failing model and an empty reply, each person's view and each answer's conversation parts. Answers past the first books are kept as SHA-256 digests. `crates/wordperch-intelligence/tests/ask_vectors.rs` checks every one; a changed line fails it.
- **Conformance.** `suite/ask.rs` runs before `ai_accounts`: questions of every kind (people, a follow-up, each built view, a chapter ahead, `auto` and `source`, a missing note), every refusal (length, control characters, an over-long previous question, an empty note id, an account, a model by name, a missing book, signed out, untrusted `Origin`, 415), a highlight explained, words looked up every way and refused, a person counted and described, the same from a paired TV, conversations in Ask, Explain and Words mode answered (a built view, an account's refusal, a TV's Words), and the owner's background tasks. The comparison now masks a message's `elapsedMs`, the time its answer took. No `serve.py` rows were added.
- **Contract.** `readerAsk` and `displayAsk` declare `415` and `422`, which Kotlin already answered. The Dart client is unchanged.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `ask_vectors` and the domain's tests | Every vector matches, digests included (a changed line fails it); 151 tests in `wordperch-domain`, `wordperch-intelligence` and `wordperch-http` pass |
  | Kotlin alone (`--server kotlin --oidc`) | 170 of 170 scenarios before the rebase onto slice 8, 4,083 exchanges, fresh install 2 of 2; its 5 contract problems (`readerAsk` answering 415 and 422) are gone now that `readerAsk` and `displayAsk` declare both |
  | `--compare kotlin,rust --oidc`, `WORDPERCH_RUST_INTELLIGENCE=on` | 4,100 exchanges (with slice 8's), 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with the setting off | 4,100 exchanges (with slice 8's), 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | Kotlin child stopped with `SIGSTOP` | With the setting on, the front door answers Ask (9 ms), Word (3 ms), X-Ray's person view (2 ms) and the conversations at once |
  | `AskVectorsTest` locally; `tools/dev/rust-gate check` | Passed: format, boundaries, contract, Dart client, clippy, 492 tests, doctests, dependencies, workspace-hack; `fixture-parity` and `ContractCoverageTest` pass |

- **Follow-ups for S9.** Connect `gate::run_local` to `ReaderProviders::run` (the gate's `Provider` over `TaskRequest`/`TaskResult`), then run the pending phases through it: Ask's `Pending::finish`/`prose`, Explain's, Word's `define`/`translate`, X-Ray's description with its sealed offer, and a conversation's strict Ask as one task. Then lift the account forwarding in `ask.rs` and `ai.rs`, add the account entries to the model menu and the OpenRouter list route (`router::catalogue`), and port Compare, Study, study operations and `/me/intelligence`.

#### Ask, Word and X-Ray with a reader's account, built dark (slice 7b, part 2)

- **Built dark.** With `WORDPERCH_RUST_INTELLIGENCE=on` the front door now answers part 1's routes and the account routes of slice 7a also where readers can have accounts (a provider in `WORDPERCH_AI_PROVIDERS`, or readers' OpenCode on in Admin): Ask, Word, X-Ray's person view and its description, a conversation's messages, every conversation route that resolves an account, and the model menu. Only `WORDPERCH_LOCAL_OLLAMA_MODEL` still sends them to Kotlin. Unset or `off`, they are Kotlin's as before.
- **The gate, connected** (`wordperch_intelligence::gate`). `run_local` keeps its signature for Study. Beside it, `run_task(&Gated, &dyn Account, Call, TaskRequest, stream)` runs one `TaskRequest` through a reader's account as Kotlin's `runLocal`/`dispatchLocal` do: refused with the provider's `*_unavailable` where models don't run, `provider_grant_required` when the call's task isn't its choice's, then one task (or a step of the caller's, `Gated::current`, or a conversation's message, `Gated::link`) whose receipt is checked and written at `Receipt::sending`. A conversation's prose streams its text and reasoning onto the task. `Account` is the provider side; `Declaration::via` carries the harness's name (`Branding.via`, "OpenCode").
- **Account routes** (`providers::routes::AccountRoute`, Kotlin `AccountRoute` and `AccountRoutes.routes`): Claude (Haiku, the reader's plan, Explain-only, models from `claude_models`), Codex (when the operator's voice provider is built; the route's model, Explain-only, the models Codex listed for the reader) and OpenRouter through OpenCode (the operator's named model or Admin's free model, free terms, any model id in OpenRouter's form). An Explain-only route answers a study page's plain Explain (`StudySpec` mode `explain`, the meaning lens, at least one passage) by sending the passages joined as one explanation and returning it as one study item. `Accounts::routes` lists them for the front door.
- **The steps** (`assistant::models`, Kotlin `Intelligence.resolve`/`check`, `LocalChoice.picking`, `ContractTasks`):
  - `resolve` and `recheck`: an account named by `choice` or the reader's settings for the task, refused as Kotlin refuses it (`intelligence_account_required`, `provider_grant_required`, `intelligence_book_private`, `invalid_question`); `Choice::picking` takes a model the route accepts (up to 200 UTF-16 units).
  - `Runner::answer` (Ask's structured answer and an Explain, which sends only the first excerpt; X-Ray's description), `Runner::prose` (a conversation's prose answer, streamed) and `Runner::word` (Define, then Translate as its own operation, `Translate “w”`).
  - `finish`: an answer and its `openUi` through `wordperch_openui::answer` with the citations renumbered. Not strict (Ask's route, X-Ray), any failure but Stop falls back to the book's answer; strict (a conversation's Ask, one task), `openrouter_failed` and an ungrounded draft are `ai_answer_empty`, anything else ends the answer with its problem.
- **X-Ray's offer** (`assistant::offer`, Kotlin `StudyOperations.seal`): HMAC-SHA256 with a key made at start, over the JSON array `["xray", session, book, name, edition, href, end, profile, "account", preferences, privacy]`, in unpadded base64url. The session is the reader's grant (`id`, TV or not, digest). `GET` returns the offer; `POST` takes up only the offer this process would make now, and describes the person with a non-strict "Who is X?" (or "What is X?" for a place).
- **The menu** (`api/ai.rs`, Kotlin `AiTaskRoutes` and `AiModelCatalog.of`): each account route the reader may use, its status asked of its provider at once (connected, needs sign-in, offline), the models each route lists and, when OpenRouter is listed, OpenRouter's public list through `router::catalogue` (`WORDPERCH_OPENROUTER_MODELS_URL`), fetched once per process and cached six hours.
- **The front door** (`api/running.rs`): the routes the reader may use (`not_for`), the AI tasks, and the `gate::Library` of a request (the book's title through `withBook`, the reader's evidence by `check_scope`). `RUNS` is true: Rust runs models wherever it answers. Account forwarding in `api/ask.rs` and `api/ai.rs` is gone.
- **Tests on stand-ins only.** No agent program, engine, provider or account was used.
  - `tests/models.rs` with a scripted account: resolving as Kotlin resolves; Ask and Word as one task each through the gate, with the receipt, the task and what was sent; a conversation's prose streaming onto its task; free terms not accepted and a stopped server refused before anything is sent; a conversation's strict answer; an Explain-only route answering a study Explain as one item.
  - On the fake engine with scripted transcripts, one per provider: Claude's Explain-only route (`providers_claude.rs`), the operator's Codex route, which then lists the reader's models (`providers_codex.rs`), and a reader's OpenRouter key refused until they accept the free terms, then answering with "Free · OpenRouter" via OpenCode (`providers_opencode.rs`, with the testkit's OpenRouter stand-in).
  - `offer.rs` checks the seal against `tests/fixtures/crypto/agents.json`'s six HMAC vectors and the offer's binding.
- **Conformance.** `suite/ask_accounts.rs` runs after `ai_accounts`. The owner turns readers' OpenCode on; a signed-out reader's Ask with the account falls back to the book; the reader connects a `router.py` key; the menu lists the account; Ask (a person, a chapter, a picked model, a model the route can't take, a highlight explained), an account the reader doesn't have, Word, and a conversation's strict Ask, each refused for the free terms before anything is sent. Then the reader picks the account for X-Ray: the offer, nobody offered, a forged model and another name (`intelligence_conflict`), and the description with each server's own offer. Settings, key and Admin are put back. The proof is masked as a random token already is. No `serve.py` rows were added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-intelligence` | 121 tests pass: the 6 of `tests/models.rs`, one gate test per provider on the fake engine, the seal's 6 vectors |
  | `--compare kotlin,rust --oidc`, `WORDPERCH_RUST_INTELLIGENCE=on` | 4,138 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with the setting off | 4,138 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | Kotlin child stopped with `SIGSTOP`, switch on, readers' OpenCode on | The menu (2 ms), Ask with the account (14 ms), Word (9 ms) and X-Ray's offer (2 ms) answered at once |
  | `tools/dev/rust-gate check` | Pass: format, contract, Dart client, clippy, 504 tests, doctests, dependencies, workspace-hack. Kotlin alone (`--server kotlin --oidc`): 174 of 174 scenarios, 4,138 exchanges, fresh install 2 of 2, 0 contract problems |

- **For S9.**
  - Turn the switch on together with `intelligence-runs`: with it on and Kotlin still running models, both processes run agents and hold their own S26 locks.
  - X-Ray's offer key is per process, as Kotlin's is, and part 3's study tickets are sealed with it too, as Kotlin seals both with one `StudyOperations` key. An offer made by one process is never taken up by the other, which holds as long as both X-Ray routes move together.

#### Compare, Study and the model settings, built dark (slice 7b, part 3)

- **Built dark.** With `WORDPERCH_RUST_INTELLIGENCE=on` the front door answers these routes in `crates/wordperch-http/src/api/study_ops/`, accounts included, as part 2 does for Ask. `WORDPERCH_LOCAL_OLLAMA_MODEL` and `WORDPERCH_MODEL_COMPARISON=true` send them to Kotlin. Unset or `off`, they are Kotlin's as before. Since S9 `WORDPERCH_MODEL_COMPARISON` no longer sends them to Kotlin (see the cut-over).
  - `POST /books/{id}/study` and `/display/books/{id}/study`: a recap, explanation, quiz or progress page as NDJSON. A quiz is graded, resumed or restarted, and its record (`reader_study`) kept. Finishing a round emits `quiz.completed` with `correct` and `total`, once per round, as Kotlin's `planStudy` does.
  - The tickets, for the reader and their paired TV: `POST …/books/{id}/intelligence/{prepare,run,restore,save}`, `GET …/intelligence/operations/{id}` and `POST …/cancel`. `run` streams `{mode, preparing}` and then the page or Kotlin's error line (`accountProblem`).
  - `GET` and `PATCH /me/intelligence` and `GET /display/intelligence`: the settings, the reader's accounts as options (each as connected as its provider says), receipts, the book's privacy and totals. A change accepts `source`, `auto`, what a slot held before, or a connected account for a task its household path is qualified for (`supportsAccount`: OpenRouter for the six reading tasks, the operator's Codex for Explain). An account is never the default.
- **With an account** (`Library.modelChoice` and `finish`): `assistant::models::resolve` picks the account named by `choice` or the reader's settings for the task. A draft the account wrote for exactly that request before comes from the cache. Otherwise the first line is the preview, `preparing`, and the study set runs as one task through `gate::run_task` on the account's `AccountRoute` (`study::model::written`). The gate checks the reader, choice, passages and reach (`validate`) as it sends. The page is then built from the grounded set, checked again, committed with the Ask history (`Quiz me`, `Recap my reading`, `Explain a highlight`), and its draft kept. An account that can't answer never falls back to the passages: the stream ends with its refusal. A prepared request names the account, its recipient and who pays.
- **Compare.** Comparisons stay Kotlin's. With `WORDPERCH_MODEL_COMPARISON` unset, Kotlin refuses `compareTo` as stale, and so does Rust. With it set, Study is Kotlin's. S9 ported them.
- **The domain** (`wordperch_domain::intelligence::study`): Study's request and page, the guide that picks and quotes passages, the quality checks (`valid`, `authorized`), source-only questions and the quiz record (`StudyHistory`) with its grading, as pure rules over UTF-16.
- **The rest** (`wordperch_intelligence::study`):
  - `operations`: tickets keyed by reader and operation, at most 512 and 64 a reader (`local_provider_busy`), two minutes each. They are sealed with X-Ray's offer key (`assistant::offer::seal`). A ticket runs once, and a second run waits for the first one's page.
  - `store`: the quiz record, `quiz.completed`, and a saved paragraph as a note or a card, kept once.
  - `settings`: `/me/intelligence` read and changed.
  - `cache`: Kotlin's 48 reusable drafts (`studyCache`).
  - `model`: the study task, run through `gate::run_task` or `gate::run_local`.
- **Rate limits.** A ticket's state and cancel spend from the `pairing` bucket with the switch on or off, as Kotlin counts them in `display-pairing`. The front door puts its own count on the reply, Kotlin's too, and the conformance client counts them that way.
- **Signing out and clearing.** Sign-out ends the session's Rust tickets. `DELETE /me/ask-history` ends the reader's Rust tickets and drafts and deletes their unfinished `ai_operation` rows before it clears the history, as Kotlin's `clearStudyMemory` does.
- **Known differences.**
  - The gate settles a ticket's receipt `completed` as soon as the account answers. Kotlin leaves it open until the page is kept, then settles it `sources` when no line of the set was accepted.
  - Kotlin shows a provider's partial study set as it streams. Rust waits for the whole set.

  No comparison reaches either case: every account run there stops before anything is sent. S9 closed both.
- **Vectors.** `StudyVectorsTest` (with the slice 0 flag) writes `tests/fixtures/assistant/study.json`. It holds 82 study pages for synthetic books (16 with a model's blocks, 6 with a model's questions, 31 withheld) and 10 quiz records graded. `tests/study_vectors.rs` checks every one, through the wire and as digests.
- **Tests on stand-ins only.** `crates/wordperch-intelligence/tests/study.rs` runs on the real schema. It covers:
  - a ticket run once and followed, cancelled, expired, ended by session and book, and the per-reader limit;
  - a finished round's grades on its tickets;
  - the quiz record and its event;
  - a paragraph saved as a note and a card, and the refusals;
  - the settings with qualified and unqualified accounts;
  - a study set written through the gate by S7a's `Scripted` provider, and by a scripted account as one task with its receipt.
- **Conformance.** `suite/studying.rs` has three scenarios after `ask` and one after `ask_accounts`:
  - Study's recap, explanation (four lenses) and quiz: restarted, resumed, graded, graded again, then progress. Then every refusal: `compareTo`, an account, a model by name, a missing book, an untrusted `Origin`, signed out.
  - Tickets: prepared twice, run twice, restored, saved, a changed request, a quiz, cancelled (and untrusted), a missing ticket. A paired TV does the same, can't read the reader's ticket, and refuses the reader's cookie.
  - The settings: read, by book, a missing book, another reader's header, changed, stale, refused three ways, untrusted, signed out.
  - With the reader's OpenRouter account: signed out, then connected. The account is listed and refused as the default. It is chosen for recap, quiz and Explain, then asked by setting and by `choice`, each refused for the free terms in the stream. An account the reader doesn't have is refused, and a prepared request names the account, runs into the refusal and can't be restored.
  - `post_stream` records an NDJSON reply's lines.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `study_vectors`, `tests/study.rs` and the crates' tests | Every vector matches, digests included; the 8 tests of `tests/study.rs` pass; 516 tests in the workspace |
  | Kotlin alone (`--server kotlin --oidc`) | 178 of 178 scenarios, 4,240 exchanges, fresh install 2 of 2, 0 contract problems |
  | `--compare kotlin,rust --oidc`, `WORDPERCH_RUST_INTELLIGENCE=on` | 4,240 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with it off | 4,240 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences. A first run had one difference in `/mcp`'s highlight order: two notes the export scenario wrote within one second in one install and across a second in the other. The rerun had none |
  | `WORDPERCH_RUST_ROUTES=off` | 4,240 exchanges, 0 differences, 0 contract problems (a ticket's state and cancel now always pass through Rust to be counted) |
  | Kotlin child stopped with `SIGSTOP` | With the switch on: `GET /me/intelligence` (13 ms), `/study` (7 ms), prepare (3 ms), run (5 ms) and the ticket's state (under 1 ms) answered at once |
  | `tools/dev/rust-gate check`, `fixture-parity`, `StudyVectorsTest` | Pass: format, boundaries, contract, Dart client, clippy, 516 tests, doctests, dependencies, workspace-hack; `fixture-parity` (now with `StudyVectorsTest` and `study_vectors`) passes. The server half of `tests/integration/study_home.py` (`saved_study`) passes on Kotlin and on Rust with the switch on; its browser half needs Playwright, which the workstation lacks, and `apple_study.py` needs the Mac |

- **For S9.**
  - Turn the switch on with `intelligence-runs`.
  - Give the gate a ticket mode that leaves the receipt open until the page is kept, and stream an account's partial study sets.
  - Port comparisons (`WORDPERCH_MODEL_COMPARISON`): the second model, its cost and confirmation are already in the ticket.
  - Add a hook so Kotlin's `DELETE /me/books/{id}` and `DELETE /me` end Rust's tickets and drafts, or move those deletes.
  - Remove Kotlin's routes.

#### Talk, built dark (slice 8)

- **Built dark.** With `WORDPERCH_RUST_INTELLIGENCE=on` and no `WORDPERCH_LOCAL_OLLAMA_MODEL`, the front door answers `GET /api/v2/me/voice` and makes the upgrade of `/api/v2/me/voice/live` itself (`crates/wordperch-http/src/api/voice/`). Unset or `off`, both go to Kotlin as before, and the upgrade is joined to Kotlin's byte for byte. A request with `Authorization`, an API key in the reader's cookie, a library Kotlin couldn't be asked about and a request that isn't an upgrade Rust can make are Kotlin's too.
- **The socket.** It isn't in the contract's paths, as M1 decided for realtime channels. It is described by `voiceLive` in `x-wordperch-websockets` (`wordperch_api::operations::me::SOCKETS`), with the client's and the server's messages as schemas, and is unchanged. axum's `ws` (tokio-tungstenite, no TLS) runs it with Ktor's settings from `Main.kt`:
  - a ping every 15 s carrying `[ping <64 hex digits> ping]`; with no matching pong within 30 s, the socket closes `1011 Ping timeout`;
  - frames and messages of at most 64 KiB, a larger one closing it `1009 Frame is too big: N`;
  - the server's frames unmasked, the client's taken masked or not.

  The session runs Kotlin's order. It closes `1008 untrusted_origin` before reading anything from another site, then sends `denied` and closes `1008` with the code: for no cookie, library or voice, a session that no longer signs in, or a refusal (`codex_operator_only`, `codex_voice_off`). Then come the first frame within 10 s (`invalid_question`), the passage, the receipt, the voice and the task.
- **The passage fence** (`voice::passage`, Kotlin `voicePassage`): the reader signs in again, the place must be an `href` of 1 to 512 characters and an offset of 0 to 50,000,000, and the book's title comes from `withBook`. Refused next: a book kept private from AI (`book_private`), one with no edition (`book_not_prepared`), and a place outside the passages `read_scope` gives at the reader's confirmed reach (`passage_out_of_reach`). The voice gets that passage with up to two before it, the last 4,000 UTF-16 units.
- **Codex App Server** (`providers::codex::realtime`, Kotlin `CodexRealtime`): the same JSON-RPC lines over standard input and output of `codex -c cli_auth_credentials_store="file" -c web_search="disabled" -c features.shell_tool=false app-server --listen stdio://`. It runs as one Codex step through slice 6's `CodexProvider::step` (`CodexProvider::voice`), in a container through `wordperch-agents`, with the reader's step lock held until the session closes.
  - The steps: `initialize`, then `account/read`, which must be a ChatGPT sign-in (`signed_out` or `account` otherwise), then an ephemeral read-only `thread/start` with no tools, then `thread/realtime/start` (v3, audio out, the passage as its only context, client-managed handoffs), then 30 s for `started`.
  - Speech goes in as `appendAudio` (2 to 24,000 bytes, even), a typed question as `appendText`. Transcripts, 24 kHz mono speech and `closed` or `error` come back.
  - A refused sign-in marks the reader's slot `needs_relink`. Closing stops the session, closes App Server's input, gives it 10 s and writes any refresh back by compare-and-swap.
- **The session, its task and its receipt** (`voice::session::talk`, Kotlin `VoiceSocket`):
  - The receipt is `voice`, `ChatGPT voice`, `codex`, `allowance`. A limit refuses with "You've reached your AI limit for now.". A voice that doesn't start is refused (`signed_out`) or withdrawn (`codex_voice_unavailable`).
  - The task is a Talk task with the voice's provider (`account:codex`, `CG`, your plan, sent to OpenAI). Activity's Stop ends the session (`Handle::set_running`, now public).
  - The loop has Kotlin's whole-second timers: 30 s listening windows, 180 s idle and 900 s at most. While listening is off or muted, speech and answers are dropped.
  - The end: `ended` with the reason and seconds, then `1000 ended`. The task ends done, stopped or failed with `codex_voice_dropped`, and the receipt completes.
- **What stays Kotlin's after the first frame.** A session about a lent book, one whose passage Kotlin's own exception refuses (`LibraryFailure`, a block outside its text) and an opening whose `offset` is an object or a list are opened again on Kotlin (`relay`). Rust replays the reader's headers and first frame over a loopback WebSocket, then passes frames both ways, Kotlin's close included. Nothing has been sent to the reader by then. S9 removed the relay: Rust answers all of these itself.
- **Known differences (R14).**
  - A close the reader starts is answered by tungstenite with their own code and no reason, where Ktor answers its reason or `1000 OK`.
  - A fragmented message over 64 KiB is closed `Frame is too big: N`, without Ktor's `. Max size is 65536`.
  - A failure of the server's own (the database, a task that can't start) closes `1011` with no reason, where Kotlin's handler would throw.

  Browsers never fragment, and none of these reaches a reader's screen.
- **Tests on stand-ins only.** No program, engine, account or OpenAI host was used.
  - `crates/wordperch-intelligence/tests/voice.rs` runs the session on the fake engine with scripted App Server transcripts:
    - a spoken question heard, answered and played, the packets App Server reads, the receipt, the task and no volume left;
    - speech outside a window, cancel and a typed question;
    - a revoked sign-in that drops the session and marks the slot;
    - Activity's Stop;
    - a listening window that closes unheard, and an idle end;
    - a signed-out and an API-key account refused before anything is sent;
    - the refusals, and the fence on the real schema.
  - `api/voice/socket.rs` drives the socket over loopback with a tungstenite client: the pings, an unanswered one, and a frame over 64 KiB.
- **Conformance.** `suite/voice.rs`, after the AI accounts. No comparison lists Codex, so no reader has a voice there.
  - `GET /me/voice`: a reader is told `codex_voice_unavailable`. Then come the signed-out, forged and TV refusals and an API key.
  - The socket: another site's page and none closed `1008 untrusted_origin`. Nobody, a forged cookie, a TV and a reader without a voice, each with an opening frame, get `denied` and `1008`. An API key's upgrade goes to Kotlin, which refuses it `401`. A plain `GET` (Ktor's `400`) isn't compared, because the contract doesn't declare it.
- **Results.**

  | Check | Result |
  | --- | --- |
  | The workspace (`nextest --workspace`) | 483 passed; Talk's 8 session tests, 2 socket tests and 4 unit tests among them |
  | Kotlin alone (`--server kotlin --oidc`) | The two new scenarios pass on Kotlin, 0 contract problems |
  | `--compare kotlin,rust --oidc`, `WORDPERCH_RUST_INTELLIGENCE=on` | 3,994 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with it off | 3,994 exchanges, 0 differences, 0 contract problems; fresh pair 0 differences |
  | Kotlin child stopped with `SIGSTOP`, switch on | `GET /me/voice` answered in 12 ms; the socket's `denied` and `1008`, and another site's `1008 untrusted_origin`, at once |
  | `tools/dev/rust-gate check` | Pass |

- **For S9.**
  - Turn the switch on together with `intelligence-runs`, so Kotlin's voice (`ctx.codexVoice`) no longer runs agents beside Rust's. The Codex step lock (S26) is per process: a Kotlin Explain and a Rust voice could otherwise share one reader's volume.
  - The relay stays for lent books until loans' `withBook` moves (done in S9).
  - Rust's sweep at start ends a Talk task the last run left running, as Kotlin's does.
  - A voice receipt left `started` by a crash stays as Kotlin leaves it.

#### The cut-over (slice 9)

- **On by default.** `WORDPERCH_RUST_INTELLIGENCE` is on unless it is `off`, the rollback; any other value still refuses to start. `WORDPERCH_RUST_ROUTES=off` still gives every route to Kotlin, and `WORDPERCH_LOCAL_OLLAMA_MODEL` still keeps Intelligence in Kotlin. Every route slices 1 to 8 built dark is now live, comparisons included, and the front door answers the voice WebSocket upgrade itself, every session to its end.
- **Kotlin runs no Intelligence.** While the front door runs Intelligence (`ApiConfig::runs_intelligence`: on, no local model), it gives the Kotlin child `ai-sweep`, `device-code` and `intelligence-runs` in `WORDPERCH_KOTLIN_OFF`. `WORDPERCH_FRONT_DOOR_URL` is already set whenever Rust answers its routes. With the setting off, a local model or every route Kotlin's, the child gets none of the three and runs as before.
- **Before the Kotlin child starts** (`api::Startup::before_kotlin`, only while Rust runs Intelligence):
  1. the AI tasks the last start left queued or running are marked failed (`server_restarted`);
  2. the agent host is built with `AgentHost::system_swept`, which first removes every container labelled `dev.wordperch.agent` (`AgentRuntime::sweep`, slice 5's order), then starts the image updates (after 2 minutes, then every 5) and the proxies' 30-second supervision, as Kotlin did. With no rootless engine nothing is asked or removed. A refused setting (`WORDPERCH_AGENT_UPDATES`, `WORDPERCH_AGENT_OPEN_WEB`) is logged, and the routes build the host when asked, without a sweep.

  Kotlin never sweeps under `intelligence-runs`. If the task sweep can't run before Kotlin (an interrupted upgrade Kotlin must finish first, a failure), it runs once when Rust's task store is first made, before Rust starts any task.
- **Kotlin's `intelligence-runs`, finished.** Beside slice 0's refusals, an AI sign-in, QR handoff or redeem that still reaches Kotlin (an API key in the reader's cookie, a switch under way) is refused with the provider's `*_unavailable` (503) before the provider hears of it. A voice session is denied `codex_voice_unavailable` before its passage is read, with no receipt, task or App Server (`ServerContext.runsIntelligence`). `AiSignInRoutesTest.withIntelligenceRunsOffNoSignInOrHandoffStartsHere` and `CodexVoiceTest.withIntelligenceRunsOffNoVoiceSessionStartsHere` prove both.
- **Study's last items** (part 3's known differences and its list for S9):
  - **Deletes.** The front door's loopback listener answers `POST /internal/forget-study` (`{"reader", "book"?}`, the internal secret, `204`). It ends the reader's Rust tickets and drafts, for one book or all, and deletes their unfinished `ai_operation` rows. Under `intelligence-runs`, Kotlin's `DELETE /me/books/{id}` and `DELETE /me` call it after clearing their own memory (`frontdoor/RustStudy.kt`); a failed call fails the delete, and a child under the switch without `WORDPERCH_FRONT_DOOR_URL` refuses to start.
  - **Receipt timing.** `gate::Call::study` names the ticket a call runs for. The gate then records the receipt and marks the ticket dispatched, but leaves the receipt open: the page settles it `completed` when it is kept, or `sources` when none of the set was accepted, and a failed or stopped run settles it as it ends, as Kotlin's `runStudy` does.
  - **Partial sets.** A run and `/study` stream the study set as the account writes it (`task.progress`, `model::partial`): each partial with more of the model's blocks is checked against the reader's scope and the ticket again and written as a `preparing` line, in order, before the last line. No account provider reports progress in Kotlin either, so today's streams are the same.
  - **Compare.** `compareTo` is Rust's. With `WORDPERCH_MODEL_COMPARISON` it must name a live ticket of the reader's for an explanation or recap that an account or local model answered, from the same book, edition, sources and reach. The second model is priced (`gate::quote`, Kotlin's `SpendConsents.quote`) where consent is needed, confirmed, and named in its receipt's `compares`. Without the setting it is stale, as in Kotlin.
  - **Contract.** `/study` and the ticket routes now declare the `413`, `415` and `422` Kotlin sends (prepare and study all three, save, restore and run `413` and `415`), for the reader and the paired TV.
- **Talk without the relay.** A lent book's session opens through the lender's access (`book::talk_series_name`, sharing prepare's `withLoan` port, `access::lent_copy`): the borrower's age limit, the lender's account (ending the loan when it can no longer open the book), then both readers still signed in. Where Kotlin's handler threw (an `offset` that is an object or a list, the library failing, a block outside its text), the session ends without a close frame, as Ktor's did. `api/voice/relay.rs` is gone, and no voice session reaches Kotlin while Rust runs Intelligence.
- **Tests on stand-ins only.** No agent program, engine, provider or account was used.
  - `wordperch-agents/tests/runtime.rs`: on the fake engine, as Podman and as Docker, a container the last start left is removed by `system_swept`, and with no engine found no engine is asked anything.
  - `wordperch-server`: the child's `WORDPERCH_KOTLIN_OFF` with Intelligence on and off and with every route Kotlin's.
  - `tests/integration/intelligence_frozen.py` starts a front door with the setting unset and reads the Kotlin child's environment. It then stops the child (`SIGSTOP`) and checks that a conversation is answered, the task stream carries the answer, Stop answers and the owner's agent runtime is shown, each at once.
  - `wordperch-http`: `/internal/forget-study` by book and by reader, its secret and a bad body; a study stream's partial lines in order before the last, a refusal last, and none after a server failure; a comparison's question; a session that ends without a close.
  - `wordperch-intelligence/tests/study.rs`: a ticket's receipt left open by the gate, an account's partial sets grounded, and a comparison priced, refused until confirmed and named on its receipt.
  - `FrontDoorTest.withIntelligenceRunsOffDeletesForgetTheFrontDoorsStudy`: the switch's address and secret, and both deletes calling the front door, a failure failing the delete.
  - The `/mcp` export scenario writes its highlights a second apart, so the two installs order them alike.
  - `flutter_study.py` and `flutter_voice.py` failed on `main` since the Flutter move (#254), on Kotlin too: the Notebook's quiz record now sends `{"mode": "progress", "resumeOnly": false}`, which the script counted as a study request, and the script's `dropped` frame lacked the `code` and `reason` the generated client requires, so it was ignored. Both scripts are fixed; the product was right.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-agents` (fake engine), `wordperch-server`, `wordperch-http`, `wordperch-intelligence` | The start-up sweep on Podman and Docker and with no engine; the child's switches; 35 `wordperch-http` tests and 147 in `wordperch-intelligence`, `wordperch-server` and `wordperch-conformance` pass, `tests/study.rs`'s 11 among them |
  | `AiSignInRoutesTest`, `CodexVoiceTest`, `FrontDoorTest`, `IntelligenceAccessTest`, `ContractCoverageTest` | 6, 6, 31, 20 and 3 tests pass |
  | `--compare kotlin,rust --oidc`, the setting unset (on) | 4,240 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same with `WORDPERCH_RUST_INTELLIGENCE=off`, and with `WORDPERCH_RUST_ROUTES=off` | 4,240 exchanges, 0 differences, 0 contract problems each; fresh pairs 28 exchanges, 0 differences |
  | Kotlin alone (`--server kotlin --oidc`) | 178 of 178 scenarios, 4,240 exchanges, fresh install 2 of 2, 0 contract problems |
  | `intelligence_frozen.py` | Passes: the child has the three switches and `WORDPERCH_FRONT_DOOR_URL`; with it stopped, the conversation, the stream, Stop and the runtime view answered at once |
  | `WORDPERCH_TEST_SERVER=rust`: `flutter_study`, `flutter_voice`, `flutter_chats`, `flutter_model_menu`, `flutter_spending`, `flutter_usage`, `flutter_receipt`, `flutter_accounts`, `flutter_activity`, `flutter_book_ask` | Pass in Chromium and WebKit |
  | `study_home.py`'s server half (`saved_study`, with and without a saved place) on the Rust front door | Pass. Its browser walkthrough needs the KMP reader retired in #254, so it can't run on `main` |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 525 tests, doctests, dependencies, workspace-hack |

### Plugins (M9)

M9 moves the plugin host, `/api/v2/admin/plugins`, the plugin routes, plugin views, hooks, metadata sources and reading assistants to the front door as WebAssembly components (see [Plugins become WebAssembly components](#plugins-become-webassembly-components) and the [shared-state audit](rust-server-shared-state.md#plugins-m9)). Kotlin keeps loading JARs until the cut-over.

#### Foundations (slice 0)

No route moves in slice 0. It settles the toolchain (R3, R4) and gives the later slices the contract, vectors and stand-ins they build on.

- **Kotlin's `plugins` switch** (`WORDPERCH_KOTLIN_OFF`). With it set, Kotlin builds no `PluginHost`: it loads, watches and runs no plugin, creates no plugins folder, serves no plugin route and lists no plugin assistant. Kotlin refuses to start with `plugins` but not `automations`, since its delivery round would then fail every plugin hook while the front door runs them. The front door doesn't set it yet. `FrontDoorTest.thePluginsSwitchNeedsTheWholeAutomationRound` and `…withPluginsOffNoPluginHostIsBuilt` prove it.
- **The contract** (`plugins/wit`, package `wordperch:plugin@2.0.0`). `plugin.wit` is the source of truth for the host and every guest: the shared `types`; the imports `log`, `clock`, `settings`, `storage`, `reader-storage`, `http` (the host makes every request; a refusal is `http-error.refused`) and `library`; the exports `plugin` (start returns the contributions: endpoints, views, hooks, metadata sources, reading assistants, schedules), `endpoints`, `views`, `hooks`, `metadata`, `assistants` and `schedules`. View trees, settings and bodies cross as JSON text, so their shapes stay Kotlin's. World `wordperch-plugin` is what a package implements; world `fixture` adds the test-only `testing` import (`sleep`). `library-provider.wit` (the library contract's 15 operations) and `provider.wit` (an Intelligence provider's declaration, models and run) are test-only worlds for the contract fixtures. A component imports only the interfaces it uses, but it must export all seven: the SDK will supply empty ones.
- **wasmtime 51.0.2** in `wordperch-plugins` only (`xtask deps-check`), without default features: `async`, `component-model`, `cranelift`, `runtime`, `std`. No cache, `wat`, pooling allocator or WASI. `wordperch_plugins::engine::config()` turns on the component model, epoch interruption and fuel; `engine::compile` is `Component::new` from bytes. `wordperch_plugins::bindings` is `bindgen!` over `plugin.wit` with every import `async | trappable` and every export `async`. wasmtime's tree (cranelift, pulley, wasmparser) stays out of `workspace-hack`: `wordperch-plugins` is a traversal exclusion in `.config/hakari.toml`, as the testkit and xtask are.
- **R3 settled.** The bindings compile under the workspace's `unsafe_code = "deny"` with no `allow`: rustc doesn't report the lint inside an external proc macro's expansion, and the crate has no unsafe of its own. There is no precompiled cache (`Component::deserialize` is unsafe), so a component is compiled when it loads.
- **R4 settled.** wit-bindgen 0.57.1 (wit-component 0.247) and `wasm-tools component new` 1.262 make components that wasmtime 51 (wasmparser 0.263) loads and runs. `crates/wordperch-plugins/tests/probe.rs` starts the probe fixture through the bindings and calls its endpoint as a reader and as the owner: records, options, lists, tuples, enums, results and an error string cross both ways, under fuel and an epoch deadline.
- **Guests** (`plugins/Cargo.toml`, a workspace of its own outside the server's: the root `Cargo.toml` excludes `plugins`). wit-bindgen `=0.57.1` without default features (`macros`, `realloc`); release builds for size with LTO, one codegen unit and `panic = "abort"`. `tools/dev/rust-gate` runs `cargo deny` on it too (`guest-dependencies`). Fixtures are built with the pinned nixpkgs rustc 1.99 for `wasm32-unknown-unknown` (the development toolchain has no Wasm target), made components with the `wordperch-plugin` custom section (the package's `plugin.json`) and recorded in `SHA256SUMS`; since slice 1 that is `nix build .#plugin-fixtures` and the `wordperch-plugin pack` command, which replaced slice 0's `wasm-tools component new` and `section.py`. Each fixture's test checks the committed bytes against `SHA256SUMS`, and fixtures are committed so normal builds never need the Wasm toolchain. Slice 0 had one: `probe` (`GET ping/{name}`).
- **Vectors**, written by Kotlin. Every test checks its file byte for byte and rewrites it only with `-Pwordperch.test.writePluginVectors=true`. `./tools/verify fixture-parity` runs both tests.

  | Test | File | What it holds |
  | --- | --- | --- |
  | `PluginVectorsTest` | `tests/fixtures/plugins/views.json` | View trees as the routes send them (every part, the limits and interactive trees) and the problems Kotlin finds in each |
  | `PluginVectorsTest` | `tests/fixtures/plugins/wire.json` | Admin's plugin, list and problem shapes, registry lists and listings, readers' plugins, suggestions, version order and the `granted_json` and `settings_json` rows |
  | `PluginVectorsTest` | `tests/fixtures/crypto/plugin-signatures.json` | What the JDK's ed25519 accepts for package signatures with RFC 8032's published test key |
  | `OpenLibraryVectorsTest` | `tests/fixtures/plugins/openlibrary/cases.json` | Ten book queries against the synthetic recorded responses in `openlibrary/responses/`: the URL and headers Open Library is asked with, the cache row, the candidates, the log and the book-facts view |

  What they show, which changes the inventory:
  - Kotlin's responses use ktor's `DefaultJson`, which **writes defaults and nulls** (`"style": "BODY"`, `"footnote": null`, `"problem": null`). The Rust types must write them too, not skip them.
  - Kotlin writes a double as Java does (`1.0E-7`, `0.0`, `1.0`); serde_json writes `1e-7`. A view's numbers need Kotlin's form.
  - The JDK accepts a 65-byte signature (it ignores the trailing byte) and the all-identity key with R the identity and S zero; it refuses a non-canonical S, an order-2 key and a 63-byte signature. A digest in capitals verifies because the message lowercases it. ring's signature for the valid case is byte for byte the JDK's. The port decides per case whether to keep or tighten each, and documents it.
  - Kotlin's Open Library plugin caches a `200` that isn't JSON before parsing it, so that book's lookups fail for the cache's 30 days. The Rust port should cache only a parsed answer.
- **The registry stand-in** (`wordperch_testkit::registry`). `Registry::start(entries)` serves a signed index and packages on loopback; `Entry::new(id, version, bytes)` with `Signing::{Registry, Foreign, Flipped, Unsigned}` and `Serving::{Exact, Tampered, Redirect, Missing}`; `set_entries`, `set_index` (a broken or missing index), `requests()`, `public_key()`, `key_id()` and `signature(sha256)`. Its key is RFC 8032's test key, checked against `plugin-signatures.json`. Kotlin's host accepts only `https` registries in production, so conformance can't point it here; the stand-in serves the Rust host's own tests.
- **Conformance helpers.** `serve.py` lists each plugin fixture's builds in the descriptor (`plugin_fixtures`: the JAR from `:plugins:testing:<name>:jar`, the component from `plugins/fixtures/<name>`), and `Context::plugin_package(name)` returns the one the server installs with its media type. Scenarios whose names start with `suite::plugins::PLUGIN` ("a plugin") mask only what the two packages change (`compare::plugin_package`): a plugin's `file` and `sha256`, `api`, `pluginApi`, `retainedAfterUnload` and the version in "this server has 1.13.".
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-plugins`, `wordperch-testkit`, `wordperch-conformance` | 20 tests pass: the probe end to end and its imports, the registry stand-in against `plugin-signatures.json`, the plugin masks |
  | `FrontDoorTest`, `PluginVectorsTest`, `:plugins:open-library:test` | 33 and 3 tests pass; Open Library's checks its 10 cases |
  | `plugins/fixtures/build --check` | The rebuilt probe matches `SHA256SUMS` |
  | `./tools/verify fixture-parity` | Pass |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 530 tests, doctests, dependencies, guest dependencies, workspace-hack |

#### The plugin SDK (slice 1)

What a plugin author, and every later slice's fixture, builds with. Nothing in the server changes; `plugins/wit` doesn't change either.

- **`wordperch-plugin`** (`plugins/sdk/rust`, in the guests' workspace). A plugin is a type with `Default` that implements `Plugin`; `wordperch_plugin::export!(Type)` makes it the component's exports. Only `start` is required: every other method has the empty answer the host expects (`handle` refuses with "no handler for GET x", `render` and `act` show nothing, `deliver` fails without retry "The plugin has no hook h.", `lookup` finds nothing, assistants aren't ready, `tick` succeeds), so a component always exports all seven interfaces. The imports are plain modules (`log`, `clock`, `settings`, `storage`, `reader_storage`, `http`, `library`, and `testing` with the `fixture` feature); a component imports only those it calls. `Contributions::default()` and its builders (`endpoint`, `routes`, `view`, `hook`, `metadata_source`, `reading_assistant`, `schedule`), `contribution_problems(manifest, contributions)` (Kotlin's `contribute` refusals), `Router` (`get`, `post`, `put`, `delete`, `endpoints`, `handle`, `match_path`), `Request` and `Response` helpers, and `manifest::{Manifest, check}` (Kotlin's and the kit's texts).
- **Views** (`ViewNode`, `wordperch_plugin::view_limits`). Builders for every part, `to_json` written as ktor's `DefaultJson` writes it (Kotlin's field order, defaults and nulls written, a double as Java writes it) and `problems(actions)`, Kotlin's `ViewNode.problems` run in the guest, with UTF-16 lengths and Kotlin's blanks. `tests/views.rs` reads every tree in `tests/fixtures/plugins/views.json` and writes it back byte for byte with the same problems.
- **The test host** (`wordperch_plugin::test_host`, native only). `TestHost::new(manifest)` runs a plugin's exports as the server calls them, with one instance per caller (the plugin, the owner, each reader), started lazily and checked as the host checks contributions. It has fake settings, storage (Kotlin's key and size limits), reader storage under `reader/<id>/`, books, a clock that starts at 1,700,000,000 and only moves when set, and `Recorded` HTTP answers with slice 2's rules, in its order and with its texts: a URL with a host, `https` only, no credentials, a host covered by a `network:` grant ("The owner has not granted 'network:host'."), none of the headers the server sets, at most 1 MiB out and 4 MiB in, then the plugin's headers, `Content-Type` and a `WordPerch-plugin/<id>` User-Agent. Storage and reader storage answer as slice 2's imports do (an invalid key finds nothing, "This call has no reader, so it has no reader storage."). The SDK has no URL parser, so a malformed address may be refused for another reason than WHATWG's parser gives. `call(caller, method, "path?query")` routes like the server (`CallError::{NotFound, OwnerRequired, Failed}`). An import the manifest doesn't grant panics with the server's trap text ("The owner has not granted 'storage'."). `logs()`, `sent()`, `storage()` and `sleeps()` show what happened.
- **`wordperch-plugin`, the command** (`plugins/sdk/cli`). `pack [--fixture] [--unchecked] <module.wasm> <plugin.json> <out.wasm>` turns a core module into a component (wit-component 0.247, the encoder `wasm-tools component new` uses) and appends `plugin.json` as the `wordperch-plugin` custom section; packing the probe's module gives the committed probe byte for byte. `--unchecked` writes a package the server will refuse, and says why, for fixtures that test the refusal. `check [--fixture] <package.wasm>` refuses what the host refuses (not a component, no section or two, a manifest the server rejects, an import outside the API, a missing export) and prints the kit's advice. `keygen <file>` and `sign [--any-file] <key> <package>` read and write `tools/plugins/SignPluginPackage.java`'s key files and print the same index lines. With RFC 8032's key the signature is the JDK's; with keys made by either tool the two print identical lines. It checks its own output under slice 3's rules (64 bytes, no small-order key), and `tests/fixtures/crypto/plugin-sign-output.txt` holds what it prints for the vector package: its own test reproduces that file, and `crates/wordperch-plugins/tests/signing.rs` verifies it with `signing::{decode_key, key_id, verify}`.
- **Fixtures built by Nix.** `nix build .#plugin-fixtures` (`tools/dev/rust-flake plugins` stages the inputs) builds the command and every fixture in the Nix sandbox with plain nixpkgs (rustc 1.99, wasm-ld from LLD 21), with crates from `plugins/Cargo.lock`, and packs each fixture with `pack --fixture`. A fixture the server must refuse lists `--unchecked` in its `pack-flags` file (`host-foreign`). `plugins/fixtures/build` copies the result in, and `build --check` compares it with `SHA256SUMS`. `section.py` and `wasm-tools` are gone. Slice 2's `host-lab` (62,148 bytes) and `host-foreign` (38,253 bytes) are built the same way, from their own sources, unchanged but for formatting; they stay on raw wit-bindgen, since they test the host without the SDK. The probe's bytes changed (49,864 bytes; the old build embedded the host's registry paths), and so did its formatting, now that the gate formats the guests. New fixture: `minimal`, an SDK plugin that writes only `start` (38,640 bytes). `crates/wordperch-plugins/tests/sdk.rs` loads it in wasmtime and calls every export, so the SDK's empty answers are what the host gets. It imports only `log` and `types`.
- **The gate.** `guests` runs format, clippy and tests on the guests' workspace. `guest-packages` runs `plugins/fixtures/build --check`, except on builders in rustup mode.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Guests' workspace (`cargo test --workspace`) | 31 tests pass: views against `views.json`, the manifest rules, the test host (a counter plugin, ungranted imports, HTTP refusals with slice 2's texts, callers, reader storage), the signature vectors as `rustAccepts` records, Java's key files, packing the probe byte for byte, the refusals of `check` and the host's two fixtures judged as the host judges them |
  | `wordperch-plugins` | 48 tests pass after slice 2, with `sdk.rs` (the minimal fixture's every export) and the sign command's output under `signing::verify`, and slice 2's host tests on the Nix-built `host-lab` and `host-foreign` |
  | `SignPluginPackage.java` beside `wordperch-plugin` | Identical `sign` lines for the probe with a key from each tool's `keygen` |
  | `plugins/fixtures/build --check` | All four rebuilt fixtures match `SHA256SUMS` |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 576 tests (on top of slice 2), doctests, dependencies, guest dependencies, guests, guest packages, workspace-hack |

#### The host (slice 2)

Built dark: only `WORDPERCH_RUST_PLUGINS=on` constructs it (slice 7c), and no plugin route uses it until slice 6.

- **The host** (`wordperch_plugins::Host`), Kotlin's `PluginHost` ported. `Host::new(folder, Services, Options)` creates the folder and its `.incoming`; `reconcile`, `list`, `info`, `install(bytes)`, `inspect(bytes)`, `approve(id, permissions)` (exactly the requested set), `set_enabled`, `configure(id, values)` (in order; an empty value clears one), `uninstall(id, keep_data)`, `watch` (a 2 s poll; a file must be unchanged for 750 ms), `close`, `running()`, `plugin(id)`, `granted(id)` and `changes()` (a counter that moves after each pass). Every status, blocker and problem text is Kotlin's: "Set … first.", "Could not start: …" (cut to 500), "Another file already provides '…'.", "Approve the exact permissions the plugin requests.", the settings refusals. `PluginInfo` is `wordperch_api`'s, with `permissions`, `granted` and `settings` always written as Kotlin writes them. The folder holds `<id>.wasm`; `install` replaces any other file of the same id. Kotlin's `.runtime` copies aren't needed: components are compiled from bytes (in a blocking task) and cached by digest, so a pass doesn't compile an unchanged file again.
- **Leftover JARs (D3).** A `*.jar` is never opened. It is listed as `FAILED` with id = the file's stem, name and file = its file name, and the problem "Built for the Java plugin system. Install its WebAssembly version.", unless a WebAssembly plugin has taken that id, when it is left on disk for a rollback and not listed. `uninstall` removes a listed one.
- **Packages** (`package::read`): the size (64 MiB), the component preamble ("This is a WebAssembly module, not a component." for a core module), exactly one `wordperch-plugin` section of at most 64 KiB, the manifest (`manifest::Manifest`, Kotlin's patterns and texts for API 2.0, a `main` refused), the compile, imports only from the `wordperch-plugin` world ("The plugin imports …, which is not part of the WordPerch plugin API."), and all seven exports. `package::manifest` is the same checks without compiling; `package::with_manifest` rewrites the section, for tests.
- **Contributions** (`contributions::check`): `start`'s list is checked as a whole with `contribute`'s rules and texts (permissions per extension point, endpoint paths, view ids and actions, known events and their `events:<kind>` grants, no repeats, schedules at most once a second). One problem fails the plugin with "Could not start: <problem>". Kotlin let a plugin catch a refused hook and run without it; here the plugin doesn't start, as `plugin.wit` says.
- **Instances** (`running::Running`). One `InstancePre` per plugin version; one instance per (plugin, `Caller`): `Owner`, `Reader(id)` (a display passes its reader, D4) or `Plugin` (schedules, metadata lookups). Each is started with `start` on first use. Typed calls: `handle`, `render`, `act`, `deliver`, `lookup`, `ready`, `study_question`, `chapter_summary`, `tick`, each with a deadline (`CALL_TIMEOUT` 30 s, `RENDER_TIMEOUT` 5 s, `LOOKUP_TIMEOUT` 15 s). The request's caller is set from the `Caller`, so the instance and the request can't disagree. `CallError::Timeout` (504 `plugin_timeout`), `Failed` (502 `plugin_failed`; a trap, a start failure or the plugin's own error) or `Unavailable` (stopping). At most 32 instances per plugin (the least recently used is stopped and the log says so, R8) and 10 idle minutes. An upgrade starts a new `Running`; calls holding the old one finish on the old code.
- **Limits.** The epoch ticks every 10 ms; each call's store yields to tokio at every tick and traps past its deadline, and the whole call, host imports included, is also under a tokio timeout of the same length (R7). A call that traps, times out or runs out of fuel drops its instance; the caller's next call gets a fresh one and other callers' instances are untouched. Fuel is 10^10 per call (the ignored `timings` test measured 10^8 of a tight loop in 5 ms, so about half a second of CPU). Memory is 16 MiB per instance (`WORDPERCH_PLUGIN_MEMORY_MB`, 1 to 256, read by `Options::from_env`), one memory, 10,000 table elements. Measured on the workstation: compiling the host lab 91 ms, a reader's first call 0.17 ms, a warm call 7 µs.
- **Imports** (`imports`), each checking its grant when called, so an ungranted import traps like a stub: `log` (cut to 2000, "plugin <id>: …"), `clock`, `settings` (read live), `storage` (`storage`; keys 1 to 200 and values to a million UTF-16 units, Kotlin's texts), `reader-storage` (`storage`; the same rows under `reader/<reader id or owner>/`, refused with a reason on the plugin's own instance), `http` (a `network:` grant; then per request https only, no credentials, a granted host or `*.` suffix, 1 MiB sent, 4 MiB received, a reply that isn't UTF-8 is `failed`, `User-Agent: WordPerch-plugin/<id>`, and the headers the server sets refused) and `library` (`library:read`; through the `Library` seam with the caller, `NoLibrary` until slice 6). `testing.sleep` is linked only by `Options::for_tests()`, which also allows plain http to loopback; no setting reaches it, and without it a component importing `testing` is refused.
- **HTTP seam** (`http::PluginHttp`). The host checks the rules, then hands the request to the seam: `http::Reqwest` in production (rustls and ring, no redirects or proxy, 10 s to connect, 30 s in all), `http::Recorded` in tests, which answers only what a test recorded and lists anything else in `unrecorded()`. No test reaches the network (R6).
- **Registries.** `Host` implements slice 3's `registry::Host`: `plugins()` from `list()`, `listing_problems` with the manifest rules, `manifest(package)` without compiling, and `install` (install, then approve exactly the listed permissions; refusals map to Kotlin's codes). Signatures are checked by `Registries::install` before the host sees the bytes; a direct upload stays unsigned.
- **Fixtures.** `plugins/fixtures/host-lab` (`fixture.host-lab`, the `fixture` world): an endpoint per import and limit (storage, reader storage, settings, fetch and send, a book, spin, grow, sleep, trap, a per-instance counter), a `recorder` hook for `highlight.created` and a `mode` setting (`fail`, `greedy`, `clash`, `tick`, `bare`). `plugins/fixtures/host-foreign` imports `fixture:foreign/env` and must be refused.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-plugins` (`tests/host.rs`, `tests/limits.rs`, `tests/registry_host.rs`, unit tests, slices 0 and 3) | 45 tests pass: approval, settings in order and live, upgrade and uninstall with a call in progress, the folder (copied, invalid, duplicate, JAR, removed), the settle time, schedules stopping, start failures and refused contributions, refused packages, Kotlin's storage rows, HTTP only through the seam, ungranted imports trapping, the library per caller, hooks, a spin and a blocked import stopped by the deadline, fuel, memory, a trap kept to its reader, the instance cap and idle stop, and an install from the registry stand-in |
  | `plugins/fixtures/build --check` | The rebuilt fixtures match `SHA256SUMS` |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 573 tests, doctests, dependencies, guest dependencies, workspace-hack |

#### Signatures and registries (slice 3)

Built dark: no route calls it yet. The plugin routes (slice 6) and the host's install (slice 2) will.

- **Signatures** (`wordperch_plugins::signing`): `DOMAIN`, `message(sha256)` (the digest lowercased), `key_id(raw)` (`wordperch_crypto::tokens::plugin_key_id`), `decode_key(text)` and `decode_base64(text)` (Java's basic decoder: padding optional, trailing bits ignored, Kotlin's trim) and `verify(key, sha256, signature)`, which is ring's ed25519 (ring was already in the tree through rustls; no new crypto crate). As decided for R5, Rust is **stricter than the JDK by design**: it refuses a signature that isn't exactly 64 bytes (the JDK accepted 65) and any key of small order, the identity included (the JDK accepted the identity key with R the identity and S zero, which verifies for any message). The small-order keys are the seven encodings libsodium lists, with either sign bit, checked to be of order 1, 2, 4 or 8. Neither can come from a real key or signature. Everything the JDK refuses stays refused; a digest in capitals still verifies. `plugin-signatures.json` now records `rustAccepts` beside `jdkAccepts` for each case (`PluginVectorsTest` writes both), and [publishing a plugin](plugin-publishing.md#what-wordperch-checks-in-a-signature) tells publishers.
- **Registries** (`wordperch_plugins::registry`), `PluginRegistries` ported: `Registries::new(store)` with `registries`, `add`, `remove`, `listing`, `install`, `uninstalled`, `for_reader`, `choose` and `gate` (a `Gate` whose `serves(plugin)` is Kotlin's predicate), with every refusal code, status and text Kotlin answers (`Failure`, `{"code","detail"}`). `registry::wire` has the index and the Admin and reader shapes, nulls written. The index is fetched with reqwest over rustls and ring: no redirects or proxy, 10 s to connect and 30 s in all, at most 1 MiB and 500 entries, packages capped at their listed size and 64 MiB, `Accept: application/json, application/wasm`. The rest is Kotlin's order: the listing's fields, the signature, the API range (`API` is 2.0; the `plugin_api_mismatch` sentence says "this server has 2.0."), then what is installed and from where (`compare_versions`), and at install the digest in constant time, the manifest and the listing match. Lengths, trims and `take` follow Kotlin's UTF-16 rules (`wordperch_domain::kotlin`).
- **The host seam** (`registry::Host`). The registry needs the host for four things, which slice 2's host implements: `plugins()` (what is installed, its grants, status and digest), `listing_problems(fields)` (the manifest check, so its rules live in one place), `manifest(package)` (the package's id, version and permissions, or `invalid_plugin`'s text) and `install(package, permissions)` (install, then approve exactly those permissions; it returns the host's own `PluginInfo`).
- **Loopback.** Plain HTTP is refused except to loopback after `allowing_loopback_http_for_tests()`, which no setting reaches, as Kotlin's `allowLoopbackHttp`. The tests point it at the S0 stand-in.
- **Not ported, by design.** Java's `URI.resolve` gives way to the WHATWG `Url::join` for a relative package address, after refusing the characters Java's `URI` refuses. A body that breaks off is `registry_unreachable` (Kotlin answered 500).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-plugins` (`tests/signing.rs`, `tests/registry.rs` and unit tests) | 18 tests pass: each signature vector as `rustAccepts` records, Rust stricter than the JDK only in the two decided cases, every small-order key refused; adding registries and each refusal; listings (installable, unsigned, a foreign key, a flipped bit, an API mismatch, an incomplete listing) and the index refusals; an install and its row; a tampered, redirected, missing, oversized, mislabelled and non-plugin package; permissions changed, a version gone, installed already, update, downgrade, changed package, an id taken; readers' choices, the gate and uninstalls |
  | `PluginVectorsTest` | Pass, with `rustAccepts` written |

#### The test plugins in WebAssembly (slice 4)

The six JAR fixtures under `plugins/testing` have WebAssembly twins under `plugins/fixtures`, written on the SDK from one behaviour table, so the plugin scenarios can install the JAR on Kotlin and the component on the front door (`Context::plugin_package`) and compare the answers with only the package masks. Nothing in the server changes; `serve.py`'s `plugin_fixtures` already names `plugins/fixtures/<name>/<name>.wasm`, and `view-lab.wasm` is where `flutter_plugins.py` looks. Each has the JAR's id, name, version, description and permissions, with `api` 2. None imports `testing`, so a production host installs every one.

| Fixture | Behaviour, as the JAR's |
| --- | --- |
| `greeter-v1` (`fixture.greeter` 1.0.0, `storage`) | `GET hello/{name}` answers `{"greeting":"Hello, <name>","version":1,"calls":<n>}` with the count in storage under `calls`; `GET slow` answers `"finished by version 1"`; the `greeting` view on Home is a section "Greeter" with "Hello from version 1"; the `tick` schedule counts its runs in `ticks` every second |
| `greeter-v2` (2.0.0) | The endpoint only, "Hola, <name>", `"version":2`, counting on from version 1's `calls` |
| `broken` (`fixture.broken`) | Fails to start: listed `FAILED` with "Could not start: ClassNotFoundException: wordperch.plugin.host.PluginHost" |
| `hook-recorder` (`fixture.hooks`; `storage`, `events:highlight.created`, `events:book.finished`) | The `recorder` hook records each event id once (`seen:<id>` = the kind, `count`), and refuses a highlight quoting "busy" once with "The recorder is busy.", retry after 5 s; `greedy-refused` = `true` |
| `view-lab` (`fixture.views`, no permissions) | `counter` (Settings; actions `add`, `break`: a count per reader in memory, and a button naming the undeclared `fly`), `unsafe` (a plain `http` link), `owner` (owner only, action `go`, "For the owner"), `where` (the reader's More menu: `title=withheld`, `book=<id> href=<href>`); any other view's action shows the view as it is, Kotlin's default |
| `boundary-lab` (`fixture.boundary`, `network:127.0.0.1`) | `GET probe/{port}` reports each limit under the JAR's names (`status <n>`, `PermissionDenied`, `IllegalArgumentException`, `IllegalStateException`); `GET owner` (owner only) answers `"for the owner"` |

Where slice 2's decided behaviour made a literal port impossible, each twin gives the JAR's observable answer, so the comparer's plugin masks are unchanged:

- **Contributions checked as a whole.** The JARs offer something they were never granted and catch the refusal: hook-recorder a `greedy` hook for `book.added`, boundary-lab a metadata source without `library:read`. The Rust host wouldn't start a plugin listing a refused contribution, so each twin checks it first against its own `plugin.json` with the SDK's `contribution_problems` (the owner approves exactly those permissions), leaves it out, and records the refusal as the JAR does: the `greedy-refused` row, `"metadata":"PermissionDenied"`. A twin whose package section was rewritten to grant more would still judge by the `plugin.json` it was built with.
- **Ungranted imports trap.** boundary-lab's JAR calls storage without the grant and catches `PermissionDenied`; in a component that call traps and would fail the whole probe, so the twin reports `PermissionDenied` without calling.
- **HTTP refusals are values.** boundary-lab names each `http-error` as Kotlin's exception: an ungranted host is `PermissionDenied`, any other refusal `IllegalArgumentException`, an answer over 4 MiB `IllegalStateException`. Failures the JAR's tests never reach are named as the JDK would most likely throw them: `ConnectException`, `HttpTimeoutException`, and `IOException` otherwise (a reply that isn't UTF-8 fails here, where the JAR read its status).
- **The broken plugin's words.** The JAR's `Class.forName` of a server class fails behind its class loader; a component has nothing of the server to look up, so the twin's `start` fails with the same text. Only the server log differs: "failed to start: ClassNotFoundException: …" where Kotlin logs the exception's message alone.
- **No sleep.** The JAR's `slow` waits 1.5 s. The only sleep a component has is the test-only `testing` import, which a production host refuses, and the comparison needs the greeter on one; so `slow` waits on the host's clock until it has moved two seconds on, one to two seconds of host calls (little fuel: the wait is in the host).
- **Instances per reader.** view-lab's JAR keeps every reader's count in one map until it unloads; the twin keeps them in each reader's instance, so a count also resets when the host stops an idle (10 minutes) or failed instance.

Tests: each fixture's crate has native tests on the SDK's test host (10 in all). `crates/wordperch-plugins/tests/fixtures.rs` runs the committed components in the host, against the table: the greeter's approval, count, view, upgrade with its storage, a slow call finishing on version 1 after the upgrade (with a real clock), its schedule stopping when turned off and its uninstall; broken listed with the JAR's problem, remembered and contained; the recorder's hooks, the `greedy-refused` row, the busy retry and each id once; every view-lab tree byte for byte with Kotlin's JSON; boundary-lab as `PluginBoundaryTest` sees it (loopback stand-ins recorded, a redirect returned, a large answer refused) and as both servers answer outside their tests (everything refused before sending), after checking that a production host accepts all six packages.

- **Results.**

  | Check | Result |
  | --- | --- |
  | Fixtures' native tests (guests' workspace) | 10 tests pass on the SDK's test host |
  | `wordperch-plugins` (`tests/fixtures.rs` and the rest) | 58 tests pass, 8 of them the twins in the host |
  | `plugins/fixtures/build --check` | All ten rebuilt fixtures match `SHA256SUMS`; the four earlier ones are unchanged |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 592 tests, doctests, dependencies, guest dependencies, guests, guest packages, workspace-hack |

#### Open Library and the samples in WebAssembly (slice 5)

Open Library and the plugin kit's three samples are WebAssembly components on the SDK. Nothing in the server changes and no route moves. The Kotlin `plugins/open-library` module and `plugins/samples` stayed until M10, which removed them.

- **Where the packages live.** Each is committed beside its source and built by `plugins/fixtures/build` (`nix build .#plugin-fixtures`). `SHA256SUMS` lists every package, relative to `plugins/fixtures`, and `build --check` compares them:
  - `plugins/open-library/openlibrary.wasm` (crate `wordperch-open-library`, `src/*.rs` and `plugin.json` beside the Kotlin module; Gradle reads only `src/main`);
  - `plugins/samples-rs/<dir>/<plugin id>.wasm` for `hello-assistant`, `hello-library`, `hello-provider`, and the test-only `hello-library-contract` and `hello-provider-contract`.

  The fixtures stay at `<name>/<name>.wasm`, packed with `--fixture`. Everything else is packed without it, its file named by its plugin id. The derivation builds the fixtures as one set and every other package alone, since Cargo unifies the features of the crates it builds together. So adding a package never changes another's bytes. Its `$out` mirrors `plugins/` (`fixtures/…`, `open-library/…`, `samples-rs/…`, `fixtures/SHA256SUMS`). `tools/dev/rust-flake plugins` stages the new folders, but only Open Library's Rust files.
- **The Preview's `openlibrary.wasm`** is the committed `plugins/open-library/openlibrary.wasm` (152,030 bytes, version 2.0.0, `SHA256SUMS` line `../open-library/openlibrary.wasm`). The Preview release command (slice 10) copies it into the plugins folder and approves `library:read`, `network:openlibrary.org` and `storage`, as R10 says. `tools/dev/stack.py` already copies it beside the JAR. Kotlin lists only `*.jar`, and the Rust host takes the JAR's id for the package.
- **Open Library** (`openlibrary` 2.0.0, a rewrite for API 2) keeps Kotlin's behaviour:
  - the search address, with Java's `URLEncoder` rules;
  - the cache key, `search:<SHA-256 of the address>`, and the value bytes, `{"at":<seconds>,"body":<the answer as a JSON string>}`, for 30 days;
  - `parseSearch`'s rules: kotlinx's lenient numbers, subjects of at most 40 UTF-16 units, distinct, at most 12; the first 13-character ISBN;
  - the `warn` log for a status other than 200;
  - the `book-facts` view, byte for byte.

  A cached row Kotlin wrote is served as it is, and the rows written here are Kotlin's. A rollback, or an upgrade from the JAR, keeps the cache.
- **The decided difference: cache only a parsed answer.** Kotlin stored a 200 answer before reading it, so an answer that wasn't JSON (an HTML error page) was cached for 30 days and failed every lookup until then. Here the answer is parsed first and stored only if it parses. A cached body that no longer parses, or a row that can't be read, counts as a miss and is fetched again, so a row Kotlin cached that way heals on the next lookup. `tests/fixtures/plugins/openlibrary/rust.json` records this for the `not JSON` case (`stored: []`, with the reason). Both test suites apply it on top of `cases.json`, and Kotlin's own test still reads `cases.json` unchanged.
- **The samples** behave as their Kotlin sources do:
  - **`hello-assistant`** has the `hello-assistant` reading assistant on the first-sentence model (`first-sentence-1`). It quotes the passage word for word, refuses an invented quote and keeps the model's error texts. Its three views are `study-style` (Settings), `book-study` (a book's Details) and `chapter-review` (the reader's More menu), with each reader's rows under `reader/<id or owner>/`: `summaries`, `depth`, `study/<book>` and `review/<book>/<Java hashCode of the href, in hex>`. These are the exact keys Kotlin's sample wrote.
  - **`hello-library`** (`network:library.example`) and **`hello-provider`** (`text:read`) install, start and log Kotlin's "installed" line. Setup opens no library from a plugin (#209) and no AI provider registers from one, as in Kotlin.
  - Their providers are components of the test-only worlds in `plugins/wit`:
    - `hello-library-contract` (`library-plugin`) is the #94 spike guest on typed WIT records. Its failures are the contract's codes, and it streams a book to the sink with the receipt's SHA-256.
    - `hello-provider-contract` (`provider-plugin`) is `HelloProviderProvider` with `Grounding.check`'s rules for its two drafts.

    Neither may link the SDK, whose bindings would add the plugin world, so each includes the SDK's `sha256.rs` or `text.rs` by path. Their `pack-flags` say `--unchecked`, and the host refuses them as plugins. The contract kits (slice 8) run them.
- **The SDK** exports `text` (Kotlin's `length`, `blank`, `take`, `trim`, `whitespace`) and a dependency-free `sha256`. Making `text` public changed the code generated for the four fixtures that use it (boundary-lab, greeter-v1, hook-recorder, view-lab). Their packages were rebuilt, and their behaviour is unchanged: `tests/fixtures.rs` passes on the new bytes.
- **Tests.**
  - Native, on the SDK's test host:
    - Open Library runs the ten vectors: the requests and headers, the stored rows, the log, the candidates and the view. It also covers a second render from the cache, an unreadable cached row, kotlinx's numbers and the manifest.
    - Each sample has its own tests: the assistant, its views' per-reader rows and Java hash codes, and the contract providers' codes, paging, streaming and grounding.
  - In the host, with `http::Recorded` (`network:openlibrary.org` is granted only to that recorded host):
    - `tests/openlibrary.rs` installs the committed package and runs the ten vectors through `lookup` and `render` against `plugin_storage`. It also serves a row Kotlin wrote without a request, and asks again after an answer that isn't JSON.
    - `tests/samples.rs` covers Hello Assistant's approval, questions, summaries, views and rows; the other two samples starting; the contract components refused as plugins and run in wasmtime against stand-in imports.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Guests' native tests | 29 tests pass: Open Library 6, hello-assistant 10, hello-library 1, hello-provider 1, the library contract 5 and the provider contract 6 (these two include the SDK files they share by path) |
  | `wordperch-plugins` | 66 tests pass, 8 of them this slice's (`tests/openlibrary.rs` 3, `tests/samples.rs` 5) |
  | `plugins/fixtures/build --check` | All 16 packages match `SHA256SUMS` |
  | `./tools/verify fixture-parity` | Pass: Kotlin's `:plugins:open-library:test` on the unchanged `cases.json`, and 210 Rust vector tests |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 600 tests, doctests, dependencies, guest dependencies, guests, guest packages, workspace-hack |

#### The plugin routes (slice 6)

Every plugin route and `GET /providers` move to the front door, built dark behind `WORDPERCH_RUST_PLUGINS` (off until the cut-over, slice 10). With it off nothing is routed and Kotlin keeps every plugin route. With it on, the routes (`crates/wordperch-http/src/api/plugins/`) answer over slice 2's host from `Api::plugin_host()`, and Kotlin, under its `plugins` switch, serves none of them, so a request Rust gives back (the host can't be built yet, an API key) finds no plugin route there.

- **Admin's plugins** (`admin.rs`): the list (`retainedAfterUnload` is always empty: a component leaves no class loader), the upload, approval, turning a plugin on or off, its settings and its removal, with Kotlin's refusals, private headers and their order (an error made after `privateResponse` carries them twice). The upload takes `application/wasm` or `application/octet-stream` (slice 7a); a JAR, by its type or its `PK\x03\x04` start, gets 422 `invalid_plugin` "Java plugins no longer run here. Install this plugin's WebAssembly version." (R9), any other type 415 `expected_plugin_package`, more than 64 MiB 413. Removing a plugin removes readers' choices of it as Kotlin does, only when it was installed.
- **Registries and readers' choices** (`registries.rs`): slice 3's `Registries`, each refusal its `RegistryFailure` status with `{"code","detail"}`. Their request types now refuse unknown keys, as Kotlin's `Json` does.
- **Bodies.** Kotlin serves no plugin route under its switch, so nothing can be handed back: each route reads its body as `sourceRequest` does (415 `expected_json`, the route's limit and 413, Java's 500 for bytes that aren't UTF-8, then strict JSON with the route's code).
- **Callers** (`Who`): the owner's cookie, else the reader's own session, else a paired TV acting as its reader (D4): the host keys its instances and requests by that reader, so a TV sees and counts what its reader does. Nobody, or any caller while no library is served, gets 401 `sign_in_required`. Which plugins may serve a caller is slice 3's gate.
- **Endpoints** (`endpoints.rs`): `/plugins/{id}/api/{path...}` for the four methods; writes need a trusted Origin; the first endpoint of that plugin with the method and a matching declared path (`matchPath`, placeholders bound in order) runs on the caller's instance within 30 seconds. An owner-only endpoint refuses others with 403 `owner_required`. The query goes as a multimap in the order sent, a POST or PUT body (any JSON, at most 1 MiB) as compact JSON. The plugin's status is clamped to 200–599 and its body sent as JSON; a body that isn't JSON is the plugin's failure (502 `plugin_failed`), which Kotlin's typed API couldn't produce. A plugin that stops answers 404, one that traps 502, one that runs too long 504 `plugin_timeout`.
- **Views** (`views.rs`, `wordperch_plugins::view`). `ViewNode` is ported server-side: a plugin's tree is read from its JSON, judged by `problems` (every rule and text of Kotlin's `ViewNode.problems`) and sent written as Kotlin writes it, every field in the catalogue's order with defaults and nulls, numbers in Java's form. `tests/fixtures/plugins/views.json` is the reference for both. A view whose tree has problems, isn't the catalogue's JSON, fails or takes over 5 seconds is left out and logged ("plugin <id> view <view> dropped: …"); an owner-only view is neither shown to nor run for a reader (403 `owner_required`); an action the view didn't declare is refused (422 `undeclared_view_action`) before the plugin runs; an action answered with a tree that has problems is 502 `plugin_failed`. A book's Details or the reader's More menu gives a view its book as the reader (or the TV's reader) may open it, titled only for a plugin with `library:read`; the owner has no reader's view of a book (401 `sign_in_required`).
- **Suggestions** (`suggestions.rs`): each metadata source of each plugin serving the reader is asked with the book's title within 15 seconds, at most five candidates each, cut as Kotlin cuts them (a description to 4,000, 20 subjects, an `https` link only).
- **Reading providers** (`providers.rs`, R11). `GET /providers` lists each running plugin's reading assistants as Kotlin's `PluginReadingProvider`s: `plugin:<plugin>:<assistant>`, kind `plugin`, profile `plugin:<plugin>:<assistant>:<model>`. One the reader holds the owner's grant for (and, from a registry, turned on: `canUseProvider`, `wordperch_study::grants::can_use`) is probed on the plugin's own instance within 5 seconds and listed ready with `study_prompt` and `chapter_summary`, else unready with `provider_unavailable`; any other is unready with `provider_grant_required`. The contract's provider `kind` now includes `plugin`. While a local model is set (`WORDPERCH_LOCAL_OLLAMA_MODEL`), the route stays Kotlin's, whose list then has no plugin assistants: the two lists lived in different processes until M10, which retired local models.
- **The books plugins read** (`library.rs`, replacing `NoLibrary`). The `library` import is synchronous inside a plugin and can't ask Kavita, so for a reader it finds a catalogue book only when the server confirmed their access: in this process within ten minutes (a view's book, a suggestion's book) or for offline reading within the grace period (`offline_access`). The owner and the plugin's own calls (schedules, lookups, hooks) find any book of the active library. A book gives its title and writers' names.
- **Shutdown.** `wordperch_http::serving` returns the router with a `Closer`; the server closes the plugin host (at most ten seconds) once it has stopped taking requests and before it stops Kotlin, as Kotlin's `host.close()` did.
- **Known gaps, closed in slice 10.** An owner's API key (`Authorization: Bearer`) or a reader's key in a cookie goes to Kotlin, which then has no plugin route (404): key access to plugin routes waits for the keys' move or the cut-over's decision. A book lent by another library (`with_book_titled` gives it back to Kotlin) likewise finds no view or suggestion route with the setting on.

- **Conformance.** Five plugin scenarios (`suite/plugins.rs`, 154 exchanges per server): every admin and reader route's refusals (owner-only, untrusted Origin, each body refusal, unknown plugins and registries, an `http` registry), the 415 and 422 uploads and 64 MiB + 1 byte; greeter-v1 awaiting approval, a refused and an exact approval, its endpoint for a reader, a TV and the owner (a query multimap included), its Home view, unmatched paths and methods, settings, off and on, the upgrade to greeter-v2 keeping its grants and count, removal; view-lab's views per caller, its actions (an unsafe answer 502, an undeclared action, an owner-only view, a wrong slot, the reader's More menu with `title=withheld`); broken listed `FAILED`; boundary-lab's owner-only endpoint; empty suggestions and providers. `serve.py` passes `WORDPERCH_RUST_PLUGINS` on and writes each server's `plugins` (`wasm` where the front door runs them, else `jar`), which `Context::plugin_package` follows, so with the setting off both servers install the JAR into Kotlin. The comparer also masks an upload's two by-design refusals (415's code, an `invalid_plugin` reason). The contract judge reads a trailing `{path}` as the rest of the path, and the contract now declares the 400, 413 and 415 body refusals of the plugin routes, 403 on `getAdminPlugins`, and the `plugin` provider kind.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-plugins` `view` tests | 3 tests pass: all `views.json` trees read, written byte for byte and judged as Kotlin judges them; the limits and `viewOut` replies; defaults filled in |
  | `wordperch-http` plugin tests | 4 tests pass: every route's path and what isn't one, `matchPath`, the query multimap, a plugin's status and body |
  | `wordperch-conformance` | 13 tests pass, the contract's trailing `{path}` among them |
  | `ContractCoverageTest` | 3 tests pass |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 608 tests, doctests, dependencies, guest dependencies, guests, guest packages, workspace-hack |
  | `rust-gate conformance` with `WORDPERCH_RUST_PLUGINS=on` (gate profile, `--oidc`, fresh pair) | `kotlin-1` and `rust-2`: 4,394 exchanges, 0 differences, 0 contract problems; fresh: 28 exchanges, 0 differences, 0 contract problems |
  | `rust-gate conformance` with the setting off | 4,394 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc` | 183 of 183 scenarios, 4,394 exchanges, 0 contract problems; fresh 2 of 2 |
  | SIGSTOP spot check (setting on, Kotlin child stopped) | `admin/plugins`, `admin/plugin-registries`, `plugin-views`, `me/plugins`, `providers` and a book's `suggestions` each answered 200 in 1 to 7 ms |

- **What slice 10 did** (see [the cut-over](#the-cut-over-slice-10)): turn `WORDPERCH_RUST_PLUGINS` on unless `off` (and `serve.py`'s default with it); run the comparison and `--server rust` with it on, and once with `WORDPERCH_RUST_ROUTES=off`; run `flutter_plugins.py` on the WebAssembly branch with `view-lab.wasm`, `plugins_frozen.py` with the Kotlin child stopped, and the automations scenarios with a hook fixture; decide API-key access to the plugin routes and the lent-book case above; list plugins' assistants beside a local model (or keep `/providers` with Kotlin while one is set); install `openlibrary.wasm` on the Preview in place of the JAR.

#### The upload contract (slice 7a)

The contract now describes the one planned wire change: `adminInstallPlugin` (`POST /api/v2/admin/plugins`) takes a WebAssembly package. No route moves, and Kotlin still serves the upload until the cut-over.

- **Request media types:** `application/wasm` and `application/octet-stream`. `application/java-archive` is no longer declared (D5): `ContractCoverageTest` compares only routes and response schemas, and the conformance judge checks only replies, so neither needs it for Kotlin's window.
- **Refusals in the description:** a JAR sent by an older client (the frozen Kotlin client or an old Flutter build) gets 422 `invalid_plugin` with a reason (R9), and any other media type gets 415 `expected_plugin_package`. The 422 reply's text names both cases. The 64 MiB limit and its 413 are unchanged.
- **Kotlin's window:** Kotlin keeps accepting only `application/java-archive` and `application/octet-stream` and answers 415 `expected_plugin_jar` otherwise. Until the cut-over, a client sending `application/wasm` to Kotlin is refused with 415 (Preview only). The Flutter admin screen still sends JARs; slice 7b changes it.
- **Generated code:** the Dart client is unchanged. The generator writes neither request media types nor descriptions, and the hand-written transport in `api.dart` sets the upload's content type.

  | Check | Result |
  | --- | --- |
  | `cargo xtask contract --check`, `cargo xtask dart --check` | Pass |
  | `ContractCoverageTest` | 3 tests pass |
  | `tools/dev/flutter-review check` | Pass: format, analysis, 1,790 tests |
  | `tools/dev/rust-gate check` | Pass: format, boundaries, contract, Dart client, clippy, 530 tests, doctests, dependencies, guest dependencies, workspace-hack |

#### Admin's plugin upload (slice 7b)

The Flutter client now uploads WebAssembly packages. No route moves, and the admin screen keeps its existing layout.

- **Upload.** Admin → Plugins → Install plugin suggests `.wasm,application/wasm` (64 MiB). The picker doesn't restrict the choice, so the server still decides. The hand-written transport in `api.dart` sends the bytes as `application/wasm`.
- **Refusals.** Admin reads the 422 reply's `detail` and shows a toast in English or Spanish (`l10n/reader.json`):
  - a JAR (the file starts `PK\x03\x04`), refused with 422 `invalid_plugin` by the WebAssembly host or 415 by Kotlin, gets "Java plugins no longer run on WordPerch. Install this plugin's WebAssembly (.wasm) version.";
  - 415 `expected_plugin_jar` (Kotlin, before the cut-over) gets "Your server can't install WebAssembly plugins yet.";
  - 415 `expected_plugin_package` gets "Choose a WebAssembly plugin package (.wasm).";
  - any other 422 `invalid_plugin` shows the server's reason;
  - 413 says packages can be up to 64 MB.

  Every other failure keeps the shared `humanError` text.
- **Kotlin's window.** Until the cut-over, Kotlin answers every upload from this client with 415 `expected_plugin_jar`, so the browser can't install a plugin on Kotlin. An owner who needs a JAR before the cut-over sends it with `curl -H 'Content-Type: application/java-archive'`, as `flutter_plugins.py` installs its view fixture. This only affects the Preview, which is the only place a new client meets Kotlin.
- **`tests/integration/flutter_plugins.py`** uploads the `probe` component and the view-lab JAR through Admin in Chromium and WebKit. It checks that each request is `application/wasm` and checks each toast. It then runs the reader-view checks as before. It works out the answering host from the reply: 201 means the WebAssembly host, which must list `fixture.probe` as awaiting approval and refuse the JAR with 422 `invalid_plugin`. 415 `expected_plugin_jar` is Kotlin's code alone and means the Kotlin window. Any other answer fails. On the current main it covers only the Kotlin window. The WebAssembly branch and the view-lab component (`plugins/fixtures/view-lab/view-lab.wasm`, slice 4) wait for slices 6 and 10.

  | Check | Result |
  | --- | --- |
  | `test/plugin_upload_test.dart` | 6 tests pass: the request media type and bytes, a cancelled choice, the JAR on each host, the Kotlin refusal, a server reason in Spanish, the message table |
  | `tests/integration/flutter_plugins.py` (Kotlin) | Pass in Chromium (1194×834) and WebKit (402×874): Kotlin window, JAR refused as Java, reader view, settings action and reload |
  | `tools/dev/flutter-review check` | Pass: format, analysis, 1,796 tests |

#### Hooks in the automations (slice 7c)

Built dark behind a new front-door setting, `WORDPERCH_RUST_PLUGINS` (`on` or `off`; off until the cut-over, slice 10). With it off nothing changes: Kotlin keeps its JAR host, the automation list and every hook automation are forwarded, and Kotlin's round sends to hooks (`automation-sends`).

- **The setting.** With `WORDPERCH_RUST_PLUGINS=on` (and routes not `off`) the front door builds the WebAssembly host (`api/plugins.rs`) once the Kotlin child first answers: `Host::new` on `WORDPERCH_PLUGINS_DIR`, else `plugins` in the state folder (absolute and normalised, as Kotlin reads it), with `Services::new` on the shared store and `Options::from_env`, then `reconcile` and `watch`. A build that fails is logged and tried again by the next caller. The Kotlin child gets `automations` and `plugins` as well as `automation-sends` (D6), so it builds no plugin host and runs no round: only one host runs a plugin and only one round sends to its hooks. Turning the setting on before slice 6 leaves Admin's plugin routes with Kotlin, which then has no host, so it is for tests until the cut-over.
- **The seam** (`wordperch_notify::hooks`). `Hooks` is what the round needs of a host: `hooks()` (every running plugin's hooks: plugin, id, label, events) and `deliver(plugin, hook, event)`, which answers `Called::Delivered`, `Refused { message, retry, retry_after }` (the plugin's `hook-failure`), `Unavailable`, `TimedOut` or `Failed`. `wordperch_plugins::Host` implements it (`wordperch_plugins::hooks`): the event becomes the WIT `reader-event` field for field, and the hook runs on the plugin's own instance (`Caller::Plugin`, as `plugin.wit` says of calls no reader makes) under `CALL_TIMEOUT`. `Option<H>` implements it too: no host runs no hook.
- **Outcomes, word for word** (`hooks::deliver`, Kotlin's `HookTarget`): a plugin from a registry the reader turned off fails with "You turned this plugin off." (`registryPluginChosen` on `plugin:<config plugin>`); a hook that isn't running is retried with "The plugin isn't running."; an event the hook no longer takes is skipped with "The plugin no longer takes this event."; a delivery is "Sent to the plugin."; the plugin's refusal is "The plugin said: <message, cut to 200 UTF-16 units>", retried after the plugin's `retry-after-seconds` when it asks, failed otherwise; a plugin that stops is "The plugin isn't running." and one that traps is "The plugin failed.", both retried. A test (`hooks::test`) sends a sample of the automation's first event, or fails with "The plugin isn't running." when the hook isn't found.
- **By design.** A hook that runs past 30 seconds is stopped and retried with "It took too long to answer.". Kotlin had no limit of its own and said the same once its round gave up waiting, after 90 seconds. Hooks are listed in plugin id order, and Kotlin listed them in load order. The two orders differ only with two hook plugins.
- **Routes** (`api/automations.rs`), all with the setting on: `GET /me/automations` lists the automations and the targets (Markdown, the signed webhook and Readwise with Kotlin's availability and reasons, then each running hook the reader may use, its label cut to 60 and its events in Settings' order; every field written, nulls included); adding a hook checks it against those offers (`invalid_automation` for a hook not offered or an event it doesn't take) and writes `{"plugin":…,"hook":…}` in Kotlin's order; changing a hook's events checks them against what it takes now, or against its current events when it isn't offered; testing one runs `hooks::test` under the usual 90-second guard. Each answers in Kotlin's order and is private where Kotlin's is.
- **The round.** `automations::due(…, hooks)` takes hook deliveries too, and each goes through `hooks::deliver` after the event is built as for any target (a book the reader can't see, a private book's text and a deleted note are skipped first). Retries, backoff and giving up are the round's own.
- **What slice 10 did:** turned the setting on unless `off`; compared a hook automation with hook-recorder's twin fixtures (`a plugin's hook takes a reader's automation`) and checked its delivery in `plugins_frozen.py` with the Kotlin child stopped. `flutter_automations.py` passes on the front door but still covers only a Markdown automation: it installs no plugin, so Settings offers it no hook.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-plugins` `tests/hooks.rs` (host lab, migrated store) | 2 tests pass: no offer before approval; the offer's JSON; refused and accepted adds and the stored config; a "busy" refusal retried after 30 s, waiting, then sent, with the plugin's row; a test; a skipped event; a change checked against the hook; a registry plugin offered and delivered only once the reader turns it on; a disabled plugin retried, its test failing, a change kept to its events |
  | `wordperch-notify` unit tests | Every outcome text against a stand-in (the 200 cut on a surrogate pair, no host), tests, offers per reader, the built-in targets' JSON |
  | `wordperch-server` unit tests | `kotlin_off` adds `automations` and `plugins` only with plugins on and routes on; the plugins folder as Kotlin reads it |

#### The contract kits (slice 8)

The Kotlin contract kits are ported to Rust, case for case, and pass on Kavita, on M8's providers and on the two WebAssembly contract components. They are M9's done-when. Nothing in the server changes and no route moves. Every run uses stand-ins only: no account, no live provider, no agent program, no network beyond loopback.

- **The library seam** (`wordperch-library-protocol::provider`). `LibraryProvider` is Kotlin's interface: `kind`, `capabilities`, the 15 calls with `PageRequest`, `LibraryFailure` codes and a `ContentSink`. It is implemented by:
  - `wordperch-kavita` (`provider.rs`, `browse.rs`). `download` now shares its fetch with a streaming `content`, checks the size limit on every 32 KiB part, and doesn't flush a file it refuses as `incomplete_epub`.
  - `wordperch_plugins::library_provider::WasmLibraryProvider`, a component of the test-only `library-plugin` world. It runs on the host's engine with its deadline, fuel and 16 MiB memory. A trap answers `upstream_contract`; running out of time or fuel answers `upstream_unavailable` and starts a fresh instance.

  `library_provider` is its own module. Nothing wires it into the host's `Library` seam, which slice 6 owns, and Rust opens no library from a plugin until #209.
- **The kits** (`wordperch-testkit`):
  - `library::` (`library_contract!`, 19 checks) has the contract's library data, `FakeKavita`, an in-memory provider and the contract's upstream for the component.
  - `provider::` is behind the `provider-contract` feature, so only the crates that run it build `wordperch-intelligence` into the testkit:
    - `contract` (`provider_contract!`, 20 checks);
    - `modality` (`speech_contract!`, `transcription_contract!` and `image_description_contract!`: 7 shared checks plus 2 each, 13 in all);
    - `voice` (`realtime_voice_contract!` 4 and `action_contract!` 4, 8 in all);
    - `declaration`, Kotlin's `ProviderDeclaration` with every `problems()` rule;
    - `watch`, the secrets check;
    - `adapter`, a server `AccountProvider` with its whole declaration;
    - `fake` and `standin`, Kotlin's `FakeProvider` and modality stand-ins.

  Each macro writes one `#[tokio::test]` per check, and after each check no code, key or token may appear in a log, a failure or a result.
- **The whole declaration.** The server's `providers::Declaration` keeps only what its routes show. The contract needs the whole one, so each M8 subject restates its Kotlin `DECLARATION`. `Adapter::new` refuses the restatement unless id, label, recipient, payer, cost, data handling, tasks, monogram and `via` agree with what the server shows.
- **Steering.** A subject drives each steered check (count, ungrounded, limited, interrupted, revoked), or waives it with a reason of at least 12 characters, as in Kotlin. The waivers are Kotlin's, word for word:
  - Claude: limited ("Claude Code picks its model inside the program, which reports no output limit before a task starts") and interrupted.
  - Codex: the same two, for its turns.

  OpenCode and the WebAssembly Hello Provider drive every steer.
- **By design.**
  - The secrets check watches `tracing` events and span fields. Kotlin also captured standard output, but the workspace forbids printing.
  - Kotlin's `cancelAndJoin` waits for a cancelled task's cleanup, while Rust drops the future at once. After a cancel, the kit retries for up to 5 s while the provider answers `unavailable`, because Codex frees the reader's step only when its teardown ends.
  - Kotlin threw from request constructors; here a modality request built from bad input is an `Invalid` error.
  - The fake engine (`testkit::engine`) gained stand-in programs that answer each line a container reads, and transcripts that end a moment after their last output. These drive Claude's one-code login, OpenCode's relay formats and Codex's device sign-in.
- **Not ported, and why.**
  - `LibraryProviderFlowTest`: Rust's `Library` reaches Kavita directly (#209), so it maps to the kit's Kavita run.
  - The Chicory (interpreted) variant of `WasmLibraryProviderTest` and its "Wasm off unless told" switch: the host has one engine and no such switch.
  - OpenRouter on its own: Rust never builds OpenRouter's in-process run (#157). Its key sign-in, pre-send checks and generation record run through the OpenCode subject.
  - Ollama and OpenAI-key providers: not ported in M8.
  - Speech, transcription and image description on a server provider: no provider implements them, in Rust or in Kotlin. The "image" code in Claude and Codex is about container images.
  - Live voice and actions on Talk (`CodexProvider::voice`): Talk's events name no turn, and it takes no language, model or offered actions. It has no `Ended` event or session count. Its only stand-in is a fixed App Server transcript, so it can't answer the speech a check plays. Kotlin's `CodexProvider` didn't implement the voice interface either.
- **Results.** Counts are checks passing out of the kit's total.

  | Kit | Implementation | Passing |
  | --- | --- | --- |
  | Library (19) | In-memory, every capability; minimal; text ids | 19/19 each |
  | Library (19) | Kavita on `FakeKavita` (`wordperch-kavita` `tests/library_contract.rs`) | 19/19 |
  | Library (19) | `hello-library-contract` (`wordperch-plugins` `tests/library_contract.rs`), plus 2 of `WasmLibraryProviderTest` | 19/19 + 2 |
  | Provider (20) | `FakeProvider`, household fake, account-models fake | 20/20 each |
  | Provider (20) | Claude, Codex, OpenCode on their stand-ins (`wordperch-intelligence` `tests/provider_contract.rs`) | 20/20 each; Claude and Codex waive 2 steers |
  | Provider (20) | `hello-provider-contract` (`wordperch-plugins` `tests/provider_contract.rs`), plus Kotlin's unreachable-model test | 20/20 + 1 |
  | Modality (13) | Speech, transcription and figures stand-ins (7 + 2 each) | 9/9 each |
  | Voice (8) | Voice stand-in, and with the bookmark action (7 shared + 4 live) | 11/11 each |
  | Voice (8) | Bookmark-action stand-in (actions) | 4/4 |

  `tools/dev/rust-gate check` passes in 214 s: format, boundaries, contract, Dart client, clippy, 906 tests (3 skipped), doctests, dependencies, guests, guest packages, the plugin kit and workspace-hack.

#### The plugin kit and author docs (slice 9)

The plugin kit makes WebAssembly plugins, and the author docs describe plugin API 2. Nothing in the server changes and no route moves.

- **Templates** (`tools/plugin-kit/templates/{library,provider,assistant}`): Rust crates on the SDK, each with `Cargo.toml` (a `cdylib`), `plugin.json` (API 2), the plugin, its tests on `TestHost` and an `AGENTS.md`. `assistant` is a reading assistant on a `Model` with a stand-in model, grounded quotes and a Settings page in reader storage. `library` and `provider` start and log that they are installed: setup opens no library from a plugin (#209) and no AI provider registers from one (#191), and their providers are components of the test-only worlds, which can't share a crate with the SDK. Their guides point to `hello-library-contract` and `hello-provider-contract`. The templates aren't the samples byte for byte any more, as the JAR kit's were: the Rust samples keep Kotlin-parity details (Java hash codes in storage keys) a new plugin shouldn't copy. Code that holds a name is written so that rustfmt leaves it alone for any id from 2 to 40 characters.
- **`tools/plugin-kit/new <kind> <name> [--into plugins/…] [--label …]`** copies a template to `plugins/<name>`, fills in the names and adds the crate to `plugins/Cargo.toml`'s members, unless a glob there covers it (`samples-rs/*`). It refuses an existing folder, an invalid id, a name Cargo or WordPerch's crates use (`std`, `wordperch-…`), a label that would break the code, and a folder outside `plugins/`. The Kotlin `--package` option and `settings.gradle.kts` registration are gone.
- **Building scaffolded plugins.** `nix build .#plugin-fixtures` (`plugins/fixtures/build`) also builds and packs every member `tools/plugin-kit/new` added (`scaffoldedPlugins` in `flake.nix`: members that aren't globs, Open Library or the SDK), at `<folder>/<plugin id>.wasm`, with their `SHA256SUMS` lines after the samples'. `tools/dev/rust-flake plugins` stages those folders, `rustfmt.toml` and the kit. With none scaffolded, the derivation's source and output are unchanged (`plugins/fixtures/build --check` passes on the committed packages).
- **`tools/plugin-kit/check`** runs `wordperch-plugin check` through `tools/dev/cargo run` (plain `cargo` in the gate's shell), on folders, manifests and packages. The Kotlin checker in `plugins/kit` stayed for the JAR samples until M10, which removed both; its schema and template tests (`PluginKitSchemaTest`, `TemplatesTest`) are replaced by the tests below.
- **`plugin.schema.json` v2**: `api` is the constant 2, `main` is gone, `apiMinor` is optional (default 0), the required fields are `id`, `name`, `version` and `api`, and the version pattern spells digits `[0-9]` as the host does. `crates/wordperch-plugins/tests/kit_schema.rs` checks the patterns, known permissions, event kinds, setting types, required fields and API version against `wordperch_plugins::manifest`; `plugins/sdk/cli/tests/schema.rs` checks the fields against the SDK's `manifest::FIELDS`, in order.
- **`.#plugin-kit-templates`**, a Nix check: in the sandbox, offline (crates from `plugins/Cargo.lock`, plain nixpkgs), `new` scaffolds each kind under a short name and a 40-character one; the six crates pass rustfmt with the repository's `rustfmt.toml`, clippy with `-D warnings` and their own tests; each builds for `wasm32-unknown-unknown` with the fixtures' toolchain (rustc 1.99, LLD 21), packs and passes `wordperch-plugin check` as a folder and as a package. `tests/integration/test_plugin_kit.py` builds it, after its own scaffolding tests, and `tools/dev/rust-gate` runs that as `plugin-kit` beside `guest-packages`.
- **`SignPluginPackage.java`** says `<package.wasm>` and points to `wordperch-plugin keygen|sign`; it stays as the cross-check that wrote the signature vectors.
- **Docs.** [Publishing a plugin](plugin-publishing.md) is rewritten for WebAssembly: the `wordperch-plugin` commands, the manifest v2, building in and outside a checkout, what the host refuses in a package, the permission table with `events:<kind>`, `pluginApi` 2.0, the signature strictness table and a limits table (deadlines, fuel, memory, instances, HTTP, storage, logs, package). [Plugin developer kit](plugin-kit.md) is the decision record for the Rust kit, with the JAR kit described as retired. [Extension points](extension-points.md), [Signed plugin registry](plugin-registry.md), [WebAssembly plugin runtime](wasm-runtime.md) (superseded by M9), [Core boundary](core-boundary.md), [Plugin UI as data](plugin-ui.md), [provider plugins](../intelligence/provider-plugins.md), the plan index and the code map follow. The JAR samples' guides and the Kotlin kit module say they belong to the retired Java plugin system.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `nix build .#plugin-kit-templates` | Pass in 1 min 29 s: six scaffolds, 24 tests, rustfmt and clippy clean, six packages checked (`kit-library` 38,884 bytes, `kit-provider` 38,890, `kit-assistant` 127,338) |
  | `tests/integration/test_plugin_kit.py` | 6 tests pass in 88 s: tokens filled and the workspace joined once, a glob-covered folder, 13 refusals leaving nothing behind, `--no-register`, the guides' sections, the Nix build |
  | `kit_schema.rs`, `plugins/sdk/cli/tests/schema.rs` | 2 and 1 tests pass |
  | `:plugins:kit:test` | `ManifestCheckTest` 5 and `ViewSchemaTest` 2 pass |
  | `tools/dev/rust-gate check` | Pass in 359 s: 610 tests, `guest-packages` (the committed packages rebuilt byte for byte with the new derivation) 66 s, `plugin-kit` 88 s |

#### The cut-over (slice 10)

The front door runs plugins by default. `WORDPERCH_RUST_PLUGINS` is on unless it is `off`, in the server and in `serve.py`; any other value stops the server at start. With it on (and `WORDPERCH_RUST_ROUTES` not `off`) the Kotlin child gets `plugins`, `automations` and `automation-sends` in `WORDPERCH_KOTLIN_OFF`, so it builds no plugin host, runs no round and serves no plugin route. `off` is the rollback: Kotlin's JAR host and routes come back, and Rust builds no host. The host already closed on shutdown (slice 6), so nothing else was wired.

- **Script keys (decided).** Kotlin's API-key check ran before every route, so with Kotlin serving no plugin route the front door now does it itself on every plugin route (`api/plugins/mod.rs`, `wordperch_accounts::keys::{bearer, authenticate, log_use}`): an `Authorization: Bearer wpk_…` key of the right shape that isn't live gets 401 `api_key_invalid`, a live one 403 `api_key_scope` (no plugin route is a key's route), and each is written to `api_key_use` with the full path and the key's last use touched, as Kotlin writes them. Any other `Authorization` (`Basic`, an agent token, a key out of shape) is ignored and the cookie decides.
- **A reader's key in the reader cookie (decided).** A `wpk_` key in `wordperch-reader` acts as its reader on every plugin route (`/me/plugins`, views and their actions, suggestions, providers, endpoints, registries' choices) and on `/me/automations`, limited to the key's libraries (Kotlin's `keyGrant`). It is authenticated without touching its last use and never logged, as Kotlin did; a revoked one gets 401 `sign_in_required`. With plugins off, `/me/automations` still gives such a cookie to Kotlin.
- **Lent books (decided).** Plugin views (a book's Details, the reader's More menu) and metadata suggestions open a book another reader lent through `access::lent_copy`, as Kotlin's `withBook` follows loans: the borrower's age limit, the lender's access (ending the loan if the lender lost the book), then the borrower's own. Once the loan ends the book is 404 `book_not_found` again.
- **A local model (decided).** While `WORDPERCH_LOCAL_OLLAMA_MODEL` is set, `GET /providers` stays Kotlin's (slice 6), which lists the model and no plugin assistant. M10 retired local models (slices S5f and S5h).
- **`wordperch plugins install FILE --grant P,Q`.** A server subcommand for a stopped server: it opens the state the server's settings name, installs the WebAssembly package into the plugins folder and approves exactly the listed permissions, then prints `plugin <id> <version> is <STATUS>`. A package already installed with the same digest and grants is left as it is, so an owner's choice to turn it off stands. It does nothing (and says so) with `WORDPERCH_RUST_PLUGINS=off` or routes off, and it never removes a JAR.
- **Preview.** `tools/release/preview update --server rust` copies `plugins/open-library/openlibrary.wasm` from the commit into the release, and between the backup and the start runs the new server's `plugins install` with `library:read,network:openlibrary.org,storage`. Its output goes to `build/plugins-N.log` in the Preview folder; a failure is reported at the end and leaves the build live without the plugin. The old `openlibrary.jar` stays in the plugins folder for a rollback; the WebAssembly package takes its id, so Admin lists only the component, while a leftover JAR with any other id is listed `FAILED` with "Built for the Java plugin system. Install its WebAssembly version." (D3).
- **Conformance.** Four scenarios in `suite/plugin_access.rs`, named so the plugin masks apply: an owner's key on the admin list, an upload and an endpoint (403, each use logged), the same key revoked (401), and `Basic`, a malformed key and an agent token beside the owner's cookie (200); a reader's key in the cookie across `/me/plugins`, view-lab's views and an action, the More menu, suggestions, providers, an endpoint, the automations list (and its uses still 0), then revoked (401); a book lent to the other reader opening Details, the More menu and suggestions, and 404 before and after the loan; hook-recorder approved, offered, tested, given an automation and a highlight the round delivers, then removed.
- **`tests/integration/plugins_frozen.py`.** One front door with the setting unset: the child's `WORDPERCH_KOTLIN_OFF` has `plugins`, `automations` and `automation-sends`; then, with the child stopped (SIGSTOP), greeter-v1 and hook-recorder are uploaded, approved and listed, greeter's endpoint and Home view answer, and a hook automation is offered, tested and delivered a new highlight by the round.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-accounts`, `-http`, `-server`, `-plugins` unit tests | Pass (in the gate's 908): `keys::bearer` read as Kotlin reads it; `WORDPERCH_RUST_PLUGINS` on unless `off`, any other value refused; `kotlin_off` adds `plugins` and `automations` only while plugins and routes are on |
  | `rust-gate conformance` (default: plugins on; gate profile, `--oidc`, fresh pair) | `kotlin-1` and `rust-2`: 4,447 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | the same with `WORDPERCH_RUST_PLUGINS=off` | 4,447 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | the same with `WORDPERCH_RUST_ROUTES=off` | 4,447 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc` | 187 of 187 scenarios, 4,447 exchanges, 0 contract problems; fresh 2 of 2. The four new scenarios: 11, 16, 13 and 13 exchanges |
  | `plugins_frozen.py` | Pass in 18 s: the child runs with `plugins`, `automations` and `automation-sends` off; stopped, the front door installed, approved and listed two plugins, answered an endpoint and a view, tested a hook and delivered a highlight to it |
  | `flutter_plugins.py`, `flutter_automations.py`, `flutter_owner.py`, `flutter_grants.py` with `WORDPERCH_TEST_SERVER=rust` | Pass in Chromium and WebKit; Admin's upload took the WebAssembly host's branch (201) |
  | `tools/dev/rust-gate check` | Pass in 205 s: format, boundaries, contract, Dart client, clippy, 908 tests, doctests, dependencies, guest dependencies, guests, guest packages, plugin kit, workspace-hack |

### Rust alone (M10)

M10 moves everything still passed to Kotlin, the migrations and every command to Rust, then removes the Kotlin child and archives the Kotlin server ([#270](https://github.com/StevenBuglione/wordperch/issues/270)). Every port lands live while the Kotlin-versus-Rust comparison still guards it. The [Kotlin server test ledger](kotlin-test-ledger.md) lists each Kotlin test class and where its behaviour is tested in Rust, or which slice ports it, or why it is dropped.

#### Recordings and the ledger (slice S0)

Nothing changes in either server. Kotlin records what the later slices must reproduce:

- **Flyway's table, rows and schema** (`FlywayHistoryFixtureTest`, `tests/fixtures/store/flyway-table.json` and `schema.json`). Flyway 13.13.0 creates `flyway_schema_history` and its `success` index with the DDL the store's tests already used. It writes `installed_by` as an empty string, not a user name, `success` as the integer 1, and `installed_on` as text shaped `9999-99-99 99:99:99.999`. `schema.json` is the whole schema of a database migrated from empty, the file's settings (WAL, 4,096-byte pages, UTF-8, versions 0), and a SHA-256 of the schema after each step of `UpgradeContinuityTest`'s walk, which writes readers' data as it goes. The walk ends at the same schema as a new database. `wordperch-store`'s `kotlin_fixtures.rs` already shows that its embedded migrations, run one at a time as the store's tests run them, make the same schema at every one of the 81 steps, and its test helper now writes `installed_by` as Flyway does.
- **The JDK's time zones** (`ZoneVectorsTest`, `tests/fixtures/time/zones.json`, JDK 17 with tzdb 2026b): `ZoneId.of` for valid, linked, fixed and invalid names and the statistics' zone for each; instants as `ZonedDateTime.toString` writes them with their local date, epoch day and offset, at fixed instants and at each 2024–2026 transition and the second either side, in 32 zones; a digest per zone of 4,000 instants from 1900 to 2100; and `nextRecurringInstantUtc` with `nextRunLocal` for daily and weekly schedules around transitions in 10 zones, plus refusals. The test compares only on the tzdb release the file names.
- **Ktor's own replies** (`suite/fallback.rs`, seven scenarios). An unknown path is an empty 404, and an unknown method on a known path an empty 405 with no `Allow`, except at `/`, where `POST` and `HEAD` are 404. `HEAD` and `OPTIONS` get 405 on a route and 404 elsewhere (no `AutoHeadResponse`, no CORS). A trailing slash is 404, and an empty segment is dropped (`//api/v2/me` is `/api/v2/me`). `/`, `/?…`, `/reader` and `/reader?…` redirect with an empty 302 to `/reader/`, dropping the query. A missing reader file, a reader folder, an unknown type, and `HEAD` or `POST` on the reader are empty 404s. The voice socket without an upgrade is an empty 400. A percent escape that doesn't decode is a plain-text 400 (`Url decode failed for …`, `Unable to decode query parameters`). An exception no `StatusPages` handler takes is a plain-text 500 holding the exception's message: `serve.py` seeds an archived conversation whose message isn't JSON (`fallback_rows`, ids `5ef00000-…`). These requests are outside the contract, so the client sends them with `Client::unlisted`, which records and compares them without judging. A `..` segment can't be sent, because the client's URL parser removes it.
- **Golden groundwork** (the first half of slice 6). `Exchange` is `Serialize` and `Deserialize`. A run's side is a `golden::Recording` (server, exchanges, database dump) that saves and reads back unchanged, and the comparison now takes two recordings (`compare::recordings`), so `compare --against` only has to load one from a file.
- **Found on the way.** Slice S5b's search answered `?q=%ZZ` itself (200), where Ktor refuses a query with a malformed escape (400). `support::undecodable` now holds the one rule, a malformed escape or escapes that aren't UTF-8, and search, the book list, lists, shelves and the font route all leave such a query to Kotlin; the scenario checks each of them. Likewise slice S5c's book page answered `/api/v2/books/%ZZ` with 404, where Ktor refuses a path with a malformed escape before routing (400): `Api::owns` now leaves any such path to Kotlin.
- **Not recorded.** A vector pair for `backup export-since` and `import-writes` (S2b) needs both databases of `WritesSinceTest`'s rollback as inputs, which is more than a recording, so S2b ports `WritesSinceTest` directly. Notes search with a bare `OR`, `AND` or `NOT` (#272) is a 503 `storage_unavailable` in Kotlin (its `SQLException` handler), not a 500.
- **What S1, S3b and S5i build on.**
  - S1 writes the history table with the DDL in `flyway-table.json`, rows with `installed_by` empty, and checks its `migrate()` against `schema.json`'s schema, settings and step digests.
  - S3b reproduces the statuses, empty bodies, plain-text bodies and `Location` of `suite/fallback.rs`, and passes the same scenarios with Kotlin gone.
  - S5i reads `zones.json` from `wordperch-domain` (or wherever the region zones go) and must match it, apart from zones whose rules changed after tzdb 2026b.

- **Results.**

  | Check | Result |
  | --- | --- |
  | `FlywayHistoryFixtureTest`, `ZoneVectorsTest` | Pass: 4 and 1 tests; the existing `flyway-history.json` and `connection-pragmas.json` came out unchanged |
  | `wordperch-store`, `wordperch-conformance` tests | Pass: 48, including every migration step against `schema.json` and a recording saved and read back |
  | `conformance.py --server kotlin --oidc` (on S5b) | 196 of 196 scenarios, 4,592 exchanges, 0 contract problems; fresh 2 of 2. The seven new scenarios: 9, 11, 6, 8, 3, 7 and 1 exchanges |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair) | `kotlin-1` and `rust-2` (after rebasing onto S3a): 4,765 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `./tools/verify fixture-parity` | Pass: 257 tests |
  | `tools/dev/rust-gate check` (after rebasing onto S3a) | Pass in 195 s: format, boundaries, contract, Dart client, clippy, 945 tests, doctests, dependencies, guest dependencies, guests, guest packages, plugin kit, workspace-hack |

#### Migrations in Rust (slice S1)

The `wordperch` binary creates and migrates the database itself (`wordperch_store::migrate`, in `crates/wordperch-store/src/migrate.rs`), before it listens and before the Kotlin child starts. It does so for serving and for `plugins install`, whatever `WORDPERCH_RUST_ROUTES` says. The child still runs Flyway, which then finds the schema up to date, applies nothing, and validates the history Rust wrote. Migrations do not move to Rust's own format until S9 (D2): the SQL files, Flyway's table and its rows stay as they are, so the Kotlin server can reopen the database at any point.

- **Order and messages.** The Kotlin `Store`'s, step for step. The state and assets folders are created and must be writable ("Grant the service write access to …"). The state may not be on a network file system ("Move the active SQLite state from … to a local filesystem."). Then the schema lock, then `upgradeFromCopy`: a leftover `.partial` is deleted, and a copy from before an interrupted upgrade is put back with SQLite's backup API. A database a newer build migrated is refused with Kotlin's sentence and left byte for byte. If anything is pending, the database is first copied to `wordperch.before-upgrade.sqlite3`: written to `.partial`, made private, synced and renamed. After that come Flyway's validation, the migrations, and the deletion of the copy. Last comes the installation row (`INSERT OR IGNORE`, a version 4 UUID as Java writes it). A refusal ends the command with "WordPerch could not start or run the command: …" and exit code 1, before anything listens.
- **Flyway's history, exactly.** Flyway 13.13.0's table and index text (`flyway-table.json`), `installed_by` as an empty string, `type` `SQL`, Flyway's CRC32 checksums, `installed_on` from the column's default, the time taken in milliseconds, and `success` 1. Each migration runs in a `BEGIN IMMEDIATE` transaction with its history row, except the five whose `.sql.conf` sets `executeInTransaction=false` (V8, V33, V55, V62, V78). Those run outside one and, if they fail, are recorded as failed, as Flyway records them. Validation is Flyway's: a failed, missing, renamed, changed or skipped migration is refused (out of order is off, `*:future` rows are ignored), and so is a non-empty database without a history ("Found non-empty schema(s) "main" but no schema history table. …").
- **The schema lock (D13).** A POSIX record lock (`fcntl` `F_SETLKW`, through rustix, no `unsafe`) on `.schema.lock`, the same kind Java's `FileChannel.lock()` takes, so a Kotlin process and Rust exclude each other. `flock` was not used: on Linux it never conflicts with a record lock, so it would not exclude Kotlin. A record lock doesn't exclude threads of one process, so each process also takes its own turn per state folder first, as Kotlin's `migrationLock` did.
- **Kept differences.** All of them err on the side of the data.
  - *Failure outside a transaction.* A migration outside a transaction that fails partway has its open savepoint rolled back and foreign keys switched back on before the failed row is written. Kotlin's Flyway leaves that to the connection's close. Either way the next start puts the copy back.
  - *Copy that can't be written.* The partial copy is deleted at once, where Kotlin deleted it at the next start.
  - *Syncing.* The state folder is synced after the copy's rename too.
  - *Folder that can't be made.* A state folder that can't be created gets the "Grant …" sentence, where Kotlin printed the JDK's bare path.
- **For the CLI slices (S2a, S2b).** `migrate` needs no server setting: `let folders = wordperch_store::Folders::from_env()?; wordperch_store::migrate(&folders.state, &folders.assets)?` reads `WORDPERCH_STATE_DIR` and `WORDPERCH_ASSETS_DIR` with Kotlin's defaults and normalisation. `Migrated` says which version it reached, how many migrations it applied and whether it put back a copy. On an error, print "WordPerch could not start or run the command: {error}" and exit 1. `Migrator` stands in for another build (`migrations`), stops at a version (`target`, with no installation row, as Flyway's `target` does) or prepares each connection (`on_connection`), for tests.
- **`/health/ready`'s storage half.** After `migrate`, `Store::healthy()` (the installation row) answers what Kotlin's readiness asks of the database. The route itself stays with Kotlin until S3b.
- **Tests.** In `crates/wordperch-store/tests/`:
  - `migrate.rs` checks the result against `tests/fixtures/store`. A new database has `schema.json`'s schema, settings and last step digest, and `flyway-table.json`'s table, index and every row column by column. A database Flyway left after each of its 0 to 81 migrations is finished to the same schema and rows. The file also checks the refusals: newer (byte for byte), unrecorded, changed checksum. And it checks recovery: a leftover copy put back, a failed migration outside a transaction, a full disk (`SQLITE_FULL`), a read-only folder or database, the lock held by another process, and no room for the copy (`ulimit -f` in a child process), each leaving the database as it was.
  - `continuity.rs` ports `UpgradeContinuityTest`, with the reader history in `tests/common/readers.rs` ported from `ReaderHistory.kt`: the walk one migration at a time, its digest against `schema.json` at each step and Flyway's rows at the end.
  - `interrupted.rs` ports `InterruptedMigrationTest`. A child process ends itself (`exit`, as a kill would) at the end of each of the 81 migrations, and after the first statement and before the commit of each of the five outside a transaction. Then a second child starts normally, and the test checks the history, the copy, the reader's facts, the integrity check and the foreign keys.
  - `data_migrations.rs` ports the upgrade halves of `WorkCopyMigrationTest`, `LibraryMembersMigrationTest`, `LibrarySourceTest` and `ChapterCompletionTest`.

  `tests/integration/kotlin_reopen.py` runs the in-tree Kotlin server against what Rust did, and Rust against what Kotlin did (see its header).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-store` tests | 63 pass. New: `migrate.rs` 14, `continuity.rs` 3, `interrupted.rs` 1 (81 migrations, 91 interruptions), `data_migrations.rs` 5, each child process counted apart, and 4 unit tests in `src/migrate.rs` |
  | `kotlin_reopen.py` against the in-tree Kotlin server | Pass. The child's Flyway logged "Schema "main" is up to date" and applied nothing; 81 rows, `installed_by` empty; Kotlin alone reopened it and the front door again. A database at its 60th migration was finished (21 applied). The front door was killed 8 times and the Kotlin server 10, 9 of them with the copy from before the upgrade left (the front door with 60 to 74 rows, Kotlin with 60, while copying or in its first migration), and each time the other server finished the upgrade. The front door waited while another process held `.schema.lock`. Both refused a newer database with the same sentence and left it byte for byte |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), before S5a and S5e | `kotlin-1` and `rust-2`: 4,823 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `tools/dev/rust-gate check`, after rebasing onto S5a and S5e | Pass in 409 s: 995 tests |

#### Every statement prepared (slice S1b)

`cargo xtask sql-check` (`xtask/src/sql/`), a step of `tools/dev/rust-gate check`, reads the server crates' code with syn, leaving out test code, and prepares every SQL statement it finds against a database `wordperch_store::migrate` creates: literals and constants passed to rusqlite's statement calls, other literals that start with an SQL keyword, and `format!` statements whose holes are constants or locals with a known set of values (each variant is prepared). A failure names the file, line, function and SQLite's message. Statements built from run-time values are listed with a reason in `xtask/src/sql/allowed.rs`, keyed by file and function; an entry that no longer matches fails the check, and only tests check what those functions build. On landing it checked 860 statements in about two seconds and found none broken. This is acceptance item 1's statement-prepare test.

#### The relay (slice S2c)

`wordperch relay` runs in Rust: the service in `crates/wordperch-server/src/relay.rs`, its APNs client in `wordperch_notify::apns`, both ports of Kotlin's `push/Relay.kt`. The binary takes exactly `relay` before it reads any server setting, as it takes `agents check`. The relay reads only the `WORDPERCH_RELAY_*` settings and opens no database. Any longer command line still goes to Kotlin, which answers with its usage. The general split of `Settings::from_env` is left to slice S2a.

- **Start-up.** Kotlin's order and messages: the key file and the key, its ID, the team, the topic and service, the secret (at least 32 UTF-16 units), then the port and address. Each failure prints "WordPerch could not start or run the command: …" and exits 1. The messages are Kotlin's, the JDK's and Netty's: `Set … for the relay.`, the path of a missing file, `Is a directory`, `Input length = 1` for a key that isn't UTF-8, the JDK Base64 decoder's messages (ported with its rules), `java.security.InvalidKeyException: invalid key format`, `For input string: "…"` (`Integer.parseInt`), `port out of range:…`, `null` for an address that doesn't resolve, and `Address already in use`.
- **Service.** Served by hyper directly, not axum, so the replies are Ktor's byte for byte: title-case headers in Ktor's order, no `Date`, `Content-Length: 0` on an empty reply but none on `HEAD`, and `Connection: close` only when asked. `POST /v1/wake` is the one route. Paths are matched as Ktor matches them: empty segments are skipped, each segment is percent-decoded, and a trailing slash makes a different path. Any other method on that path gets 405, and any other path 404. The secret is compared in constant time with what follows `Bearer `, with the header read as ISO-8859-1. The body is cut at 2,000 UTF-16 units before it is read. `token` and `collapse` are read as kotlinx's `jsonPrimitive.content`: a number as written, `null` as `null`. An object or array there gets Ktor's 500 with kotlinx's message as plain text. Otherwise the answer is 400, then 202, 410 or 502 from APNs.
- **APNs client.** Kotlin's ES256 provider token (`{"alg":"ES256","kid":…}`, `{"iss":…,"iat":…}`), made again after 40 minutes. Kotlin's headers and body. `200` means sent. `410`, `BadDeviceToken` or `DeviceTokenNotForTopic` means gone. Anything else, a failure included, means retry. It speaks HTTP/2 only, through hyper's own client: over TLS it offers only `h2`, with Mozilla's roots on *ring*. It keeps one connection open, allows ten seconds to connect and fifteen per wake-up. reqwest's `http2` feature is not used: it turns on hyper-util's, and with it HTTP/2 prior knowledge on the front door's listener, which Kotlin never offered. hyper's `http2` adds one crate, `h2` 0.4.21.
- **Test address.** `WORDPERCH_RELAY_APNS_BASE` exists in Rust only, for tests. It accepts only `http://127.0.0.1:<port>/` or `localhost`. Anything else stops the relay.
- **Kept differences.**
  - *Keys.* *ring* needs the public key inside the PKCS#8 document, and P-256. Apple's `.p8` files always have both. A JDK-made key without the public key, or a key on another curve, is refused with "invalid key format", where Kotlin started.
  - *kotlinx leniency.* kotlinx accepts an unquoted word as a value, so `{"token":abab…}` woke a device on Kotlin. Rust reads standard JSON and answers 400. A declared request charset is ignored: the body is read as UTF-8.
  - *Ktor bugs.* After an unhandled exception's 500, Ktor left the next request unanswered. Rust answers it.
  - *HTTP layer.* The HTTP layer differs from Netty on malformed requests. hyper answers a request line it can't parse with an empty 400 where Netty adds text. It closes the connection on `Transfer-Encoding` together with `Content-Length` where Netty answers 400 with text. It still answers a client that half-closes its side, which Netty drops.
  - *Ports.* Port digits are ASCII only. `Integer.parseInt` also reads other scripts' digits.
  - *Stopping.* `SIGTERM` ends the process at once by the signal, so the shell sees 143 as with the JVM, without Ktor's grace period.
- **Tests.** `wordperch-testkit::apns` is the APNs stand-in: HTTP/2 without TLS on loopback, recording each request and answering queued replies. `apns::key()` makes a fresh key in Apple's layout, so no key is ever a literal. `wordperch-notify` (5 tests) ports `RelayTest`: a silent, signed wake-up over HTTP/2 whose token verifies; token reuse; the outcomes; the JDK decoder's messages; the key file's errors. `crates/wordperch-server/tests/relay.rs` (4 tests) runs the binary: every start-up refusal, Kotlin's replies byte for byte, and wake-ups through the stand-in. No test reaches Apple.
- **Differential check.** Kotlin's distribution at 188f1375 and the Rust binary were run on the same requests and settings, inside `unshare -rn` (loopback only, checked unreachable first). Requests that needed APNs therefore failed with no packet leaving the machine, giving 502 on both sides. Of 68 cases, 17 start-ups (exit status and message) and 51 requests, 61 were identical. The seven that differ are the kept differences above: `relay now` (Kotlin's usage through the front door's Kotlin child, here run without one), three requests after a 500, a request line that doesn't parse, `Transfer-Encoding` with `Content-Length`, and an unquoted token.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-notify` and `wordperch-server` tests | 36 passed, 9 of them the relay's |
  | Kotlin against Rust, same requests and settings | 61 of 68 identical; the 7 others are the kept differences |
  | `tools/dev/rust-gate check` | Pass in 385 s: 930 tests |

#### `agents check` (slice S2d)

`wordperch agents check` runs in Rust (`wordperch_intelligence::providers::check`, a port of Kotlin's `AgentCheck`). The binary takes exactly `agents check` before it reads any server setting, so the command needs neither `WORDPERCH_KOTLIN_SERVER` nor valid server settings. Every other command line, `agents` with other words included, still goes to Kotlin, which answers with its usage as before.

- **Answer.** One compact JSON line with Kotlin's keys in Kotlin's order: `ready`, `environment` when the host can't run agents, `providers` (each with `ready` and `reason`), then `engine`, `proxy` and each program's `<program>Version`, `<program>Sha256` and `<program>Image`. Progress lines go to standard error. The exit code is 0, unless the check itself can't run (a mistyped `WORDPERCH_AGENT_OPEN_WEB` once an engine is found): then it prints "WordPerch could not start or run the command: …" and exits 1, as Kotlin does.
- **Reasons.** Kotlin's: `openai` waits (`accounts::OPENAI_WAITING`, now shared with the server's own refusal); a provider this build doesn't offer; OpenRouter's missing settings, then the server's own route check (`RouterRoute::from_env`), then OpenCode's archive; Codex's archive. Only when an agent provider is left does the check look for an engine.
- **Agents.** It uses the server's own pieces in Kotlin's order: one detection of a rootless engine, `Egress::supervised` with the bundled proxy (a proxy per agent provider, removed at the end), then `Images::manual`, the built-in plans with a temporary ledger, each image built, qualified (`ImageUpdates::check_now`) and verified. Images stay on the engine. `wordperch-agents` gained `Egress::supervised`, `Egress::close`, `Images::manual` and `bundled_egress_image`/`bundled_prepare_image`; the server's host is built from the same functions.
- **Household.** `household ai` runs the household's own Kotlin binary, so it is unaffected.
- **Tests.** `crates/wordperch-intelligence/tests/agents_check.rs` uses only the testkit's fake engine (rootless Podman and Docker) and synthetic programs and proxy. No agent program runs, and no real engine is asked anything. The lines without an engine are byte-for-byte those Kotlin's `agents check` printed for the same settings.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `agents_check.rs` (8 tests) | Pass: Kotlin's lines without an engine (no engine asked); no engine; refused routes; on rootless Podman and Docker two images built, qualified and verified, one proxy per agent provider and none left; a failed qualification; a program without a recipe; a proxy that can't start; a mistyped open web choice |
  | `wordperch agents check` against Kotlin's, same settings, no agent left to check | 8 of 8 lines identical, exit 0 (one with UTF-8 provider names run under a UTF-8 locale; the JVM prints `?` without one) |
  | `wordperch-agents`, `-intelligence`, `-server` tests | 230 passed |
  | `tools/dev/rust-gate check` | Pass in 415 s: 917 tests |

#### Reader writes after a snapshot (slice S2b)

`wordperch backup export-since <snapshot> <writes.json>` and `wordperch backup import-writes <writes.json>` run in Rust (`wordperch_store::writes`, a port of Kotlin's `ops/WritesSince.kt`), matched with the other commands in `crates/wordperch-server/src/commands.rs` (`Line::ExportSince`, `Line::ImportWrites`), exactly as Kotlin matches them; a near miss gets Kotlin's usage. They read only `WORDPERCH_STATE_DIR` and `WORDPERCH_ASSETS_DIR` (`Folders::from_env`). No command line reaches the Kotlin server any more, so `kotlin::exec_command` is gone.

- **Export.** Kotlin's checks in its order and with its messages: a new output file, the server's database, then the snapshot. A snapshot folder is checked as `backup verify` checks it (`snapshot::verify`); a household snapshot's `data/state` or a bare database file is taken as it is. The server's database is opened read-only and `query_only` with the snapshot attached, so nothing is migrated or written. Then come both integrity checks, the same installation, and both schemas. The rows are Kotlin's statements for the 15 kinds, and the file is kotlinx's `prettyPrint` byte for byte: columns in Kotlin's order, an empty list left out, a decimal as `Double.toString`, `exportedAt` as `Instant.toString` with nanoseconds. It is staged owner-only beside the destination and renamed into place. The printed line is each kind's counts in compact JSON.
- **Import.** `migrate` first, as Kotlin's store did when the command touched it, then Kotlin's file checks and one `BEGIN IMMEDIATE` transaction. Each changed row is filtered to the table's columns, skipped and named if its reader, book, edition or note isn't there, and replayed in a savepoint: inserted, kept as the newer, the same, or updated, comparing the kind's order columns as JDBC's `getLong` reads them. A row the database refuses is rolled back to the savepoint and skipped with SQLite's message, cut where Kotlin cuts JDBC's. A removed row is deleted only where it still matches the snapshot exactly. A value that is not text, a number or `null`, or a row without its key, stops the whole import with Kotlin's message, and nothing is written. The printed line is `applied`, `keptNewer`, `removed` and `skipped` in compact JSON, each in the order its names first came up.
- **Kept differences.** None shows with a writes file either server wrote or with a healthy database.
  - *A file that isn't JSON or has an unknown field* is refused by both, with serde's message instead of kotlinx's.
  - *A SQLite failure* is reported with SQLite's own message, without JDBC's `[SQLITE_…]` prefix.
  - *A column holding an infinite decimal* is refused at export. Kotlin wrote `Infinity` into the file, which no JSON reader, Kotlin's included, accepts.
- **Tests.** `crates/wordperch-store/tests/writes_since.rs` ports `WritesSinceTest` on the reader walk of `tests/common/readers.rs`: the rollback with edits on both sides, a note on a book the restored server doesn't know, a second import changing nothing, other installations refused, a household snapshot and a bare database file. It adds the refusals with Kotlin's messages and a row the database refuses. The rollback restores with `snapshot::restore` (S2a). `crates/wordperch-server/tests/commands.rs` runs both command lines through the binary with no server setting: an export never creates the database, an import migrates first, and an export and import of a fresh install round-trip. `tests/integration/writes_since.py` runs both servers on disposable installs made with Kotlin's `admin claim`, `backup create` and `backup restore`: each server's export is imported by each server (seed ids `5ef02b00-…`). The rows include text that JSON escapes, a decimal kept in an `INTEGER` column, a number past a double's precision, a row the database refuses and a note revision on an unknown edition.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-store` and `wordperch-server` tests, after rebasing onto S2a | 97 pass: 5 new in `writes_since.rs`, 1 in `tests/commands.rs`, and the command-line matching |
  | `writes_since.py` against the in-tree Kotlin server, after rebasing onto S2a | Pass. Both exports printed the same counts, and their files (10,869 bytes) were identical but for `exportedAt`, both mode 0600. The four imports (Kotlin's export into Kotlin and Rust, Rust's into Kotlin and Rust) printed the same line (14 kinds applied, 1 kept newer, 4 removed, 3 skipped) and left the same rows, with their SQLite types, in all 15 tables; a second import of each printed the same line and changed nothing. The 10 refusals gave the same message and exit status 1 on both servers, with no file written and no row changed |
  | `tools/dev/rust-gate check`, before S1b and S2a | Pass in 1,012 s: 1,001 tests |
  | `xtask sql-check` after rebasing onto S1b and S2a | Pass: 894 statements. The statements built from each kind's columns are listed in `xtask/src/sql/allowed.rs`, and the two that read the attached snapshot (`snap.`) as statements meant not to prepare alone |

#### API keys on every route (slice S3a)

- **One check before every route** (`crates/wordperch-http/src/api/script_keys.rs`). Kotlin's `enforceApiKeys` runs before routing on every request the front door answers, the plugin routes' own check (M9 slice 10) folded into it: a first `Authorization` that is a script key in `ApiKeys.bearer`'s form is authenticated in one write transaction (its last use touched at most once a minute), a key that isn't live gets 401 `api_key_invalid`, and one without the scope the route needs, or on a route no key may call, gets 403 `api_key_scope`. `ApiRoutes` is `wordperch_accounts::keys::scope_for`, read below the base path, `HEAD` as `GET`. Every request a live key makes goes to `api_key_use` beside the reply with the full path and its status, a refusal and a 429 included. Any other `Authorization` (`Basic`, an agent token, a key out of form) is left alone, so a request no longer goes to Kotlin for carrying one. OPDS and `/mcp` still take only their own header (a single `Basic`, a single agent or turn token) and give any other to Kotlin. Health, the release, its notes and the web reader's files refuse a key too, once Kotlin is ready (nothing there is a key's route); with routes off they go to Kotlin as before.
- **What a key does once allowed.** A reader's key is `readerToken()`: the routes read it as the reader's grant (`reader::grant` → Kotlin's `keyGrant`: the key's reader, active in this library, no session, limited to the key's libraries, cursors marked `display`). The owner's key acts as the owner on Admin (`ownerKey()`), except on `GET /admin/intelligence`, which reads the owner cookie itself (403 `owner_required`, as in Kotlin), and either key passes the `Origin` check (`trustedMutation`). The reader permissions check (`enforceReaderPermissions`) reads the key's reader, nobody for the owner's.
- **A reader's key in the reader cookie** acts as its reader on every Rust route, never touched or logged, as `keyGrant` does: `/me`, `/me/keys`, devices and pairings, sign-in methods, the OIDC link, Intelligence settings, voice, automations and plugins. Where Kotlin then needs a session the key hasn't (`grant.session`, `studySession()`: the evidence writer, a TV's share and move, shared reading, push devices, Study's tickets, X-Ray's offer), the front door answers Kotlin's 500 `Required value was null.` at the same point. The C1 and C2 hand-backs (an API key in `Authorization` or in the cookie) are gone.
- **Conformance.** `suite/script_keys.rs`, three scenarios after the plugin ones: a reader's key with every reading scope on each reading route (lists, Home, search, a book's page, its next issue and cover, notes, bookmarks, notebook, note search, highlights and their export, progress, stats), a note and a bookmark made, changed and deleted with no `Origin`, then refused on Admin; a key with `library:read` alone refused on notes, highlights, progress and a new note. A reader's key in the cookie on `/me`, the shelf, highlights, `/me/keys` and sign-in methods (its uses still 0), `Basic`, an agent token and a short key beside a cookie (200), an unknown key (401) and the revoked cookie (401). The owner's key on every Admin page a key may read, three changes with no `Origin` refused for what they name, the shelf, the key list and highlights refused (403 `api_key_scope`), Intelligence's page (403 `owner_required`), `/health/live` (403), then revoked (401). Each use is waited for in turn, so both servers log them in the same order, and `api_key_use` and `api_key` are compared after the run. The key lists themselves aren't recorded where keys were made in the same second (they list in the order of their random ids), nor are stats (a finished book's time is the second each server wrote it) or Admin's jobs (`prepare`'s page jobs end in whichever second each server draws them).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-accounts` and `-http` unit tests | Pass: `scope_for` reads `ApiRoutes` as Kotlin does (segments, `HEAD` as `GET`, no empty segment), an owner key is the owner only with `admin` |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on slice S5c | `kotlin-1` and `rust-2`: 4,720 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | the same with `WORDPERCH_RUST_ROUTES=off` | 4,720 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc`, before the rebase onto slices S5b and S5c | 190 of 190 scenarios, 4,508 exchanges, 0 contract problems; fresh 2 of 2. The three new scenarios: 32, 11 and 18 exchanges |
  | Kotlin child stopped with `SIGSTOP` | With a reader's and the owner's key, the front door answered the shelf, highlights, notebook and stats (200), Admin's settings and jobs (200), the reader's key on Admin and the owner's on the shelf (403), `/health/live` (403), an unknown key (401), and the reader's key in the cookie on `/me`, the shelf and `/me/keys` (200); the reader key's uses listed all five, refusal included |
  | `tools/dev/rust-gate check`, before the rebase | Pass in 368 s: format, boundaries, contract, Dart client, clippy, 908 tests, doctests, dependencies, guest dependencies, guests, guest packages, plugin kit, workspace-hack. After it: clippy, and the `-accounts`, `-http` and `-conformance` tests (85), pass |

#### Search (slice S5b)

- **Routes Rust answers** (`crates/wordperch-http/src/api/search.rs`), live: `GET /search?query=` and `GET /display/search?query=`, in Kotlin's order. The library must be served, then a TV needs its cookie; the query is trimmed and may hold 100 UTF-16 units: a reader's longer one is 422 `invalid_catalog_query` before their cookie is read, a TV's 422 `invalid_catalog_cursor` after its cookie, both before the reply is private. An empty query gets no top book, no suggestion and every list empty, without reaching Kavita. Otherwise, once the reader's catalogue is ready, one read gives the series whose name or writers match (`{series writers}` full-text query; with no words in it, every series), the 30 books that match by title, the writers whose own names hold every word as the start of a word, accents and case aside, most books first, and, when nothing matched and the query has three letters, the nearest spelling. Every field is written, as Ktor's `Json` writes them, writers with `read` 0 and `unread`.
- **People met so far.** For a query of three letters, the first six books the reader has started (most recent first, ties in the order Kotlin's `HashMap` of their states iterates: `wordperch_library::catalog::states::{reading_states_ordered, started}` with `java::hash_set_order`) are searched one by one: a book the catalogue lists and the reader has an edition of is read from that edition at their confirmed reach (`catalogScope`); any other goes through the library and is prepared if need be (`readScope`). A book that fails there adds nobody, as Kotlin's `runCatching` leaves it out. The names come from X-Ray's book index (`wordperch_domain::intelligence::xray::people_matching`, Kotlin's `contains(ignoreCase = true)`), most mentioned first, at most eight.
- **The rules** (`wordperch_library::catalog::search`): `folded` (NFD without non-spacing marks, lower case), `View::authors_matching` (the index finds the books, each writer's own name must hold every word; `View::authors` gained Kotlin's `only` list), `View::names` (titles, series and writers as one `UNION`) and `nearest_spelling` (Damerau-Levenshtein over UTF-16 units, one edit up to four letters, two up to eight, three beyond; whole names first, then single words of three letters unless the query has a space).
- **Reading apps.** OPDS search and the MCP `search_library` tool (`browse::app_search`) now run the whole search, people included, and keep its books, as Kotlin's `appSearch` and `agentSearch` do.
- **What stays in Kotlin.** A query that isn't UTF-8 once percent-decoded, an API key and a library Kotlin couldn't be asked about, as elsewhere (S4, S3a). The notes search (#272) is unchanged. Since slice S4, a catalogue that isn't ready gives Kavita's own search in Rust.
- **Tests.** `SearchSpellingTest` and `XrayTest.searchFindsOnlyPeopleMetSoFar` are ported (`catalog::search::tests`, `xray::tests`); `tests/catalog_sync.rs` searches a synced catalogue for writers by their own names, in any order and without accents, lists its names and suggests spellings.
- **Conformance.** `suite/search.rs`, after the assistant scenarios: the Archive reader and their TV search titles, accents, writers' names in any order, punctuation only, near misses and nothing, with `q=` for `query=`, a repeated `query` and a `%FF`; the first reader and their TV find Mara and Jory where they have read, in any case, and nobody for two letters; 100 units (also with spaces and two-byte letters) pass, 101 and 51 emoji are refused in each order; signed out, forged, and each other's cookies. No seed rows were added. The writers' cover mask (`compare::chosen_by_id`) now covers a search's writers too: their cover is `min(book_id)` over the IDs each server gives the books it syncs, as in the list of writers.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-library`, `-domain`, `-conformance` unit tests | Pass: `SearchSpellingTest`'s three, `XrayTest.searchFindsOnlyPeopleMetSoFar`, a synced catalogue's writers, names and spellings, and the search's writer cover mask |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair) | `kotlin-1` and `rust-2`: 4,547 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | the same with `WORDPERCH_RUST_ROUTES=off` | 4,547 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc` | 189 of 189 scenarios, 4,547 exchanges, 0 contract problems; fresh 2 of 2. The two new scenarios: 56 and 44 exchanges |
  | SIGSTOP spot check (Kotlin child stopped) | `search` answered 200 in 1 to 4 ms for a title, a name, nothing and an empty query, 422 for 101 letters; `display/search` 401 without a TV, in under 1 ms |
  | `tools/dev/rust-gate check` | Pass in 304 s: format, boundaries, contract, Dart client, clippy, 923 tests, doctests, dependencies, guests, plugin kit, workspace-hack |

#### A book's page, its next issue and a TV's open (slice S5c)

The front door answers a book's own routes, as Kotlin's `Library` does (`crates/wordperch-http/src/api/detail/`):

- **Routes.** `GET books/{id}` (the book as a shelf lists it), `GET books/{id}/detail` and the TV's `GET display/books/{id}/detail` (`bookDetail`), `GET books/{id}/next-issue` and the TV's twin (`nextIssue`), the TV's `POST display/books/{id}/open` (`openDisplayBook`), and `POST books/{id}/read-to-place` and the TV's twin (`countReadToPlace`). Each refuses in Kotlin's order: Intelligence's permission first for read-to-place, then the origin, the session, the book. None is rate-limited, as in Kotlin.
- **Prepare called directly.** A book's page prepares a book not yet prepared when the reader can read it, and a TV's open always does, through `api::prepare::prepare`, no longer through Kotlin's call to `/internal/prepare`. A page swallows a failed preparation, as Kotlin's does; an open returns it.
- **The page.** The catalogue's facts (the series' books when it has more than one, from Kavita, sorted as a series), what the library says about the book or its series, the reader's place (chapter, minutes and words left, from `wordperch_library::catalog::states::position`), Kavita's newer progress, an open loan the reader borrowed, sections with their study and reader notes and words, and the book's last 24 study notes.
- **Next issue.** A series in the catalogue gives the next book by number, then position, with the numbers missing between (none for a reader who hides missing volumes). A book alone in its library is followed by its `ComicInfo.xml`: the series and number read from the copy WordPerch prepared (`prepare::comic_issue`), then Kavita's books with that series' name.
- **A TV's open.** The place joins the reader's checkpoint and Kavita's live progress, whichever is newer (`wordperch_reading::position::opening_place`); a section's offset is clamped to its text.
- **Read to place.** Every section before the reader's checkpoint, and the checkpoint's own up to its offset, is saved as read (`wordperch_reading::evidence::count_read_to_place`), answering the reader's confirmed reach.
- **MCP.** `get_book` and `get_reading_position` are Rust's: both build the book from the reader's page (`agentBook`), with read sections hidden for a book kept private from AI. No MCP tool goes to Kotlin for a book any more.
- **Lent copies.** A book another reader lent this one went to Kotlin before anything was written for it, on every route here and both tools. Since slice S8b it is read through the lender's access.
- **Tests.** `api::detail` unit tests: issue numbers as ComicInfo writes them, the numbers skipped between two issues, numbered books first, and how enrichments are titled and sorted. Conformance (`suite/detail.rs`), for the second reader and their TV on the stand-in's Archive: a series with a missing volume and a lone book, each route's refusals in order, the next issue with the missing volume shown and hidden, a TV's open, Intelligence turned off, and the first reader's prepared book on both. The comic scenarios ask the next issue and a TV's open of each comic, and the MCP reading scenario checks both tools' results and refusals.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-http`, `wordperch-library`, `wordperch-reading`, `wordperch-conformance` | 127 tests pass, the four `api::detail` tests among them |
  | `--compare kotlin,rust --oidc` (`tools/dev/rust-gate conformance`) | 4,556 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences. Rebased on search (S5b): 4,656 exchanges, 0 differences, 0 contract problems |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 4,556 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | Kotlin alone (`--server kotlin --oidc`) | 192 of 192 scenarios, 4,556 exchanges, fresh install 2 of 2, 0 contract problems |
  | Kotlin child stopped with `SIGSTOP` | `books/{id}`, both pages, both next issues, both read-to-places (`409`, no saved place) and the TV's open answered in 1 to 8 ms |
  | `tools/dev/rust-gate check` | Pass in 663 s: 921 tests |

  The first comparison differed only in `X-RateLimit-Remaining` on 21 pairing requests, in scenarios after the S5c ones: the first server's pairing window had ended before a paced scenario, the second's, started later, had not. `Context::pace` now makes the second server wait for its own window to end whenever the first starts a new one.

#### The owner's readers and sign-in admin (slice S5d)

- **Routes Rust answers** (`crates/wordperch-http/src/api/readers.rs`, the rows in `wordperch_accounts::owner_readers`), live: `GET /admin/overview`, `GET /admin/readers`, a reader's `GET`, `PUT` and `DELETE /admin/readers/{id}/permissions`, `PUT /admin/readers/{id}/sign-in` and `DELETE /admin/readers/{id}/sign-in/oidc`; and `GET /auth/methods` (`api/sign_in.rs`). Each refuses in Kotlin's order: Admin's reads want the owner (their key or session, 403 `owner_required`); the changes are `sourceOwner`, the owner's key or else a trusted `Origin` (403 `untrusted_origin`) and the owner's session, so a reader's key needs the `Origin` as a browser does. Then the reader's ID (not a UUID: 404 `provider_reader_not_found`), the body (415, 413 past 16,384 or 1,024 bytes, 422 `invalid_permissions` or `invalid_email`), then whether the reader is known, inside the write.
- **Private headers.** A reply is made private only once the change is written, so a reader missing while the page is read is refused with the private headers twice, as Kotlin's `permissionsPage` is; every refusal before that carries them once.
- **Permissions.** The owner's choice is kept as `owner`; `DELETE` keeps the limits, writes everything else as allowed with `groups`, then applies the groups the provider last named (`identity::apply_groups`), as Kotlin's `GroupPermissions.apply` does. Library IDs are read as `ProviderIdSerializer` reads them (a string, any other primitive as written, `null`) and written back as numbers where they are plain ones. Since slice S3c the body is read as Kotlin's strict `Json` reads it (`kotlinx::Literal`), and one it refuses gets Kotlin's 400.
- **The page** (`ReaderPermissionsPage`): the reader's name, permissions, who set them, the groups, the email, whether a provider account is linked, the AI usage summary, and the libraries the reader's own Kavita account lists now (`kavitaLibrariesOf`: by name in lower case, none when the reader isn't active here, has no key, or Kavita refuses or names another account).
- **The overview.** Readers, TVs and the last catalogue total are counted from their rows; a total with digits of another script is read as `toIntOrNull` reads it (slice S3c). The plugins and those waiting for approval are the front door's own host's, so with `WORDPERCH_RUST_PLUGINS=off` Kotlin answers. The sign-in covers are the active library's showcase slots. Uptime counts from the front door's start; the load is the JDK's: CPU from `/proc/stat` between two overviews, memory as `MemTotal` less `MemFree`, and the state folder's file system (`statvfs`, the new `rustix` dependency of `wordperch-http`).
- **`GET /auth/methods`** reads password sign-in and the provider from the database, private before they are read. With the installation key unknown (Kotlin can't be asked), Kotlin answers.
- **Shared state.** None: permissions, group permissions, sign-in emails and provider links are read from the database on every request by both servers, and no route here changes the provider's settings ([shared-state audit](rust-server-shared-state.md)).
- **Contract.** `changeAdminReaderPermissions` declares 413 and 415; `setReaderSignInEmail` 400, 413 and 415, as both servers answer them.
- **Conformance.** `suite/readers.rs`, three scenarios after the OIDC ones: the overview for the owner, a reader and nobody, and the readers list; a reader's permissions page, then each change refused in order (`Origin`, reader, ID, media type, size, six invalid bodies, an unknown reader), the owner's choice with numeric and named libraries, handed back to the groups and cleared; the sign-in email refused in order, set in mixed case with spaces, refused for the second reader as `email_in_use`, unlinking refused in order and done, then cleared blank and absent. The plugin lifecycle reads the overview while greeter waits for approval. Comparisons mask only the overview's `uptimeSeconds` and `health` values (`compare::measured`).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-http`, `-accounts`, `-conformance` tests | 99 pass after the last rebase, among them the routes, library IDs read as Kotlin reads them, the route's own permission checks, this machine's health, and the overview mask |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on slices S0 and S4 | `kotlin-1` and `rust-2`: 4,871 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | the same, rebased on slices S5a and S5e and Rust's migrations | 4,966 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `WORDPERCH_RUST_ROUTES=off`, rebased on slices S0 and S4 | 4,871 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc`, before the rebase | 200 of 200 scenarios, 4,768 exchanges, 0 contract problems; fresh 2 of 2. The three new scenarios: 5, 23 and 19 exchanges |
  | Kotlin child stopped with `SIGSTOP` | The overview, readers list, a reader's page, the owner's change and the hand-back to groups, setting and clearing the sign-in email, unlinking and `auth/methods` answered 200 in 1 to 18 ms; an unknown reader 404 in 1 ms |
  | `tools/dev/rust-gate check`, rebased on slices S0 and S4 | Pass in 564 s: format, boundaries, contract, Dart client, clippy, 955 tests, doctests, dependencies, guest dependencies, guests, guest packages, plugin kit, workspace-hack |

  The first comparison had 0 differences and 6 contract problems: both servers answered the new 413 and 415 refusals the contract didn't declare. One run after the rebase had 30 differences outside these routes, gone on the next: 29 `X-RateLimit-Remaining` values of pairings three apart, and the order of the TV's two feedback reports in `GET /admin/feedback`, which `suite/books.rs` sends in one second on one server and across two on the other while the list orders them by `created_at` alone. It came back once after the next rebase, the other way round, so the scenario now sends each report in a second of its own.

#### Library state and background work (slice S4)

Rust decides for itself whether the library is served, lists a reader's library before their first sync, reads lent books, and runs the whole job queue. The Kotlin child is no longer asked anything about its library.

- **Library served.** `Api::serves_library` (`crates/wordperch-http/src/api/served.rs`) ports `LibrarySetup.active != null`. There must be a first library, or else `WORDPERCH_KAVITA_URL`, which is then written as the first library as Kotlin's start does. Its address must pass `Kavita.parse` (HTTP only with `WORDPERCH_ALLOW_PRIVATE_HTTP=true`), the installation key must load and, for HTTPS, the CA bundle. A yes is kept for the life of the process, because Kotlin never stops serving a library once it does. A no is asked again each time. The front door's `GET /capabilities` question to Kotlin is gone. `library_served()` remains only as a wrapper that always answers, for the call sites that still match on it.
- **The missing states.** The reader and owner gates, a Kavita sign-in, plugins' views and registries, and the runners use the rule, so nothing forwards because Kotlin couldn't be asked (C3, C19). A route that needs the installation key or the Kavita client while neither is available answers Kotlin's 503 `reader_unavailable` (C10). A library membership change while nothing is served keeps the change, then opens the first library as Kotlin's `reload` does: `invalid_kavita_origin` or `invalid_kavita_ca` after the change is kept (C14).
- **Live listing.** Before a reader's first catalogue sync, Rust lists their library live from Kavita, as `liveShelf`, `kavitaShelf`, `authorsFor`, `seriesFor` and `searchFor` do. This covers the shelf on the web and on a paired TV, reading apps' feeds, an agent's `search_library`, writers and series. It uses sealed `live.` cursors that stay on Kavita's pages, the six-hour writer cache, the series ID mapping and the remembered catalogue total (C8, C9). Filters Kavita can't apply give an empty first page. An agent's visible-books check asks the library about a book the catalogue can't answer. `WORDPERCH_CATALOG_PAGE_SIZE` is read as Kotlin reads it (1 to 100, default 30).
- **Lent books.** Every per-book path that predates slices S5b and S5c reads a book another reader lent this one the way `withLoan` does (C7). That covers editions, with their download check and offline confirmation, the plain book check, titles and series names, and covers. The borrower's age limit applies, then the lender's own access. A lender who can no longer open or download the book ends the loan (`lender_lost_access`). The closing checks are the lender's, then the borrower's. A refusal from Kavita belongs to the lender's account.
  The book page's routes and tools (S5c) and a search's people in a started book lent to the reader (S5b) followed in slice S8b.
- **The job queue.** The front door adds `catalog-sync` and `jobs` to the child's `WORDPERCH_KOTLIN_OFF`, so Kotlin neither starts its queue, puts back interrupted runs, prunes, nor queues or runs a catalogue sync. Once the database is there, Rust's queue start (`jobs::Queue`) puts back every kind's interrupted runs with `wordperch_jobs::recover`, Kotlin's `Jobs.recover` statement. The `pdf_pages` and `catalog_sync` runners claim nothing before that. Rust's kind registry (`wordperch_jobs::kinds::Registered`) comes from its own rule and from whether the environment's `WORDPERCH_KOTLIN_OFF` turns catalogue syncs off. The catalogue runner takes every queued `catalog_sync` job, eight at once in the queue's order. A sync for a library that isn't the first fails with `library_changed`, as Kotlin's does when it has no catalogue open for that library. Those are a replaced source's syncs and those of a library beside the first. This build never serves a library beside the first (`LibraryWiring.shared` is `NONE`), so no member library has a catalogue to sync in either server. With catalogue syncs off, the runner doesn't start, as Kotlin then registers no `catalog_sync` kind.
- **Tests.** `wordperch-jobs` ports `aRestartResumesWhatADeadProcessLeftRunningUntilItKeepsDying`. `served.rs` checks that the environment's library is served once the key loads, and that a stored address Kotlin refuses serves nothing. The stand-in Kavita gained a third account (`third`, with the Archive) and Kavita's writers, collections and search. `serve.py` signs it in and holds its first sync back with a paused job (`5ef04000-0000-4000-8000-000000000001`). The `live` scenarios cover the shelf (43 exchanges) and its lists (14). The loan paths are compared by the existing covers, lending and inbox scenarios, which a borrower now gets from Rust.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `tools/dev/rust-gate conformance` | 4,778 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 (4,505 before rebasing on S3a, S5b and S5c) |
  | the same with `WORDPERCH_RUST_ROUTES=off` | 4,778 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc` | 196 of 196 scenarios, 4,714 exchanges, 0 contract problems; fresh 2 of 2 |
  | Kotlin child stopped (`SIGSTOP`) | Rust answered a Kavita sign-in, a live shelf with a `live.` cursor, a loan, the borrowed book's cover and notes, the loan's end and the owner's job list |
  | `tools/dev/rust-gate check` | Pass: 945 tests |

#### Home (slice S5a)

The front door answers Home (#99) for readers and TVs, the owner's Home controls and dates, and builds the household edition every hour (`api/home`, `wordperch_library::home`, ports of `Library.home`, `offlineHome`, `HomeRoutes`, `HomeEditions`, `HomeCalendar`, `HomeShelves` and `SeriesVolumes`).

- **Routes.** `GET /home` and `GET /display/home` once the reader's catalogue is ready and no search is asked, with the reader's `wpm` and `utcOffset`; with Kavita down, the books the reader can still read here (`libraryOffline`). `GET` and `PUT /admin/home`, `POST /admin/home/dates` and `DELETE /admin/home/dates/{id}`, each answered with the owner's view.
- **Still Kotlin's.** A date whose window passes `LocalDate.MAX`. A search (`query`) and its refusal past 100 characters, and a catalogue that isn't ready, which Kotlin lists live from Kavita, were Kotlin's until slice S8. A TV with a presentation waiting and the owner's controls while a local model was set were Kotlin's until slices S5f and S5h retired both. A body kotlinx refuses, a query Ktor decodes its own way and digits of another script were Kotlin's until slice S3c.
- **No model (D4, #271).** An edition is always the rules' one. The owner's view says `aiAvailable: false`, `ai: true` is refused with `invalid_home_change`, and the builder asks no model.
- **The hourly build.** 30 seconds after start, then every hour while a library is served, the front door builds today's edition when it is missing and tomorrow's. A change to the libraries (`library` hook) starts it over 30 seconds later, as Kotlin's reopened `Library` starts its own builder. Whenever the front door answers its own routes, the Kotlin child gets `home-editions` in `WORDPERCH_KOTLIN_OFF`, so it builds none.
- **Caches.** Kotlin's `everyBook` snapshot, `homeBookSets` and `curatedRows` are kept per catalogue version, which the front door raises at each catalogue write it makes (a sync's write, the works split, a library change), beside the `catalog` and `library` hooks. They are kept only while the front door runs the catalogue syncs. A reader's rows are built again when the catalogue, their libraries, age limit, day, hour, speed, history (compared as sets, as Kotlin's), themes or missing-volume notes change.
- **Days.** A reader's day comes from their clock's offset when it is a real one (UTC-14 to UTC+14); otherwise, and for the owner's view and the build, it is the server's date in its own zone, read through SQLite's `localtime` as for loans, until slice S5i read it with `java::system_offset`.
- **Conformance.** Three scenarios: Home for the catalogue reader and a TV paired for them at several speeds and offsets; the owner's controls (refusals, turning themes off and on, pinning, freezing), each read back on the reader's Home; and the owner's dates (refusals, adding, pinning, turning off, removing). The comparison masks the owner's random date IDs (`date-` and 8 hex digits). Home orders its daily picks by a hash of each book's ID, and each install gives the synthetic catalogue IDs of its own, and the rows after a full one take what it leaves, so even two Kotlin servers differ there. In these scenarios Next in your series is compared in title order, the picked rows' books are masked (each row's ID, title and reason are still compared), and a preview row's `sample` is compared by its length (`compare::daily_picks`). The reader's Home isn't read while an owner's date shows, since the rows after a themed one take what it leaves. The contract now declares the 400, 413 and 415 that both servers answer to `PUT /admin/home` and `POST /admin/home/dates`. `HomeShelves.key` is checked against Java's reading of SHA-256 (`keys_are_javas`).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `--compare kotlin,rust --oidc`, on S3a, S4, S5b and S5c | 4,885 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | The same with `WORDPERCH_RUST_ROUTES=off` | 4,885 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Before S4 | 4,782 exchanges on and off, 0 differences. Of three runs off, under a load average of 42, the first differed in pairings' `X-RateLimit-Remaining` from `ai_accounts` on, and the second in the order of two `admin/feedback` items sent in the same second, which S3a's script-key scenario reads |
  | Before S3a, S5b and S5c, on and off | 4,509 exchanges each, 0 differences, 0 contract problems |
  | `--server kotlin --oidc`, before S3a, S5b and S5c | 190 of 190 scenarios, 4,509 exchanges, 0 contract problems |
  | Kotlin child stopped (SIGSTOP), `home-editions` in its `WORDPERCH_KOTLIN_OFF` | Two reader Homes, the owner's view, a pin, a date added and removed, and the pin cleared: 7 requests answered in 0.07 s |
  | `wordperch-library`, `-http`, `-conformance`, `-server` tests | Pass, among them the calendar, dates, passages, curated-input sets and `keys_are_javas` |
  | `tools/dev/rust-gate check` | Pass in 169 s: 957 tests |

#### A reader's data taken away or put back (slice S5e)

The front door answers the three routes that take a reader's data away or put it back, as Kotlin's `AccountRoutes` and `Library` do (`crates/wordperch-http/src/api/reader_data.rs`, `wordperch_reading::{forget, restore}`):

- **Routes.** `DELETE me/books/{id}` (`forgetBook`), `DELETE me` (`deleteProfile`) and `POST me/import` (`importArchive`). Each refuses in Kotlin's order: the origin, then for a book an ID of 1 to 64 UTF-16 units (else `book_not_found`), the library and the session, the book. An import refuses an oversized `Content-Length` or a body past 32 MiB (`invalid_archive`) before its reply is private, the rest after. None is rate-limited, as in Kotlin.
- **Forgetting a book.** Study memory first, as Kotlin did: hook `study` for Kotlin's tickets and drafts, then Rust's own, whose unfinished `ai_operation` rows go in a transaction of their own (`/internal/forget-study`'s work, now called directly). Then, in one transaction once the reader is still signed in the same way, every statement of `ReaderAccountStore.forgetBook` in its order: the metadata schedules and batches, imports' legacy receipts, the edition-keyed tables, the accepted notebook changes kept for replay (their notes on the book dropped, `wordperch_library::suggestions::forget_book_results`), the notes with their suggestions, revisions and merges, then the book-keyed tables.
- **Deleting a profile.** The same study clearing for every book, then one transaction with foreign keys deferred: legacy receipts, the reader's private enrichment revisions, their automations' deliveries, the 71 personal tables in Kotlin's order (`plugin_reader_choice`, AI conversations and tasks, keys and the vault among them) and every session. The reply clears the reader cookie as sign-out does. The Kavita account and `library_reader` stay.
- **Importing.** The upload is an export's ZIP (the first `wordperch.json` in any folder, read from local headers as `ZipInputStream` reads them) or the JSON itself, read as Kotlin's `Json { ignoreUnknownKeys }` reads it, a smart shelf's unknown rules dropped. The library decides which of the archive's books the reader may open (`withBook`, at most 500); a book with places gets the reader's reading copy or one prepared now (`api::prepare::prepare`). One transaction then writes what fits, as `ReaderArchiveStore.restore` does: notes kept where the same file has them or found by their words (UTF-16 search, the section first, then the edition's sections in SQLite's order), with no automation event; bookmarks, places (a checkpoint saved as `import-…`), marks, ratings, completed chapters, reading time, finishes, goals while there are none, and shelves with their books. The report is Kotlin's `ImportReport`, every field included.
- **Kotlin's cases.** Text Rust's JSON reader refuses (kotlinx reads quoted numbers, lone surrogates and repeated keys its own way), bytes that aren't UTF-8, and a ZIP with a data descriptor, encryption, another method, ZIP64 sizes or sizes and checksums that don't add up went to Kotlin unchanged, until slice S8c read them as Kotlin does. A book another reader lent this one is theirs to forget or import into, as Kotlin's `withBook` allows, through S4's `any_copy`.
- **Tests.** `wordperch-reading`: the personal tables named once, needles, the book order, parse and unpack refusals, and against the real schema a book forgotten beside another reader's rows (the replay rewritten), a profile deleted with its plugin choice, and an archive restored twice. `api::reader_data` routes. Conformance (`suite/reader_data.rs`, last): the first reader exports, forgets the prepared book (refusals, then twice), imports the export, again, and an archive written here as JSON and as stored and compressed ZIPs; import refusals in order, with the cases Kotlin keeps; the second reader's profile deleted (refusals, the cookie cleared, signed out after). `serve.py` seeds an accepted notebook change on the prepared book and another (`reader_data_rows`, ids `5ef05e00-…`).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-http`, `wordperch-library`, `wordperch-reading`, `wordperch-conformance` | 154 tests pass, the three `reader_data` schema tests among them |
  | `--compare kotlin,rust --oidc`, rebased on S4 and S5a | 4,918 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | `--compare kotlin,rust --oidc` (`tools/dev/rust-gate conformance`), before S4 and S5a | 4,753 exchanges, 1 difference, 0 contract problems; fresh pair 28 exchanges, 0 differences. The difference is the order of two feedback items written in the same second, in the S3a scenario on Admin keys; it appears with routes off too, where Kotlin answers both |
  | The same with `WORDPERCH_RUST_ROUTES=off`, before S4 and S5a | 4,753 exchanges, 1 difference (the same feedback order), 0 contract problems; fresh pair 28 exchanges, 0 differences. A first run also differed in `X-RateLimit-Remaining` on 29 pairing requests, in scenarios before these, and not on the second |
  | Kotlin alone (`--server kotlin --oidc`), before S4 and S5a | 201 of 201 scenarios, 4,753 exchanges, fresh install 2 of 2, 0 contract problems |
  | Kotlin child stopped with `SIGSTOP` | Both imports, a 65-unit book ID, an unknown book and a signed-out `DELETE me` answered in 0.2 to 12 ms. Forgetting a book answered `204` after 30 s: hook `study` tries Kotlin three times, 10 s each, before the rows go |
  | `tools/dev/rust-gate check`, before S4 and S5a | Pass in 483 s: 949 tests |

#### The admin and backup commands (slice S2a)

`admin init-key`, `admin claim`, `admin recover`, `backup create`, `backup create-with-originals`, `backup verify` and `backup restore` run in Rust (`crates/wordperch-server/src/commands.rs`, Kotlin `Main.kt`'s `run`). Only `backup export-since` and `import-writes` still replaced the process with the Kotlin server, until slice S2b moved them too.

- **No server settings.** The settings are split: serving reads `WORDPERCH_KOTLIN_SERVER` and the server's settings, and `plugins install` reads only the account routes' settings. A command reads only what it needs: the state and assets folders (`Folders::from_env`) and, for `init-key`, `WORDPERCH_KEY_FILE`. This folds in S2c's `relay` and S2d's `agents check`, which had been matched ahead of the settings one at a time. `plugins install` now migrates before it looks at the switches. Its "`…=off` leaves plugins to Kotlin" answers go with the switches in S8 (D7).
- **Matching.** Command lines are matched as Kotlin matches them: the exact words and number of arguments. Anything else, `help` included (clap's help subcommand is off), gets Kotlin's usage: "WordPerch could not start or run the command: Usage: wordperch […]" on standard error, exit 1, and nothing created. `--help`, `--version` and other flags before the command stay clap's, as before.
- **Answers.** Kotlin's, byte for byte. The backup commands print the manifest as one line of compact JSON (`Manifest::to_line`, with `originals` left out when empty). `claim` and `recover` print the 43-character code. `init-key` prints nothing. Each failure prints "WordPerch could not start or run the command: …" and exits 1, with Kotlin's reason for every check it makes itself:
  - the owner states ("An owner already exists. Use admin recover.", "This installation has no owner. Use admin claim.");
  - `Required value was null.` without a key file, and the bare path of a key file that exists, is missing or isn't allowed (Java's `FileSystemException`);
  - every snapshot check, and "Choose a new destination directory.";
  - the newer-schema sentence.
- **The database.** `claim`, `recover` and `backup create*` create and migrate the database first, as Kotlin's lazy `store` did. `verify` and `restore` never open the live database, and `init-key` never touches it. `wordperch_accounts::owner::issue` writes the code's verifier (15 minutes, no attempts) and the `claim-issued` or `recovery-issued` audit row in one transaction.
- **Restore** (`wordperch_store::snapshot::restore`). It follows Kotlin's `restoreDatabaseBackup` step for step:
  1. Verify the snapshot.
  2. Stage a new folder beside the destination, refusing one that exists.
  3. Copy the database (owner-only) and check its digest again, then copy the originals and check that they match the manifest.
  4. Refuse a snapshot that has a migration newer than this build's, with the start's sentence.
  5. In one transaction, without foreign-key enforcement (Kotlin used plain JDBC), clear the 13 tables of sessions, devices, codes and grants. Also mark unfinished AI runs `unknown`, drop queued card grades and give reviews new IDs, pause metadata schedules and block their running jobs, empty the job queue, and fail study prompt jobs.
  6. Set `journal_mode=DELETE`, run the integrity and foreign-key checks, and move the folder into place.

  Destinations are made absolute and normalised as Java's `toAbsolutePath().normalize()` does, for `backup create` too.
- **Both directions.** A snapshot either server writes is verified and restored by the other with the same output. `tests/integration/database_backup.py` checks this with `WORDPERCH_TEST_SERVER=rust` (`crossed`): the plain and with-originals snapshots, every table compared after the restore, and the restored state recovered on both servers. Its `same_refusals` runs nine failing command lines on both and compares the exit codes and messages. With `rust`, the script's own command half now runs on the front door's binary.
- **Kept differences.**
  - *Unreadable manifest.* A manifest that isn't valid JSON, or has a field of the wrong type, is refused with "Invalid database backup manifest.", where Kotlin printed kotlinx's parser message.
  - *File and SQLite errors.* Those outside Kotlin's own checks name the operating system's or SQLite's reason, where Kotlin printed the JDK's or the driver's. A snapshot that can't be staged named a random temporary path in Kotlin, so it was never stable.
- **Tests.**
  - `crates/wordperch-server/tests/commands.rs` runs the binary with no server setting: usage refusals that create nothing, `init-key`, `claim` and `recover`, and `backup` create, verify and restore, with and without originals, each with its refusals.
  - `wordperch-store/tests/snapshot.rs` covers the restore's resets and refusals, an older build refusing a newer snapshot, a schema-48 snapshot with a compact manifest losing its local-model grants, unfinished runs ended as `unknown`, and the one-line manifest.
  - `continuity.rs` restores the walked database at the newest schema (the last case of `UpgradeContinuityTest`).
  - `wordperch-accounts` covers issuing codes.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-store`, `wordperch-server`, `wordperch-accounts`, `wordperch-jobs` | 132 tests pass |
  | `database_backup.py`, `WORDPERCH_TEST_SERVER=rust` | Pass: the commands on Rust, Kotlin restoring Rust's backups and Rust restoring Kotlin's, 9 refusals alike, the backup jobs (with the child stopped too) |
  | `database_backup.py` on Kotlin | Pass |
  | `tools/dev/rust-gate check` | Pass in 1,347 s: 1,010 tests |
  | `cargo xtask sql-check`, after rebasing onto S1b | Pass: 884 statements, the restore's resets among them |

#### Misses, redirects, readiness and the reader's files (slice S3b)

A request no route takes no longer goes to Kotlin. The front door answers what Ktor answers without a route of its own (`crates/wordperch-http/src/api/fallback/`):

- **Kotlin's routing tree.** Kotlin's `RouteTreeVectorsTest` writes its whole routing tree, with the plugin host on, to `crates/wordperch-http/src/api/fallback/kotlin-routes.txt` and fails when the file differs (`-Pwordperch.test.writeRouteTree=true` writes it again). `fallback::tree` reads it at start, moved below the base path as `route(base.ifEmpty { "/" })` places it, and resolves each request that reaches the fallback as Ktor 3.6's `RoutingResolveContext` does: empty segments dropped, each segment decoded on its own (`%2F` stays inside one), constants, parameters (never empty), tailcards, `<slash>`, methods, the voice socket's two headers (first value, any case), the rate limits' transparent wrappers and the reader's files (quality 0.1). A route found with a handler is Kotlin's, and the request goes to it unchanged. For a miss, the failure at the path's end with the highest quality, or deeper, wins, counted only below nodes of quality exactly 1 or -1: an empty 404 for a path, 405 for a method (no `Allow`), 400 for the voice socket without `Connection: Upgrade` and `Upgrade: websocket`. So `POST /` is 404 (the wrappers make the path's failure deeper than the root's method) while `DELETE /reader` is 405, and nothing below a parameter, a tailcard or the reader's files counts (`POST /api/v2/books/{id}`, `PUT …/enrichments` are 404).
- **What the front door answers.** In Kotlin's order: the script-key check (S3a), then the reader permissions Kotlin checks before routing (`requiredPermission`, ported as `fallback::permission`, 403 `permission_denied`), then a path with a malformed escape (400 `Url decode failed for` the whole target, as text), then the miss. A route found refuses a query it can't decode (400 `Unable to decode query parameters`) before it runs: `GET {base}` and `{base}/` (with a base path), `GET {base}/reader` redirect to `{base}/reader/` (302, the location only, the query dropped); `GET /health/ready` reads the installation's row (200 `{"status":"ok"}`, else 503 `storage_unavailable`); and a reader file Rust's own files didn't serve is Kotlin's 404 unless the name is there (plain, gzipped or a folder) or the path holds `.` or `..`, which Kotlin's `staticFiles` resolves itself (until slice S8c). Every answer waits until Kotlin has migrated the database, as an owned route does.
- **The voice socket** without its upgrade headers is no longer owned by `voice` (`Api::owns`): the fallback answers its 400 before anything else of the route, as Ktor's header selectors do.
- **The reader's bundle at start.** `wordperch_http::require_reader_client` ports `WebConfig.requireReaderClient`: before serving, the front door refuses a web folder that isn't the Flutter reader (the voice lab's bundle only for a loopback voice trial, `voiceTrial`), with its assets and a valid CanvasKit module, or a rollback bundle with `wordperch.js`, `sw.js` and valid Wasm modules, with Kotlin's message.
- **Rollback.** With `WORDPERCH_RUST_ROUTES=off` nothing changes: every request the front door doesn't serve itself goes to Kotlin, as before.
- **Not here.** A query Kotlin can't decode on the fixed paths (`/health/live`, the release, its notes and the reader's files Rust serves) is slice S3c's, and an exception no handler takes (500) is S3d's.
- **Tests.** `fallback::tree` checks the probes below against the tree, every contract operation and socket as found, and a base path of one and two segments; `fallback::permission` checks `requiredPermission` path by path; `reader.rs` ports `WebAppServingTest`'s two bundle tests and checks which misses stay Kotlin's. Before the commit, 10,071 requests (every route in the tree and its parent, its trailing-slash and extra-segment variants, with each of seven methods, and the voice socket with each set of headers) were sent to a Kotlin server alone and resolved by the tree: they agreed on every one, except the reader files that aren't there, which Kotlin's static handler answers 404 after finding its route, as the fallback does.
- **Conformance.** `suite/fallback.rs` gains a routing scenario (rate-limited routes' 405s, the root's `OPTIONS`, trailing slashes, a parameter's and a tailcard's 404s, `%65` and `%2F` in a segment, `/health/ready`) and `//`, a query on the redirects and the voice socket, and a missing reader file with a bad query.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-http`, `-server`, `-conformance` unit tests | Pass: the tree's probes, every contract operation found, base paths, `requiredPermission`, the bundle checks and the reader's misses |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on slices S1, S5a and S5e | `kotlin-1` and `rust-2`: 4,944 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0. A first run under a load average of 76 differed only in `X-RateLimit-Remaining` on 29 pairing requests, as noted for S5c; the rerun had none. Before the rebase: 4,849, 0, 0 |
  | the same with `WORDPERCH_RUST_ROUTES=off` | 4,944 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 (4,849 before the rebase) |
  | `conformance.py --server kotlin --oidc`, before the rebase | 207 of 207 scenarios, 4,849 exchanges, 0 contract problems; fresh 2 of 2. The new routing scenario: 20 exchanges |
  | Kotlin child stopped with `SIGSTOP` | The front door answered an unknown path (404), `DELETE /api/v2/release` (405), `POST /` and `HEAD /api/v2/books/x` (404), both redirects (302), `/health/ready` (200), `%ZZ` in a path (400), a missing reader file (404), the voice socket without an upgrade (400) and `PATCH /api/v2/me` (405), each in under 6 ms; `GET /api/v2/home`, still Kotlin's, waited until the child resumed |
  | `tools/dev/rust-gate check` | Pass in 449 s after the rebase: 1,005 tests. Before it, a first run failed once on `wordperch-agents`' `files_are_staged_only_on_podman` (a fake engine's exit status, unrelated), which passed three times alone and in the rerun (960 tests) |

#### Kotlin's own exceptions (slice S3d)

Where Kotlin answers with an exception no `StatusPages` handler takes, Ktor's 500 with the exception's message as plain text, the front door now gives the same reply instead of handing the request to Kotlin (decision D5). These are replies to stored state that doesn't read, which shouldn't happen; none is declared in the contract.

- **Unreadable stored JSON** (`wordperch_domain::thrown`, `Error::Unhandled`). kotlinx's `JsonDecodingException` message is rebuilt when the first token is wrong (`Unexpected JSON token at offset n: Expected start of the object '{', but had 'c' instead at path: $`, `EOF` at the end, the input cut as kotlinx cuts it past 200 UTF-16 units), for readers' preferences, a conversation's choice, a message's parts, provider, sent, scope and context, a task's provider, sent and steps, Study's kept state, the assistant's kept reply and pending choices, and an edition's metadata. A task whose status or origin Kotlin doesn't know is `first {}`'s `Collection contains no element matching the predicate.` Deeper decoding errors keep a generic message; only the status and type are certain there.
- **Text cut outside its range.** A stored block that starts or ends outside its section is `substring`'s `begin b, end e, length l`; half a surrogate pair is written as `?`, so its digest fails (`Stored block digest mismatch.`). A section's block that starts before its text in an Ask or Word scope (`ask_scope`), the turn's reach cut short and a sentence index past it are the JDK's `StringIndexOutOfBoundsException` messages.
- **The dictionary** (`WORDPERCH_DICTIONARY`) is read before the word's own checks, as Kotlin evaluates `LocalDictionary.at(…)`: bytes that aren't UTF-8 are `MalformedInputException`'s `Input length = n`, with the JDK decoder's lengths; a file that won't open names its path. A failed read is tried again on the next request.
- **Notes search** that SQLite refused (#272) went to Kotlin until the fix after the cutover (see "Notes search for operator words"), as does a book the book gate itself gives back to Kotlin (`running::error`). `KOTLIN_ANSWERS` is left for the book gate.
- **Hosts that can't be built** (C15). With plugins on, a plugin host that can't be built answers every plugin route with Ktor's empty 404, since Kotlin has no plugin routes then. An agent host whose settings are refused (`WORDPERCH_AGENT_OPEN_WEB`, the volume key) gives Admin's runtime routes the host Kotlin has while it runs no agents: no runtime, no images, no egress, the owner's probe still looking for an engine. A mistyped `WORDPERCH_AGENT_UPDATES` stops Kotlin from starting at all; it is reported as `daily` here.
- **OpenRouter's edge cases** (C16). `PUT /admin/settings` writes the change first, as Kotlin does, then rebuilds readers' routes from it: a free model Kotlin's `RouterRoute` refuses (OpenRouter's own router) is 500 `model`, and a refused `WORDPERCH_OPENROUTER_BASE` is `OpenRouter needs https` or `Failed requirement.`, in `OpenRouterProvider`'s order; the change stays written. A receipt's check with such a route, or such an address, asks no one, as Kotlin has no route then; a cost a `Long` can't hold is 500 `Overflow` after the reply was made private.
- **The vault's Kavita slot** (C17, `wordperch_accounts::kavita::{relink, unlink, same_account}`). `PUT /me/credentials/library/kavita` checks the trimmed key with Kavita: a key Kavita refuses is `invalid_credential`, any other failure Kavita's, another account (or the same id created at another time) `upstream_identity_changed`. Then, while the session is still current, the key is linked and the reader's link generation is new. `DELETE /me/credentials/{handle}` of the Kavita key removes it, makes the reader inactive and ends every session of theirs, in one transaction. A library whose client can't be made (its CA bundle) is 503 `reader_unavailable`, as S4 answers it elsewhere.
- **Conformance.** `suite/thrown.rs` and `suite/kavita_key.rs`, late in the suite: an assistant reply kept for `thrown-operation` that is a list, and an archived conversation whose message names its provider with a 301-character list (`serve.py` `thrown_rows`, ids `5ef03d00-`), each answered with Kotlin's exact bytes; readers' OpenRouter turned on with `openrouter/auto:free` (500 `model`, the change written) and back as it was; a Kavita key that's too short, another account's, and the reader's own with spaces; the second reader's key removed, their session gone, and their sign-in again through the owner's browser. `Client::thrown` sends such a request with a body, compared but not judged, as S0's `Client::unlisted` does without one.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Unit tests | Pass: `thrown`'s messages recorded with Kotlin's libraries on JDK 17 (kotlinx's first-token and cut inputs, `substring`, `charAt`, the UTF-8 decoder's lengths), a block past its text, readers' routes refused in Kotlin's words, a Kavita key relinked and unlinked |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on S4 | `kotlin-1` and `rust-2`: 4,837 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | The same, rebased on S5a and S5e | 4,932 exchanges, 25 differences (twice; 26 once, with the known `admin/feedback` order), 0 contract problems; fresh 28, 0, 0. Every difference is pairings' `X-RateLimit-Remaining`, 3 lower on Rust from `ai_accounts` on. `main` at S5e without this slice gives the same 25 on 4,918 exchanges, so they came before it |
  | the same with `WORDPERCH_RUST_ROUTES=off`, rebased on S4 | 4,837 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `conformance.py --server kotlin --oidc`, rebased on S4 | 210 of 210 scenarios, 4,837 exchanges, 0 contract problems; fresh 2 of 2. The four new scenarios: 2, 4, 4 and 5 exchanges, each 500 matching the bytes pinned in the scenario |
  | Kotlin child stopped with `SIGSTOP` | The kept turn and the conversation answered 500 with Kotlin's messages in 1 ms, a short Kavita key 422 and the reader's own 200 (5 ms), removing it 204 (3 ms), and `/me` 401 after it |
  | `tools/dev/rust-gate check`, rebased on S2a, S1b and S5d | Pass in 594 s: 1,026 tests, every SQL statement prepared. On S5e: pass, 974 tests. On S4, a first run lost `wordperch-agents`'s `files_are_staged_only_on_podman` to a race under load (137 for 0); it passes alone and in every run since |

#### Time zones (slice S5i)

The front door reads region zones (`Europe/Paris`) itself, from the system's time-zone database through `jiff` (decision D6), and no longer hands statistics or metadata schedules in a region's zone to Kotlin (C6). `wordperch_domain::java::{zone_of, zone, Zone, system_offset}` (`crates/wordperch-domain/src/java/zone.rs`) replace the fixed-offset-only `Zone::Region` seam.

- **`ZoneId.of`.** Offsets, `UTC`/`GMT`/`UT` prefixes and regions in Java's order, with each refusal's exception message (`Refusal::Invalid` is a `DateTimeException`, `Refusal::Unknown` a `ZoneRulesException`). A region must pass `checkName` and be in the database under exactly that name (`europe/paris` is refused, as in Java). The JDK's database differs from the system's in its names: it leaves out `EST`, `HST`, `MST`, `ROC` and `Factory`, which Rust refuses too, and adds the 13 `SystemV` zones, which Rust defines from the JDK's `systemv` rules (fixed offsets; daylight time on the last Sundays of April and October from 1900, with 1974's and 1975's dates). It also has `EST5EDT`, `CST6CDT`, `MST7MDT` and `PST8PDT` as links to `America/New_York`, `Chicago`, `Denver` and `Los_Angeles` (tzdb 2024b), where Nix's tzdb 2026e defines them with the US rules alone, which differ before 1967; Rust follows the JDK. Checked against all 604 of the JDK's zone IDs: every one but the nine below answers the same 4,000-instant sweep.
- **`Zone`.** The offset at an instant, the epoch day there, `ZonedDateTime.toString` (seconds only when there are some, `[Region]` unless the zone is its offset), the instant of a local time with the earlier offset where clocks go back and none in a gap, and `normalized()`.
- **Statistics.** `GET /me/stats` and `/display/me/stats` count days in any zone (`stats::stats` takes a `Zone`). A refused name is UTC, as `ReadingStatsStore.zone` makes it.
- **Schedules.** `next_run` is `nextRecurringInstantUtc` in any zone: a wall time in a gap skips that day, one that comes twice runs at the earlier. `nextRunLocal` is written in the schedule's zone. A paused schedule keeps its next run when given a zone `ZoneId.of` refuses; Kotlin then fails reading it back and rolls the change back, so Rust answers its unhandled exception, 500 with the message as plain text and the private headers, and writes nothing (`Zoned::Unreadable`, which also covers such a zone already stored). `next_run` is public for slice S5g's schedule creation.
- **The server's own zone.** Home's day without a client offset, the owner's Home view, the hourly edition and loan due dates use `java::system_offset` (jiff's `TimeZone::system()`: `TZ`, else `/etc/localtime`, as `ZoneId.systemDefault()` reads them) in place of SQLite's `localtime`.
- **Packaging.** The server package wraps `bin/wordperch` (`makeBinaryWrapper`) with `TZDIR` set to Nix's `tzdata`, so a release never reads the host's copy; the content helper and the Kotlin child inherit it. The development and gate shells set the same `TZDIR`, so tests read the release the package ships. `wordperch-domain` takes `jiff` with only `std`, `tz-system` and `tzdb-zoneinfo`: no bundled database.
- **Zones whose rules changed after the JDK's tzdb 2026b** (Nix's tzdb 2026e, read the same by Python's `zoneinfo`): Morocco (`Africa/Casablanca`, `Africa/El_Aaiun`) stays on +00 from 20 September 2026, and Alberta (`America/Edmonton` and its links `America/Yellowknife`, `America/Inuvik`, `Canada/Mountain`) and Manitoba (`America/Winnipeg`, `America/Rainy_River`, `Canada/Central`) stay on daylight time from November 2026. Rust answers by the new rules; of the vectors' zones only `Africa/Casablanca` is skipped (its instants and sweep). Every other name, instant, sweep and all 371 schedule cases match.
- **Tests.** `crates/wordperch-domain/tests/zone_vectors.rs` (the vectors' names with messages, instants, sweeps, and the `SystemV` zones against digests recorded from JDK 17), the module's own tests (Java's messages for 30 more names, `SystemV` gaps and overlaps), `crates/wordperch-study/tests/schedule_zones.rs` (every schedule case), and a region's days in `wordperch-reading`'s `account.rs`. Conformance: the statistics scenario adds half-hour and 14-hour regions, a `SystemV` and a linked name and three refused ones; the schedules scenario gives the paused schedule three zones Java refuses (500 each, nothing written, sent with S3d's `Client::thrown`, as the contract leaves that 500 out) and then `Australia/Lord_Howe`.
- **Not in this slice.** #272's notes search quoting, now a follow-up after the cutover. Schedule creation (S5g).
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-domain`, `-reading`, `-study`, `-library`, `-http`, `-conformance` tests | Pass: 192, among them every vector of `zones.json` but `Africa/Casablanca`'s and all 371 schedule cases |
  | `--server kotlin --oidc`, on S1 | 213 of 213 scenarios, 4,936 exchanges, 0 contract problems; fresh 2 of 2 |
  | `rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on S2a, S2b, S3b, S3d and S5d | 5,024 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | The same, rebased on S1 only | Two runs: 4,936 exchanges, 1 difference each, 0 contract problems; fresh pair 28, 0, 0. The first differed in an AI thread's `liveTask` (`a reader's account is listed…`), the second in the order of two feedback items written in the same second (S5e's note); neither came back in the other run, and no zone scenario differed |
  | The same with `WORDPERCH_RUST_ROUTES=off`, on S1 | 4,936 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Kotlin child stopped (SIGSTOP), on S1 | Statistics in `Europe/Paris`, `Asia/Kathmandu`, `SystemV/AST4ADT` and `EST`, the schedules, a schedule moved to `Australia/Lord_Howe` and one refused: 7 requests answered in 0.001 to 0.07 s |
  | `nix build .#wordperch-server` | `bin/wordperch` wraps `.wordperch-wrapped` with `TZDIR` at `tzdata-2026e/share/zoneinfo`; the content helper sits beside it |
  | `tools/dev/rust-gate check`, rebased on S2a, S2b, S3b, S3d and S5d | Pass in 568 s: 1,051 tests |

#### A comparison that doesn't depend on timing (slice S6, before the recording)

The golden recording is only worth keeping if the Kotlin-vs-Rust comparison gives 0 differences on every run, a loaded machine included. Three flakes seen at a load average of about 40, two more found while proving the fixes, and a sweep for others:

- **Pairings' `X-RateLimit-Remaining` from `ai_accounts` on.** The client tracks each bucket's window to pace scenarios, but it didn't count the TV's study tickets (`GET /api/v2/display/intelligence/operations/{id}` and its cancel), which Kotlin's `rateLimit(pairingLimit)` covers like the reader's: `client::bucket` stripped `/api/v2/display` and then looked for `/api/v2/intelligence/...`. When a server's window ended just before Study's three TV ticket reads, they started a new window the client never saw, so at the next pairing that server counted three more than the other. On `main` after slice S5e it showed every run (25 differences, Rust 3 lower from `ai_accounts` on); Rust's bucket counts exactly what Kotlin's does. `bucket` now matches both paths (unit test), and the NDJSON requests (`stream`, `post_stream`) note their window too. Two more gaps in `Context::pace` were closed: a scenario that paces twice got its first decision again (decisions are now keyed by scenario, bucket and how many times the scenario paced), and Study with an account paced before a run of model requests that can outlast the 20-second margin, so it now paces at its one request in the bucket.
- **The owner's feedback list.** Kotlin orders it by state, then newest first, and leaves items of one second in storage order (SQLite's rowid scan; SQL doesn't define it). Both servers run the same query, so they agree when items share a second on both, but items a scenario sends one after the other could share a second on one server and not on the other. Every scenario whose feedback reaches the list S3a's owner key reads now sends each item in a second of its own: Settings' idea and report, Books' reports (slice S5d's spacing) and Push's answers. The reply format and the comparison are unchanged.
- **A conversation read while its task ends.** Ask's and the account's conversation scenarios waited for the answer to be saved, then read the conversation; at a load average near 100 Kotlin still showed the task as `liveTask` once, a moment before it ended. `ask::answered` now also waits for `liveTask` to be empty, and the account scenario uses it.
- **Pairing rows at the end.** A paired TV's pairing row stays for Kotlin's two-minute replay window and goes when the next TV asks to pair, so whether a late one was gone when the databases were compared depended on each server's pace (once, routes off, Kotlin kept the `ai_accounts` TV's row). The suite now ends with `pairings past their replay window are cleared`: once 122 seconds have passed since the server's last exchange (the client notes it), a TV asks and gives up, and both servers clear every ended pairing.
- **Series ties.** `series_groups` (series list, search) picked the reader's current book in a series as the first most recent one while iterating a `HashMap`; Kotlin's `catalogSeriesOf` iterates `seriesOf`'s `buildMap`, SQLite's row order. `query::series_of` now returns that order (each book where its first row came, holding its last row's series), which SQLite gives regardless of the order of the IDs asked for (it walks the `book_id` index in sorted order).
- **Other hash iteration.** A clippy pass with `iter_over_hash_type` and `disallowed-methods` on every `HashMap`/`HashSet` iterator (`iter`, `keys`, `values`, `drain`, set operations), plus a scan for `into_iter` on hash-typed locals and hash-returning functions, found 33 places in the `wordperch-*` crates. Only `series_groups` could change a reply or a row; the rest sum, count, collect into sets, build `IN`/`NOT IN` lists, pick by a unique key, or manage in-memory pools. No struct with a hash field is serialised.
- **Results.**

  | Run | Result |
  |---|---|
  | `rust-gate conformance` (routes on), rebased on S3d | 5,008 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | `rust-gate check`, before the S3d rebase | 1,035 of 1,036 tests passed; `wordperch-agents::runtime files_are_staged_only_on_podman` failed once (the fake process exited 0 before `destroy` killed it) and passed 5 of 5 alone |
  | `rust-gate conformance` (routes on) with `stress-ng --cpu 20` alongside (load average 80 to 100), rebased on S2a, S2b and S3b, all six fixes | 4,994 exchanges, 0 differences, 0 contract problems; fresh pair 28 exchanges, 0 differences |
  | The same before the last rebase, without the pairing-row fix, three runs | 4,966 exchanges, 0 differences each; fresh pair 28, 0 |
  | The same with `WORDPERCH_RUST_ROUTES=off`, before the pairing-row fix | 1 difference: the `ai_accounts` TV's pairing row kept on Kotlin only, which the pairing-row fix addresses |
  | `main` before this slice (S3d's lane) | 25 differences, all pairings' `X-RateLimit-Remaining`, Rust 3 lower from `ai_accounts` on |

#### The integration harness on Rust (slice S7)

Every disposable server the integration scripts start is now the Rust `wordperch` binary, which still runs the packaged Kotlin server as its child until slice S8. `WORDPERCH_TEST_SERVER=kotlin` runs the Kotlin server alone, for slice S9's archive rehearsal.

- **The choice** (`tests/integration/servers.py`). `server_kind()` reads `WORDPERCH_TEST_SERVER`, `rust` by default. `rust_server()` is `WORDPERCH_RUST_SERVER` or `target/release/wordperch`. `installed_server()` and `packaged_server()` give a script the executable, or a release folder whose `bin/wordperch` runs Rust with `kotlin/` as its child, as the Preview's release does.
- **Preparation.** `serve.py` and `intelligence_demo.fixture_server` prepare the install with the Rust binary: its `admin` commands, its migrations and its front door. Only when every server asked for is `kotlin` does Kotlin prepare it. `--server` defaults to `rust`, and `--pair kotlin,rust` still compares the two. `conformance.py`, `database_backup.py`, `kavita_contract.py --wordperch`, `offhost_restore.py` and `tools/dev/stack.py` follow the same choice. `fixture_server` serves the Flutter reader whatever `flutter=` says: the Compose reader it chose otherwise (`apps/web-kmp`) is retired.
- **The image** (D10). `nix build .#wordperch-image` builds the server with `dockerTools.buildLayeredImage`: busybox, CA certificates, time zones, the service account 10001, owner-only state folders and the `WORDPERCH_*` defaults of `deploy/Dockerfile`. It is 96 MB compressed. `wordperch-image-kotlin-child` adds a headless JDK and `JAVA_HOME` for the child (435 MB), only for tests until S8. `tests/integration/server_image.py` loads it and adds this checkout's Kotlin server and Flutter reader, or with `--kind kotlin --revision R` an older Kotlin build and a stand-in reader. It prints a local tag for `portable_restore.py`, `flutter_container.py` and `upgrade_restore.py`. `upgrade_restore.py --build` makes both of its images itself: Kotlin from before the newest migration, then the candidate.
- **Fixed in Rust.** Each is now the same as Kotlin:
  - The indexed shelf pages by `WORDPERCH_CATALOG_PAGE_SIZE`, as Kotlin's `Library` does. It always used 30, so a smaller page had no `nextCursor`.
  - A Kavita certificate for another name is `upstream_tls_error`. It was `upstream_unavailable`, because `io::Error::source()` skips the rustls error that reqwest wraps.
- **Fixed in the harness.** Each of these failed on both servers:
  - `stack.py` unblocks SIGINT and SIGTERM for the server it starts. A blocked mask survives exec: the JVM unblocks its own signals, but the Rust server never saw the terminate and was left running. It also approves the plugin awaiting approval, not the JAR the Rust host lists as failed.
  - `flutter_kavita`, `flutter_notebook`, `note_suggestions`, `flutter_queues`, `study_home` and `intelligence_demo` had drifted from the Flutter client or the schema.
- **Running them.** Use Playwright's browsers from Nix, a JDK 17, `openssl`, and `flutter pub get` in `apps/flutter` for `flutter_contract`'s Dart probe. `offhost_restore.py local` runs Kavita's .NET program outside its image. On NixOS that needs `DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=1`, as no libicu is found.
- **Results**, with the Rust server built by `rust-gate conformance-build`. "Kotlin" is the reference run of the same scripts with `WORDPERCH_TEST_SERVER=kotlin`, trimmed to the browser checks once the owner cut verification (addendum).

  | Scripts | Rust | Kotlin |
  | --- | --- | --- |
  | 47 Flutter browser scripts (`flutter_accounts` … `flutter_voice`, with `flutter_contract` and `flutter_kavita`), `intelligence_demo`, `database_backup`, `note_suggestions --flutter` | Pass. `flutter_pages` and `flutter_owner` needed a second run under load | Run once, before the harness fixes: the same failures, plus `flutter_saved` and `flutter_owner`, which pass on Rust and were lost to a response-body race and a timeout |
  | `study_home` | Fails: Home's "Saved explanation" target is 31.6 px tall at 874×402, under the script's 44 px. This is in the Flutter UI | The same |
  | `kavita_contract --wordperch --flutter`, `--subpath`, `--private-ca`, `--same-origin-replacement` | Pass, after the two Rust fixes | Not rerun |
  | `intelligence_frozen`, `notify_frozen`, `plugins_frozen`, `kotlin_reopen`, `writes_since` | Pass | Each covers both servers by design |
  | `offhost_restore local --flutter`, `portable_restore` (Rust to Rust, Kotlin to Rust), `flutter_container`, `upgrade_restore --build` (Kotlin schema 83 to Rust 84) | Pass | Not rerun |
  | `rust-gate conformance` (`--oidc`, fresh pair), rebased on S2b and S3d | `kotlin-1` and `rust-2`: 5,006 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 | |
  | `tools/dev/rust-gate check`, rebased on S2b and S3d | Pass in 343 s: 1,044 tests | |

  These are skipped, with the reason:
  - **Retired Compose reader.** `admin_libraries`, `block_seams`, `escape_back`, `notebook_offline`, `note_proposal`, `player_flow`, `review_profiles`, `study_narration`, `tab_history`, `two_devices`, `web_text_selection` and `motion_preferences` drive the DOM of `apps/web-kmp`. They time out on the Flutter reader with either server and need a Flutter port.
  - **The shipping Compose web build.** `flutter_home`, `flutter_motion`, `flutter_shell_update` and `flutter_firefox` need it built at the shipping revision. That build downloads its Node toolchain.
  - **Hardware or a second host.** `android_emulator`, `flutter_android_*`, `flutter_apple`, `flutter_bravia*`, `flutter_iphone`, `flutter_native`, `flutter_safari`, `flutter_tv_update` and `offhost_restore rehearse`.
  - **Preview or live providers.** `preview_checks`. `local_enrichment_batch`, `local_study_prompt` and `intelligence_demo --compare` were skipped too, then retired with local models (slice S5h).
  - **No WordPerch server.** Libraries and tools, the Playground and Kavita-only checks, and the `test_*.py` unit tests.

#### Retirements (slices S5f and S5h)

Decision D4 retires three features instead of porting them. They go from the contract, the Dart client and both servers at once:

- **Local models** ([#271](https://github.com/StevenBuglione/wordperch/issues/271)): `localProviderStatus` (`GET /reader/local-provider`), `createLocalStudyPrompt` (`POST /editions/{edition}/study-prompt`), `queueStudyJob` (`POST /editions/{edition}/study-jobs`) and the provider kind `local_ollama`. Neither server reads `WORDPERCH_LOCAL_OLLAMA_MODEL`, `_DIGEST`, `_ORIGIN` or `_PINS` any more, so `ApiConfig::local_model` and its hand-back to Kotlin (C18) are gone: Ask, Study, the chat, AI settings and accounts, voice and `GET /providers` are the front door's whenever `WORDPERCH_RUST_INTELLIGENCE` is on. Kotlin builds no `OllamaProvider`, and Home's editions follow the rules (`homeModel` is never set). Admin → AI loses **Prepare titles** and **Local model access** in Flutter. `tests/integration/local_study_prompt.py`, `local_enrichment_batch.py` and `intelligence_demo.py --compare` went with them.
- **The voice-bookmark lab**: `prepareVoiceBookmark`, `commitVoiceBookmark`, `receiptVoiceBookmark`, `cancelVoiceBookmark` and `undoVoiceBookmark` (`POST /books/{id}/intelligence/bookmark/…`), Kotlin's `VoiceBookmarks.kt` and its test, Flutter's `lib/voice_lab`, `tools/dev/flutter-reader --voice-lab`, `tools/dev/package-voice-preview` and the `codex_voice_*` tools. `motion_preferences.py` keeps its own copy of the lab's disposable library. The tools run only at `1d93e258`.
- **Presenting on a display** (slice S5f): the four `/displays/{id}/presentation` operations. TV Home's `presentation` is always null; the field stays for TV builds that read it. Slice S5a's Home no longer hands a TV with a stored presentation to Kotlin, and its owner's controls are always Rust's.
- **Kept for frozen Admin builds.** `adminIntelligence`, `listProviderGrants` and `changeProviderGrant` still answer, with an empty list of models and grants and a refusal to grant, because every frozen Admin → AI visit asks for them. They go once no frozen build does. Reading, cancelling and listing stored study jobs stays too.
- **Stored rows.** No migration and no deletion: a database keeps its `local_provider_grant` rows, schedules, batches and jobs whose profile is a local model, `ai_preference` choices of `local:…`, `ai_operation` rows from `local-ollama`, `voice_bookmark_turn` and `display_presentation` rows. They read as "not configured", as on a server that never set a local model, which Preview and the household already are: the owner's lists are empty, a grant is refused (`local_provider_unavailable`), a choice naming a local model is refused (`provider_grant_required`), old jobs and receipts still list, and a stored presentation is never shown. Deleting a reader, a book's history or a TV still removes them, and Kotlin's sweep still deletes expired voice turns.
- **Frozen clients.** `tests/integration/test_frozen_clients.py` reads git history. The archived Kotlin clients (`flutter_shipping.SHIPPING`) never call a retired operation: their client library defines them, only the voice lab's own source set uses the bookmark calls, and nothing calls `localProviderStatus`. Every revision of `apps/flutter/lib` on main (48 since the move to Flutter, every Preview build among them) calls none of them, except `localProviderStatus` in Admin → AI's `OwnerSection`, which catches the error and shows it with **Try again** (`owner_test.dart` checks that with a bare 404). The bookmark calls lived only in the voice lab's entry point, which no reader build imports.
- **Slice S3b's mirrors.** Kotlin's routing tree (`fallback/kotlin-routes.txt`, written again by `RouteTreeVectorsTest`) and the ported `requiredPermission` patterns lose the retired routes, so the front door's fallback answers them as Kotlin now does.
- **Conformance.** `suite/retired.rs`, right after the catalogue scenarios: each retired operation, asked as both readers, the owner, a TV paired for the catalogue's reader and nobody, gets the framework's reply, an empty 404 (`POST` of `study-jobs` too, though reading the jobs stays). Then a presentation written into the database for that TV is not shown on its Home (read unrecorded: Home's other rows belong to slice S5a's scenarios), and goes when the TV is removed.

- **Results.**

  | Check | Result |
  | --- | --- |
  | `tools/dev/rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on slices S2b, S3d, S5i, S6 and S7 | `kotlin-1` and `rust-2`: 5,092 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0. Earlier runs of this slice differed only elsewhere: 29 `X-RateLimit-Remaining` headers on pairings after a window boundary once, and the order of two Admin feedback items (which Kotlin answers on both sides) twice |
  | the same with `WORDPERCH_RUST_ROUTES=off`, before S2a and S3b | 4,972 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0. Not rerun after them (trimmed verification) |
  | `test_frozen_clients.py` | Pass: 4 tests, the shipping Kotlin clients and 48 Flutter revisions |
  | `tools/dev/flutter-review check` | Pass: analysis and 1,780 tests, among them the retired route's section error |
  | `RouteTreeVectorsTest` (tree rewritten without the retired routes), `FrontDoorTest`, `ReaderSignInTest`, `AssistantNotebookTest` | Pass: 1, 33, 7 and 5 tests |
  | `tools/dev/rust-gate check` | Pass in 145 s: format, boundaries, contract, Dart client, clippy, 1,055 tests, doctests, dependencies, guests, plugin kit, workspace-hack |

#### Bodies, queries and headers that don't parse plainly (slice S3c)

The front door no longer hands a request to Kotlin for the way it is written (hand-backs C4, C5, C12 and C13):

- **JSON bodies** (`wordperch_domain::kotlinx`): a serde deserializer that reads as kotlinx.serialization 1.11's strict `Json` does: quoted numbers and exponents for whole numbers, `parseDouble` for fractions, booleans in any case, a class's members read once per copy of a repeated key with the last one kept, no leading or trailing commas, `null` only where a value may be missing. `Call::json` takes each route's `sourceRequest` code and answers its 400 for anything kotlinx refuses; a body that isn't UTF-8 gets Ktor's 500 `Input length = N` (`java::utf8`, the JDK's decoder). A differential fuzz against kotlinx itself (several thousand bodies per seed, eleven seeds, every scalar, lists, maps, `JsonElement`, `ProviderId` and two request classes) found no difference. AI settings' nested fields, Study's task model and provider IDs given as numbers (`kotlinx::Literal`) are read the same way.
- **MCP bodies** (`wordperch_mcp::json`): `parseToJsonElement` through the same reader, its leniency included (a bare word is a literal, a lone surrogate is `?`). A literal is written back as `JsonLiteralSerializer` writes it (`01` as `1`, `1E2` as `100.0`, `hello` as `"hello"`); one that is a number but not a finite one throws, and Ktor's 500 carries the message, after the tool has run. A tool's whole numbers and flags are `intOrNull` and `booleanOrNull` (`1e1` is 10, `1e` is 1, `falſe` is false). The ambiguous-number hand-back is gone. Only a body nested more than 256 deep still goes to Kotlin, as Rust's reader recurses.
- **Queries** (`crate::query`): Netty's `QueryStringDecoder` as Ktor uses it (a name without `=` has an empty value, `+` is a space, a byte that isn't UTF-8 decodes leniently). An escape it can't decode gets Ktor's plain-text 400 `Unable to decode query parameters` on every route Rust answers, before anything else is asked, health and the web reader's files included. Numbers read digits of every script, as `toIntOrNull` and `toLongOrNull` do (`java::number`), so a shelf, list, highlights, notes, suggestions or stats query no longer goes to Kotlin. S0's `support::undecodable` is gone: search, the book list, lists, shelves, fonts and S3b's fallback (a route Kotlin finds but no handler answers) read the query with `crate::query` and answer that 400 themselves.
- **Headers** (`support::header`): the first value, read as ISO-8859-1, as Ktor on Netty reads it: `Idempotency-Key`, and on `/mcp` `Origin`, `Host` and the protocol version. An `Origin` whose host `java.net.URI` can't read (a character outside ASCII, or one from U+0080 to U+00A0) is cross-site.
- **Metadata bundles** (`crates/wordperch-study/src/bundle.rs`): the JDK's `ZipInputStream` walk: a stored entry is its header's uncompressed size, checked against its CRC when it isn't empty; a deflated one runs to the end of its stream, then its data descriptor (signed or not) when its flag says so, and its sizes and CRC must match; ZIP64 sizes in the local header; encryption, another method, a name that isn't UTF-8 or bytes missing fail. Every failure is 422 `invalid_enrichment_import`, as is a manifest kotlinx refuses. A stored receipt Kotlin can't read (its 500 carries kotlinx's message) still goes to Kotlin; only the server writes receipts.
- **The sign-in wall** (`GET /showcase/{slot}`): a slot in another script's digits is that slot; the index is read as kotlinx reads a `Map<String, Int>`; a type file that isn't UTF-8 or an image that can't be read gets Ktor's 500 with the JDK's message (`Input length = N`, the path for a file it may not open), a malformed type `Bad Content-Type format: …` with the cache headers Kotlin set first, and a type is written back as `ContentType.parse` writes it (blank is `*/*`, parts trimmed, ISO-8859-1). A type with parameters or a list still goes to Kotlin; no server writes one.
- **Tests.** The vectors were recorded from the JDK 17 and kotlinx 1.11 the server runs: `java::utf8` (3,030 byte strings each for `new String`, a `CharsetDecoder` and `Files.readString`), `kotlinx` (the fuzz cases above, `intOrNull` and `booleanOrNull`), the bundle walk (14 ZIPs through `ZipInputStream`) and the type files (Kotlin's replies). Conformance: `suite/parsing.rs`, six scenarios after the MCP ones: goals bodies kotlinx refuses and reads, two bodies that aren't UTF-8; undecodable queries on a signed-out route, health, the release, a reader file, highlights and the shelf, and lenient ones; a key outside ASCII and two keys on a bundle import, two `Origin`s on `/mcp`; 21 lenient MCP bodies, ids that aren't finite and tool arguments; eight bundles the JDK reads and eleven it refuses; the wall's slot 0 in three scripts. No seed rows were added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-domain`, `-mcp`, `-study`, `-library`, `-http` unit tests | Pass, the recorded vectors among them, and the MCP replies recorded from Kotlin (`tests/vectors.rs`) unchanged |
  | A pair with wall files planted on both (7, then 13 type files and an unreadable image) | Kotlin's and Rust's replies alike, the JDK's messages and Ktor's headers included; a type with parameters still goes to Kotlin |
  | `--compare kotlin,rust --oidc` (`tools/dev/rust-gate conformance`), rebased on S5i, S6, S7 and S5h | 5,167 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Rebased on S2b and S3d | 5,080 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0. The run before it, under a load average of 38, differed in pairings' `X-RateLimit-Remaining` (29, since fixed by slice S6) and in seeded operation 14's `state` in the usage list (`started` against `unknown`). Kotlin's minute sweep (`Intelligence.expireReceipts`, run by both servers' Kotlin) marks an unfinished operation `unknown` 15 minutes after it started. `serve.py` seeds it at 290 s old, so it turns about 610 s into a run, and each server sweeps on its own minute. A run that reaches `ai_settings` within that minute differs |
  | Rebased on S2a, S3b and S5d | 5,066 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Before that rebase, on S1, S4, S5a and S5e | 4,992 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | The same with `WORDPERCH_RUST_ROUTES=off`, before the last rebase | 4,992 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | `--server kotlin --oidc`, before the last rebase | 219 of 219 scenarios, 4,992 exchanges, 0 contract problems; fresh 2 of 2. The six new scenarios: 13, 13, 4, 21, 19 and 5 exchanges |
  | `tools/dev/rust-gate check`, after the last rebase | Pass in 178 s: 1,062 tests |

  After the last rebase only the routes-on comparison was rerun (the owner's trimmed verification). The first comparisons found that kotlinx writes an MCP `id` of `01` as `1` and `hello` as `"hello"` (`JsonLiteralSerializer`), now ported, and differed in the order of two `admin/feedback` items sent within a second, as slices S5a and S5e saw, which slice S6 has since fixed.

#### Metadata batches and schedules without a provider (slice S5g)

The front door answers `POST /metadata/batches` and `POST /metadata/schedules` as Kotlin's `createMetadataBatchForReader` and `createMetadataScheduleForReader` do when its `ProviderRegistry` holds no reading provider (`crates/wordperch-http/src/api/metadata.rs`, `wordperch_study::metadata::{NewBatch, NewSchedule, no_provider}`), which D4 keeps because Admin → Metadata calls them.

- **Refusals, in Kotlin's order.** The Metadata permission, the origin, the library (`reader_unavailable`), the JSON body (`expected_json`, past 32 KiB `request_too_large`, kotlinx's refusal 400 `invalid_metadata_batch` or `invalid_metadata_schedule`), a batch's `operationId` that isn't a UUID (422 `invalid_metadata_batch`), the reader (`sign_in_required`, the session renewed when due), then the registry's `resolve`: a `providerId` named is 404 `provider_not_found`, none is 503 `local_provider_unavailable`. A batch refuses all of them before its reply is private; a schedule's reply is private once its body is read, so its refusals of the reader and the provider carry the private headers twice, as Kotlin's do.
- **Nothing is written.** The registry refuses before any book is checked, so a request's items, rule, time and zone never matter, and no batch, job or schedule row is written and no job queued. A region's zone (S5i) never comes up here.
- **Still Kotlin's.** With Kotlin running the plugins (`WORDPERCH_RUST_PLUGINS=off`) the registry may hold a provider, so the request goes to Kotlin whole.
- **Bodies.** Both read their body with S3c's kotlinx reader, so a body kotlinx reads (a quoted boolean, members without commas, a member named twice) is read as Kotlin reads it, and one kotlinx refuses is 400 with the route's code, answered in Rust.
- **Contract.** Both operations now declare the 400, 401, 404, 413, 415 and 503 both servers answer.
- **Tests.** `wordperch-study`: the requests read as kotlinx reads them (defaults, unknown keys, a null for a default) and the refusal. Conformance (`suite/metadata.rs`, after the bundles): each route without a provider and with one named, signed out, from another origin, as a form, too large, an unknown key, a bad operation ID and without the Metadata permission, with the reader's batches and schedules counted before and after.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-study`, `-http`, `-conformance`, `-api` | 70 tests pass, the new request test among them |
  | `tools/dev/rust-gate conformance`, rebased on S3c and S5h (bodies through S3c's kotlinx reader) | 5,190 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | `tools/dev/rust-gate check`, the same | Pass in 161 s: 1,063 tests |
  | The same, rebased on S3d, S5i and S6 | 5,048 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | The same, rebased on S1, S1b, S2a, S2b, S3b and S5d | 5,014 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Before that rebase, routes on | 4,940 exchanges; 0 differences in the new scenario. The other 30 were the pairing `X-RateLimit-Remaining` drift and the feedback order other lanes record under load |
  | The same with `WORDPERCH_RUST_ROUTES=off`, before the rebase | 4,940 exchanges, 0 differences, 0 contract problems; fresh pair 28, 0, 0 |
  | Kotlin alone (`--server kotlin --oidc`), before the rebase | 214 of 214 scenarios, 4,940 exchanges, 0 contract problems; fresh 2 of 2 |
  | Kotlin child stopped with `SIGSTOP` | Both routes without a provider and with one named: 503 and 404 in 0.7 to 67 ms |
  | `tools/dev/rust-gate check`, rebased on S3d, S5i and S6 | Pass in 154 s: 1,055 tests |
  | The same, rebased on S1 to S5d | Pass in 335 s: 1,036 tests. A first run under a load average of 109 failed once on `wordperch-plugins`' timed `a_slow_call_finishes_on_version_1_after_the_upgrade` (3.2 s against 2.5 s) |

#### Borrowed books on every route (slice S8b)

The last routes that handed a book another reader lent this one to Kotlin now read it through the lender's access, with slice S4's helpers (`crates/wordperch-http/src/api/book.rs`): `book_copy` opens the book (`withLoan` for a loan, `ownBook` otherwise), the route's action asks Kavita with the account it returns (the lender's for a loan), and `closed` runs the closing checks, the lender's and then the borrower's. A refusal that means the lender can no longer open or download the book ends the loan (`lender_lost_access`). `own_open` and `lent` are gone.

- **`GET books/{id}`** (`detail`): the lender's library label and the book's title, then the borrower's place in it.
- **`GET books/{id}/detail`, `GET display/books/{id}/detail`** (`bookDetail`) **and MCP `get_book` and `get_reading_position`**: what the library says about a book the catalogue hasn't read, and whether it may be read, come from the lender's account. The page still names the loan.
- **`POST display/books/{id}/open`** (`openDisplayBook`): the book is prepared through the loan (slice S4). Kotlin's `kavitaLive` reads no Kavita place for a borrowed book (`source.own` is false) but still runs `withLoan`'s checks, and so does Rust.
- **Search's people** (`peopleNamed`): a started book lent to the reader is read like any other started book.
- **Conformance.** `suite/detail.rs` "a borrowed book is read through the lender's access until the lender loses it", late, just before the first reader's read-to-place (the second reader has started the book in `inbox`). The first reader lends their prepared book to the Archive reader, whose shelf entry, page and next issue (also as their TV), searches, TV open and an agent token's `get_book` and `get_reading_position` read it. The owner then gives the lender only a library that doesn't exist: the borrower's next look ends the loan, and the page, the shelf entry, the TV's open and `get_book` refuse with `book_not_found`. No seed rows were added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `tools/dev/rust-gate conformance` (gate profile, `--oidc`, fresh pair), rebased on S3c, then again on the seed fix 926cf488 | `kotlin-1` and `rust-2`: 5,190 exchanges both times, 0 differences, 0 contract problems; fresh: 28, 0, 0. The new scenario is 23 exchanges |
  | `tests/integration/flutter_loans.py` on Rust, its Kotlin child a recorder that logs each request and passes it on | Pass in Chromium and WebKit. Nothing about the borrowed book reached the child (the audit had counted 2 shelf and 4 page requests); only a reused one-time content link (gap 8), Home before the first sync (gap 1) and Rust's own `/internal/invalidate` calls did |
  | `tools/dev/rust-gate check`, rebased on S3c | Pass in 183 s: 1,062 tests |

#### Removing the Kotlin child (slice S8)

Slice S8 removes the Kotlin child. First it found what still reaches it, then ported what no other lane owned.

- **The audit.** A recorder stood in for the child. The front door started it through `WORDPERCH_KOTLIN_SERVER`, and it logged every request before answering 502 or passing it to a real Kotlin server. Runs covered the conformance suite and the `tests/integration` scripts that run on Rust without hardware or live providers. The gaps went to their slices: Ktor's query and body parsing to S3c, the local-model and presentation hand-backs to S5h, region zones to S5i, borrowed books to S8b, and the import, path, reader-folder and `/mcp` edge cases to S8c. Rust's own calls on the child (`POST /internal/invalidate` and the waits on `/health/live`) go with the child.
- **One-time links.** A ticket the front door doesn't hold, for an original (`editions/{edition}/content`), a reader's export or a highlights export, is refused `sign_in_required`, as Kotlin refuses one it doesn't hold. Rust issues every ticket, so none went to Kotlin for a reason.
- **Home before the first sync, and Home's search** (`api/home/live.rs`). Before the reader's catalogue is ready, Home lists Kavita's newest 48 series in the reader's libraries, after the series they have a place in that the page lacks, each asked of Kavita on its own and left out when Kavita can't give it. Each series' writer comes from Kavita's metadata through the live shelf's six-hour cache (`writersOf`). A search (`query`, trimmed) lists the first 48 series Kavita's search finds in the reader's libraries, each series as its books once the catalogue is in. Neither has curated rows, Kavita's own progress or the household edition. A search also leaves out the Borrowed row and hidden books, and shows no offline Home when Kavita is down. A reader's search past 100 characters is refused `invalid_catalog_query` before anything else, and the contract now declares that 422. A TV's search has no limit.
- **The minute sweep.** Kotlin swept AI receipts every minute beside the study and metadata jobs (`Intelligence.expireReceipts`). The front door's sweep did only the jobs. It now runs all three in one transaction: expired voice-bookmark turns go, a request still open after 15 minutes ends `unknown` (its charge too, unless it had none), and ended receipts older than 30 days go. Every other Kotlin loop is behind a `WORDPERCH_KOTLIN_OFF` runner the front door already runs, belongs to a retired feature (the local study and metadata workers), or only keeps memory (connection and rate-limit housekeeping).
- **Conformance.** New scenario: before the first sync, Home comes live from Kavita for the held-back reader and their TV. It covers Kavita's 40 series, a whitespace query, four searches, and the 422 past 100 characters for nobody and for the reader. It also covers 100 characters between spaces, a TV's 101, and escaped searches as Netty decodes them (an escape, a byte that isn't UTF-8, escaped whitespace, digits of another script for `wpm`, and Ktor's 400 for one it can't decode). The catalogue reader's Home scenario adds three searches for the reader and the TV.
- **Results.**

  | Check | Result |
  | --- | --- |
  | Audit, forward mode, on main at 9b1bbc50 | Conformance 222 of 222 scenarios, 5,026 exchanges, 0 contract problems. The 16 integration scripts rerun for it all pass |
  | `tools/dev/rust-gate conformance` (gate profile, `--oidc`, fresh pair), on 8fbae655 | `kotlin-1` and `rust-2`: 5,113 exchanges, 0 differences, 0 contract problems; fresh: 28, 0, 0 |
  | `tools/dev/rust-gate check` | Pass in 292 s: 1,056 tests, the sweep's own among them |
  | Rebased on S3c: `rust-gate check`, then the comparison | Check passes in 182 s: 1,063 tests. Comparison: 5,182 exchanges, 0 differences, 0 contract problems; fresh 28, 0, 0. The run stopped Home's escaped searches at `%C3%96lberg`, whose expected count was wrong (both servers find Kavita's Ölberg); the rest of those searches run first in the coordinator's combined run |

- **The child removed.** With the recorder seeing nothing but Rust's own calls on it, the `wordperch` binary serves alone. The supervisor (`kotlin.rs`), the pass-through (`proxy.rs`), the internal routes and every invalidation call to Kotlin are gone, and so are `WORDPERCH_KOTLIN_SERVER`, `WORDPERCH_RUST_ROUTES`, `WORDPERCH_RUST_INTELLIGENCE`, `WORDPERCH_RUST_PLUGINS` and the catalogue-sync switch. The server migrates the database, sweeps AI tasks and agent containers, then listens; its loops (the minute sweep included) start then, not at Kotlin's first answer. Each start has its own random boot ID. A request a handler still hands back where Kotlin's routing had a route (`Answer::Kotlin`) gets Ktor's bare 500 and a warning naming its method and path, as an exception no Kotlin handler took did: the one known case was notes-search syntax SQLite refused (#272), fixed since. `tests/integration` starts Rust alone, the checks that stopped the child are gone, and `tools/release/preview --server rust` releases the Rust server with no Kotlin server beside it (earlier releases keep theirs for a rollback). The Kotlin-against-Rust comparison still runs against the archived Kotlin server, which is S9's rehearsal.
- **Results of the removal.**

  | Check | Result |
  | --- | --- |
  | Audit, forward mode, on the combined S8 branch (fbd07cb2) | The recorder saw only Rust's own `POST /internal/invalidate` (719) across conformance (234 of 234) and 59 integration scripts |
  | Workspace clippy, `fmt`, boundaries, contract, Dart, SQL, `deny`, `hakari`; unit tests of the touched crates | Clean; 288 tests pass |
  | `conformance.py --server rust --oidc`, Rust alone, no JDK | 234 of 234 scenarios, 5,289 exchanges, 0 contract problems; fresh 2 of 2 |
  | The 56 integration scripts on Rust alone (no JDK, except `kotlin_reopen`, `database_backup` and `writes_since`, which also run the archived Kotlin server) | All pass. Four needed a second run: two browser time-outs under load, a Dart probe without `pub get` in the worktree, and `offhost_restore`'s host facts, fixed to allow a host without Java |
  | `tools/release/preview`'s rehearsal against a synthetic Preview folder | A good build restores, migrates, serves and stops, leaving nothing; a build whose server exits switches nothing |

#### The last edge cases (slice S8c)

The four kinds of request the pass-through audit (S8) still found reaching Kotlin are the front door's now, each answered as Ktor 3.6.2, the JDK and kotlinx answer it:

- **An import Rust couldn't read** (`wordperch_reading::{restore, unzip, inflate}`). The text is read with S3c's kotlinx reader in a new `ignoreUnknownKeys` mode (`kotlinx::from_str_ignoring_unknown_keys`): a member no class has is stepped over as `skipElement` steps over it, token by token with only the brackets and strings checked, or as an unquoted run, so `{"x":{a b c}}` and `{"x":hello}` read where `{"x":}` and `{"x":{]}` don't. A smart shelf's rules are read the same way. Anything kotlinx refuses is `invalid_archive`, and an upload that isn't a ZIP is decoded as `decodeToString` decodes it (`java::utf8::lossy`). A ZIP is walked as `importArchive`'s `ZipInputStream` walks it: every entry before `wordperch.json` read to its end and checked, that one read for at most 32 MiB. What Java throws on the way gets Kotlin's 500 with the exception's message as text: a name that isn't UTF-8 (`malformed input off : 0, length : 1`, `java::utf8::no_replacement`), an encrypted entry, a descriptor on a stored entry, another method, a size, compressed size or CRC that doesn't match, `unexpected EOF`, or zlib's own message for a corrupt stream. A header or descriptor cut short is an `EOFException` without a message: a 500 with no body. Streams are inflated by a port of zlib's `inflate` (`inflate.rs`): the code sets it accepts, its checks in its order and its messages (`invalid block type`, `invalid distance too far back`…), and the stream read on into the bytes after the entry, as Java's stream feeds it. `Parsed::Kotlin` and `Unpacked::Kotlin` are gone.
- **Paths Ktor reads another way** (`api::fallback::Respelled`). Ktor's routing drops empty segments and decodes each one, so `/api/v2//me`, `//api/v2/me` and `/api/v2/m%65` reach `GET /me`. The front door now respells such a path (one with `//` or `%`) to the plain path routing reads, each segment decoded as `decodeURLPart` decodes it (each run of escapes as the JDK decodes UTF-8) and escaped again, and serves it when that path is a route Rust answers. The script-key check, the reader permissions and the key's log read the path as sent, as Kotlin's interceptors do, before the respelled request is routed; a request still handed to Kotlin goes with its own path.
- **The reader's folders and odd names** (`reader.rs`, `mimes.rs`). Reader files are found as `staticFiles("/reader/", web, index = "index.html")` finds them: segments decoded and joined, `.` and `..` resolved without leaving the folder (`/reader/../index.html` is the index), a folder serving its `index.html` or nothing (`/reader/assets` and `/reader/assets/` are 404), a name with a NUL 404, dotfiles served, a `.gz` beside it for a client that takes gzip. Types are Ktor's: its whole extension table (`mimes.txt`, taken from `ktor-http-jvm-3.6.2`), the first type for an extension, `; charset=UTF-8` on text and the few others Ktor adds it to, and Kotlin's two overrides (`wasm`, `webmanifest`). Nothing of the reader goes to Kotlin.
- **`/mcp` with another `Authorization`.** The route reads the first value as ISO-8859-1 (S3c's `support::header`), so a `Basic`, `Digest` or unknown token gets the route's 401 with its realm, as Kotlin's does; `mcp::admits` and `count_for_kotlin` are gone.
- **Tests.** `kotlinx`: the members `skipElement` steps over and the ones it refuses, recorded from Kotlin's replies. `java::utf8`: 14 entry names and the offsets `ZipInputStream` named. `inflate`: 25 streams with every message zlib has for raw DEFLATE, and 110,000 more checked once against Python's `zlib` (1.3.2, the JDK's) with `WORDPERCH_INFLATE_VECTORS`. `unzip`: 18 ZIPs as Kotlin answered them. `fallback::tree`: plain paths, a surrogate's escapes and runs decoded apart. `reader.rs`: paths as `staticFiles` resolves them and Ktor's types. Conformance: `suite/reader_data.rs` asserts the odd bodies it already sent and gains "an import reads odd text and ZIPs as Kotlin does" (11 bodies, 12 ZIPs, nothing written); `suite/fallback.rs` gains eight respelled paths and four reader names; `suite/mcp.rs` five `Authorization` values. No seed rows were added.
- **Results.**

  | Check | Result |
  | --- | --- |
  | `wordperch-domain`, `-reading`, `-http`, `-conformance` | 178 tests pass |
  | Replies recorded first from Kotlin alone (`serve.py --server kotlin`) | Every path, reader name, `Authorization` value, import body and ZIP in the tests and scenarios above |
  | `tools/dev/rust-gate check`, rebased on S3c and S5g | Pass in 279 s: 1,070 tests |
  | Routes-on comparison | Left to the combined S8 run (the owner's trimmed verification) |

#### Kotlin's start-up writes (slice S8d)

Venus's main gate found the Kotlin server's start-up wrote two things the child used to write for Rust. Both now run once in `Startup::before_serving` (`api/library_start.rs`), after the migrations and before the AI task sweep, only when Kotlin's `LibrarySetup.load` would have built the `Library`: a first library (or `WORDPERCH_KAVITA_URL`), an address that parses, the installation key and a usable CA bundle. Each runs in its own transaction, and a failure is logged and leaves that step's rows alone.

- **Kavita keys into the vault** (`wordperch_accounts::kavita::move_keys_into_vault`, Kotlin `Library.moveKeysIntoVault`). Each `library_reader` row with `key_in_vault=0` is opened with the installation key and `<connection>/<reader>/<upstream>` (`aad::kavita_key`). It is linked into the reader's vault, audited as `server`, and 32 random bytes of link generation replace it. `PRAGMA secure_delete` is on while this happens. A key that doesn't open stays as it is.
- **ISBN-13 for old catalogue entries** (`catalog::sync::fill_isbn13`, Kotlin `Catalog.fillIsbn13`). Every `catalog_book` row of the first library with an ISBN and no `isbn13` gets `matching::isbn13`. Production opens no other library (`SharedLibraries.NONE`), so Kotlin built no other `Catalog`.
- **The rest of Kotlin's start-up has a Rust twin.** The AI task sweep (`server_restarted`), the agent containers' sweep and the daily image updates, the evicting of originals once the library is served, the home editions and the job queue's recovery are all ported. `PluginProviderSource.refresh` only keeps plugins' providers in memory. `DeviceCodeAccounts` is never built outside tests (M8). The first library from `WORDPERCH_KAVITA_URL` is written when it is first served.
- **Tests.** The `kavita-key` vector Kotlin sealed (`tests/fixtures/crypto/vectors.json`), a key Rust sealed and one sealed for another reader, moved once. Six catalogue rows: ISBN-10, ISBN-13, a bad check digit, none, already filled and another library's. `api::served`: nothing is written without the key, and both steps run with it.
- **Results.** Clippy (`-D warnings`) on the touched crates is clean, their tests pass and `sql-check` prepares 906 statements. `tools/dev/rust-gate conformance` on c0139e2f found `kotlin-1` and `rust-2` at 5,285 exchanges, 0 differences and 0 contract problems, and the fresh pair at 28, 0 and 0. Before this change, the main gate found 4 differences in `catalog_book` (series 9013 and 9014).

#### Notes search for operator words (#272)

`GET /notes/search` built its FTS5 query from the bare words of the search, so `OR`, `AND` and `NOT` in capitals were FTS5's own operators and SQLite refused the statement: Kotlin answered 503 `storage_unavailable` (its `SQLException` handler), and Rust, after the cutover, Ktor's bare 500. Lower-case `or`, `and` and `not` always worked, as FTS5's keywords are case-sensitive.

- **The fix** (`wordperch_intelligence::assistant::search::match_expression`). Each word, still `[A-Za-z0-9]{2,}`, deduplicated and required, is a quoted string with FTS5's prefix star (`"OR"* AND "lantern"*`), as the catalogue search's `fts_query` already writes them. A quoted string is never syntax, and a word of ASCII letters and digits never holds a quote. Ranking (`bm25`), the 100-row window and the coverage filter are unchanged. The route no longer hands anything back (`kotlin_answers` is gone); a store failure is the usual 503.
- **The archived Kotlin server keeps the bug.** The contract is unchanged: 200 was already declared for the operation.
- **Tests.** Unit tests in `search.rs`: the quoted expression for operator words and FTS5 syntax characters, and searches over the V28 table for `OR`, `AND`, `NOT` and `NEAR` in both cases, still prefixes and all required. Conformance: the recorded loop of "study notes are searched within what was read" adds lower-case `or`, `not` and `and lantern` and quoted, starred and bracketed words, which both servers answer alike. A new scenario, "notes search looks for the words FTS5 reads as its own syntax", checks five capitalised queries against their lower-case spelling on Rust and the 503 on Kotlin, through an unrecorded client while the comparison is still `kotlin,rust`.
- **Results.** Clippy (`-D warnings`) is clean, the touched crates' tests pass and `sql-check` prepares 906 statements. `tests/integration/conformance.py` against Rust alone passed 235 of 235 scenarios (5,213 exchanges, 0 contract problems) and the fresh install 2 of 2. The Kotlin-against-Rust comparison was not rerun: the new scenario's requests are unrecorded, and the recorded additions are queries both servers already answered alike.

#### Kotlin server retirement (slice S9)

Preview 216 runs the Rust server alone. Its backup, the D11 rehearsal on a private copy of its database, the switch and the Chromium and WebKit checks passed, so the Kotlin server left the tree. The archive point is `337dcb69a751f28594397e3bdcaa7b81f43d4de7`: the last `main` commit where the Kotlin server built, the Kotlin-versus-Rust comparison showed 0 differences and the main gate passed. Its sources stay at [`tree/337dcb69…/services/server`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server). No tag marks it (D1); `KOTLIN_SERVER` in [`tests/integration/kotlin_server_archive.py`](../../../tests/integration/kotlin_server_archive.py) pins it.

- **Removed.** `services/server` and `services/plugin-host` (with the Chicory spike); the Java plugin system: `plugins/api`, `plugins/kit`, `plugins/kavita`, `plugins/library-protocol`, the JAR fixtures in `plugins/testing`, the JAR samples, the #94 Wasm spike and Open Library's Kotlin module; `shared/client`, `shared/lab` and the Kotlin live labs (`claude_reader_lab.py`, `intelligence-lab openrouter-server` and `openrouter-recap`, D15); the root Gradle build (`settings.gradle.kts`, `build.gradle.kts`, `build-logic/`, the lockfiles, `kotlin-js-store/`, `gradle.properties`); the Gradle modules and JVM and Wasm tests of `shared/core` and `shared/intelligence`; the JDK stages of `deploy/Dockerfile`; the gate's kotlin lane and `tools/verify enrichment`.
- **Moved.** The 81 migrations and 5 `.sql.conf` files went to `crates/wordperch-store/migrations` with `git mv`, bytes unchanged, so every Flyway checksum and installed history row stays valid. The server map went from `services/server/README.md` to [Rust development](../../contributing/rust.md#server-map).
- **Kept.** `gradlew`, the wrapper, a version catalog trimmed to the Flutter Android host's entries, `gradle/wordperch-version.txt`, and the sources the host's debug account preview compiles: `shared/accounts`, `shared/core/src/commonMain` and `shared/intelligence/src/binding`, with `shared/i18n`. Open Library's Rust source and its committed `openlibrary.wasm`. The frozen Kotlin-written vectors under `tests/fixtures`, which Rust only reads now (D18); only the archive commit can write them again. `tools/dev/gradlew` stays for older checkouts, without Go.
- **The gate.** `tools/dev/flutter-gate` has no kotlin lane. Its compare lane runs `tools/dev/rust-gate conformance`, now `conformance.py --compare rust,rust --oidc` with the fresh pair: the suite, the contract judging of every reply, and a determinism check. The Kotlin-versus-Rust comparison stays runnable on demand: `tools/dev/rust-gate compare-kotlin` runs `--compare kotlin,rust --oidc` against the archived build. `kotlin_server_archive.py` `git archive`s the archive commit, builds `:services:server:distZip` and the six plugin fixture JARs with that revision's own wrapper, once, into a per-commit cache, as `flutter_shipping.py` does for the last Kotlin client. `kotlin_reopen.py`, `writes_since.py`, `database_backup.py` and every check run with `WORDPERCH_TEST_SERVER=kotlin` use it; they are opt-in, not in the per-commit gate.
- **Docker.** `deploy/Dockerfile` adds the Flutter reader to the Nix image (`.#wordperch-image`, D10), named by `WORDPERCH_SERVER_IMAGE` (default `wordperch-server:local`, loaded and tagged first). Compose's health check uses busybox `wget`.
- **Rollback.** Switch the Preview's `current` back to build 215, whose `kotlin/` folder stays on disk, with `tools/release/preview rollback`. No database step is needed: the schema is the same V84, and `kotlin_reopen.py` shows Kotlin's Flyway accepts what Rust migrated.
- **The household.** Nothing here touches it (D9). `tools/release/household update` builds the Kotlin server from `origin/main`, which no longer has one, so it can't build a new release. The household stays on its installed Kotlin build until the owner authorises a migration to the Rust server, a separate issue.
- **Results.** `tools/dev/rust-gate check` passed: nextest 1,068 of 1,068 (3 skipped), `sql-check` 906 statements, clippy, deny and hakari clean. The first `rust,rust` comparison found 2 differences, both from the catalogue scenario recording its polls while indexing; with the polls unrecorded (`Client::wait_for`) `rust-1` and `rust-2` matched at 5,291 exchanges, 0 differences and 0 contract problems, and the fresh pair at 28, 0 and 0. `kotlin_reopen.py` against the archived build passed all eight cases, `./tools/verify fixture-parity` 277 tests, `tools/dev/flutter-review check` 1,780 tests with no analyzer issues, and `tools/dev/flutter-native android` built the APK. The migrations' SHA-256 sums are unchanged by the move, and `wordperch-store`'s 74 tests pass.

Rollback at any point means switching the Preview's `current` link back. Until M10, Flyway alone ran migrations. Since M10 slice S1 Rust runs them and writes Flyway's history as Flyway does, so the archived Kotlin server can still reopen the database (`tests/integration/kotlin_reopen.py`, run against the archive build).

| Milestone | Scope |
| --- | --- |
| M0 [#260](https://github.com/StevenBuglione/wordperch/issues/260) | Workspace, toolchains, fast development builds, the Rust gate, the Preview release command, connector retirement |
| M1 [#261](https://github.com/StevenBuglione/wordperch/issues/261) | Rust wire types; the contract generated from them; the generated Dart client |
| M2 [#262](https://github.com/StevenBuglione/wordperch/issues/262) | Conformance suite, differential runner, Kotlin performance baseline, cache audit |
| M3 [#263](https://github.com/StevenBuglione/wordperch/issues/263) | Front door, storage, Tink-compatible encryption, reader static files |
| M4 [#264](https://github.com/StevenBuglione/wordperch/issues/264) | Accounts, sign-in, OpenID Connect, pairing, API keys, permissions |
| M5 [#265](https://github.com/StevenBuglione/wordperch/issues/265) | Library and reading |
| M6 [#266](https://github.com/StevenBuglione/wordperch/issues/266) | Book formats |
| M7 [#267](https://github.com/StevenBuglione/wordperch/issues/267) | OPDS, push, automations, jobs, backups, metadata, study |
| M8 [#268](https://github.com/StevenBuglione/wordperch/issues/268) | Intelligence: tasks, providers, sandbox, MCP, voice, OpenUI |
| M9 [#269](https://github.com/StevenBuglione/wordperch/issues/269) | WebAssembly plugin host |
| M10 [#270](https://github.com/StevenBuglione/wordperch/issues/270) | Rust only; Kotlin server archived |

## Decisions

### The contract comes from Rust, the Dart client from the contract

- **The source.** Rust wire types in `wordperch-api` are the source of truth: `serde` for the wire and `wordperch-wire-derive` for their JSON Schema. The operation table in `wordperch_api::operations` lists every route. `cargo xtask contract` writes `contracts/v2/setup.openapi.json` from them.
- **Why our own derive, not utoipa.** utoipa adds formats and structure the contract doesn't have, such as `int64` on every integer. It also can't write some of the contract's shapes, such as `allOf` and the nullable-reference forms, without workarounds on each field. The WordPerch derive is about 400 lines. It reads serde's own attributes (`rename`, `rename_all`, `deny_unknown_fields`, `transparent`) and so describes exactly what serde sends. `#[wire(...)]` adds the constraints, and doc comments become descriptions.
- **Bootstrap.** The first version is bootstrapped from today's hand-written file. A checker proves the two documents mean the same thing, ignoring key order and the order of `required` lists. After that, the file must match the generated output byte for byte.
- **The Kotlin server stayed in step** through `ContractCoverageTest` until M10 retired it.
- **The Dart client.** `cargo xtask dart` generates `apps/flutter/lib/data/api/` from the same document. It contains:
  - immutable models with strict `fromJson` and `toJson`;
  - the `Operation` table;
  - a typed call per operation;
  - NDJSON and WebSocket helpers;
  - the display (TV) route mapping, from `x-wordperch-display` annotations (`same` or the twin operation), which replaced the hand-written `paired_routes.dart`.

  The transport in `api.dart` stays hand-written, because headers, cookies and size limits are policy.
- **Why our own generator.** The common generators produce `build_runner`, freezed or dio code, which this Wasm-first app does not use, and they don't cover WordPerch's streams. `flutter_rust_bridge` is for Rust code running inside the app; the clients talk to the server over HTTP.
- **Where the checks run.** The contract and client checks run in the main gate (`tools/dev/rust-gate` and `tools/dev/flutter-review check`) and in the pre-push hook. GitHub Actions stays reserved for Release Please, as [AGENTS.md](../../../AGENTS.md) requires.

This answers #98:
- client wire types are generated, not shared;
- realtime channels are described in the contract with `x-wordperch-*` extensions;
- rules both sides need are fixed by shared fixtures (`tests/fixtures`) checked in Kotlin, Dart and Rust.

### Storage keeps its format

- **Driver.** `rusqlite` with bundled SQLite: one writer connection on its own thread, and a pool of readers.
- **Migrations.** The runner is compatible with Flyway, and the files live in `crates/wordperch-store/migrations`:
  - it reads and writes `flyway_schema_history`, including Flyway's CRC32 checksums, which are checked against existing rows;
  - it takes the `.schema.lock` lock, makes the pre-upgrade copy, and refuses a database from a newer build;
  - it runs `executeInTransaction=false` migrations outside a transaction.

  The SQL files stay unchanged. So yes, the schema and migrations are part of the portable contract, which was #98's open question.
- **Checking SQL.** A test prepares every SQL statement in the workspace against the fully migrated schema. That gives the safety of compile-time query checking without its build cost.

### Encryption reads existing keys

`wordperch-crypto` reads the cleartext Tink keyset (AES-256-GCM) and the Tink ciphertext format: the `0x01` prefix, the 4-byte key ID, a 12-byte nonce, then the ciphertext and tag. It also unwraps the vault's per-reader data keys. Golden vectors from the Kotlin code, made with a throwaway key, prove compatibility. No test reads a real key.

### Book text never moves

- **Byte-identical output.** Extraction for EPUB, KEPUB, FB2 and comics must reproduce the Kotlin output byte for byte on the fixture corpus, under the same `textVersion` values (`wp-fb2-1`, `wp-comic-1`, …).
- **PDF.** If PDF text cannot match exactly, it gets a new `textVersion`, and the existing edition maps carry positions across.
- **Stored text.** Text already stored in `reading_resource` and `reading_block` is reused, so highlights, notes and positions keep their anchors.

### Plugins become WebAssembly components

JVM archives cannot load into a Rust process. They are developer-only and off by default, and no third party ships one.

- **The host.** The plugin host becomes wasmtime with the component model: WIT contracts in `plugins/wit` (see [Foundations](#foundations-slice-0)), fuel and epoch limits, memory limits, and an instance per reader. This completes the direction of [#94](https://github.com/StevenBuglione/wordperch/issues/94).
- **What stays.** Signed packages (ed25519 over `wordperch-plugin-package-v1:` and the package digest), the registry format, permission approval and plugin views stay as they are.
- **What gets rewritten.** Open Library, the samples and the test plugins are rewritten as Rust components with a `wordperch-plugin` SDK.

### The desktop connector is retired

The device-side personal runtime (`apps/connector`), its server routes and the Flutter computer-linking screens are removed in M0. This is the part of [#171](https://github.com/StevenBuglione/wordperch/issues/171) that is ready.

- **Covered:**
  - server-side Codex with model choice (#241) covers ChatGPT plan explanations;
  - OpenRouter runs through OpenCode on the server.
- **Dropped:** the passage, highlight, notes, plan and voice trials. They were loopback-only previews with no readers.
- **Kept:** `shared/accounts` stays while the native Android and iOS builds use it.

### What stays as it is

- The Go helpers that run inside agent containers (egress proxy, launcher, relay, turn tools). Nix builds them and they install beside the server.
- SQLite FTS5 for search.
- The Docker/Podman socket protocol for agent containers, now through `bollard`.

### Libraries

| Area | Choice |
| --- | --- |
| Runtime and HTTP | tokio, axum, tower-http, hyper |
| API description | `wordperch-wire-derive` (our own derive over serde), generated by `cargo xtask contract` |
| Storage | rusqlite (bundled) |
| Outbound HTTP | reqwest with rustls (OpenSSL is refused) |
| OpenID Connect | openidconnect |
| MCP | rmcp (the official SDK) |
| Containers | bollard |
| Plugins | wasmtime and wit-bindgen |
| Book formats | pdfium-render, flate2 (zlib-rs) under our own `ZipFile` reader, html5ever under jsoup's rules, roxmltree under Xerces's decoding, sevenz-rust2, unrar, image, quick-xml |
| Errors | thiserror in libraries, anyhow in binaries |
| Observability | tracing |
| Allocator | mimalloc |
| Tests | cargo-nextest, insta, proptest |

**Deliberately not used:**
- `tower-sessions` and `axum-login`, because sessions live in the existing tables and cookies.
- RFC 9457 problem bodies, because the existing `{"code": …}` errors stay.
- AGPL MuPDF bindings, because WordPerch is MIT-licensed. cargo-deny enforces the licence list.

## Workspace

| Crate | Owns |
| --- | --- |
| `wordperch-server` | The `wordperch` binary: command line, `WORDPERCH_*` configuration and wiring |
| `wordperch-api` | Wire types and the generated OpenAPI document. No IO. |
| `wordperch-http` | axum routers, extractors, error mapping, rate limits, static reader files, streams |
| `wordperch-domain` | Pure rules: anchors, coverage, edition maps, the spoiler fence, shelves, statistics, study. No IO. |
| `wordperch-store` | SQLite pool, transactions, Flyway-compatible runner, backups |
| `wordperch-crypto` | Tink-compatible AEAD, vault keys, token verifiers, signatures |
| `wordperch-content` | Book formats and fonts. Synchronous, no database. |
| `wordperch-content-helper` | The program that runs one native format job (pdfium, unRAR) outside the server, under resource limits |
| `wordperch-accounts`, `-library`, `-reading`, `-study`, `-intelligence`, `-jobs`, `-notify`, `-opds` | One area each, with its SQL |
| `wordperch-kavita`, `-library-protocol` | Upstream library adapters |
| `wordperch-agents` | Container engine, recipes, volumes, egress, agent harnesses |
| `wordperch-mcp`, `-openui`, `-plugins` | MCP server, the openui-lang parser, the WebAssembly host |
| `wordperch-testkit`, `-conformance` | Test support; the black-box suite and differential runner |
| `workspace-hack`, `xtask` | One feature set per dependency; workspace tasks |

`cargo xtask deps-check` enforces these boundaries in the gate:
- axum only in the HTTP adapter and the binary;
- wasmtime only in the plugin host;
- bollard only in the agent runtime;
- pdfium-render and unrar only in the content helper, which uses no IO crates and no workspace crate but `wordperch-content`;
- no IO in the pure crates;
- the conformance suite reaches the server only over HTTP.

## Builds

- **Development.** Builds use [forge](https://github.com/0xtlt/forge), then rustc's Cranelift backend, then LLVM, through `tools/dev/cargo`. Each step is taken only when the compiler crashes.
- **What ships.** Only stable Rust 1.100.1 with LLVM, through `nix build .#wordperch-server` (crane), and the gate checks exactly that toolchain.

Details are in [Rust development](../../contributing/rust.md).
