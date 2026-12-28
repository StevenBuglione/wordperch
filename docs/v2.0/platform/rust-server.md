# The Rust server

WordPerch's server is the `wordperch` binary, built from the Cargo workspace at the repository root: `crates/`, `xtask/` and `Cargo.toml` ([#259](https://github.com/StevenBuglione/wordperch/issues/259)). It serves API v2, the web reader's files, OPDS, `/mcp` and the voice socket, and it runs the background work: catalogue syncs, page drawing, backups, push, automations, AI tasks, agent containers and plugins.

This page describes how the server behaves and why. For how to build and check it, see [Rust development](../../contributing/rust.md). Its performance baseline is in [rust-baseline.md](rust-baseline.md).

## Goals

- **Open what exists.** The server opens existing installations unchanged: the SQLite database and its migration history, the installation key, the vault, readers' sessions and cookies, display pairings, stored book text and reading positions.
- **Keep the wire format.** Installed clients don't update themselves, so the API contract, error bodies, cookies, headers, stream framing and OPDS documents stay stable. Older Flutter builds keep working.
- **Generate the client.** The Dart client is generated from the server's own types. The checks refuse a stale contract or client.
- **Use few resources.** A start in tens of milliseconds, tens of MiB of memory, and low latency under a reader's load ([baseline](rust-baseline.md)).
- **Stay modular.** The crates are separate, their boundaries are checked, and heavy dependencies are kept to the one crate that adapts them.

## Serving

### Commands

`wordperch` without a command serves. Command lines are matched exactly, words and number of arguments (`crates/server/src/commands.rs`). Anything else gets the usage on standard error and exit status 1, and creates nothing.

| Command | What it does |
| --- | --- |
| `admin init-key` | Writes a new installation key to `WORDPERCH_KEY_FILE`. A new server makes its own, so this is only for replacing a key that is lost for good |
| `admin link` | Prints the link that opens this server as one JSON line, with a fresh claim code while nobody owns it |
| `admin check` | Prints what works and what doesn't as one JSON line, for [`wordperch doctor`](server-manager.md#what-is-wrong-and-what-to-do). It only reads |
| `admin problems [<number>]` | Prints the newest 50 problems [the server recorded](diagnostics.md), or more about one, as one JSON line |
| `admin claim`, `admin recover` | Issues the owner's 43-character claim or recovery code (15 minutes), with its audit row |
| `admin appoint [<reader>] [<phone>]` | Lets a reader's signed-in phone [become the admin](devices.md#becoming-the-admin-with-a-new-account) within an hour. It prints whom it chose and no secret |
| `admin password [<username>]` | Asks for a new password for the admin's account, or the one named, and prints a new recovery code. Devices stay signed in and trusted |
| `backup now` | Makes a backup in the server's own backups folder, like the Back up now button. It refuses while the server is making one |
| `backup create <dir>`, `backup create-with-originals <dir>` | Writes a snapshot and prints its manifest as one line of JSON |
| `backup verify <dir>`, `backup restore <dir> <dest>` | Checks a snapshot; restores it into a new folder and says on standard error which plugins come back and which to install |
| `backup export-since <snapshot> <writes.json>`, `backup import-writes <writes.json>` | Carries a reader's writes made after a snapshot onto a restored database |
| `backup before-update <dir>`, `backup return-to <snapshot> <dir>` | For [the server manager](server-manager.md). The first writes a snapshot with links to the originals. The second prepares that snapshot's database to take the live one's place, keeping who is signed in now and access withdrawn since |
| `backup go-back <snapshot> <dir> <writes.json>` | For `wordperch rollback`. Prepares the same database, saves everything readers wrote since the snapshot and adds what the older version can store. Prints what it left out |
| `backup return-left-out <dir>` | For `wordperch update`. Adds what the version before had no place for, from the folder kept when the server went back. Prints how many things are back and whether some still wait |
| `backup hand-back <snapshot> <dir>` | For [going back to a server from before the manager](server-takeover.md#going-back). Prepares the snapshot's database with today's access: what was withdrawn since stays withdrawn, and changed passwords stay changed |
| `plugins install FILE --grant P,Q` | Installs a plugin package into a stopped server and approves exactly those permissions |
| `plugins shelf` | Fails unless every plugin that ships with this build is beside it, complete and reviewed. The Nix build runs it |
| `agents check` | Reports whether this host can run the configured agent programs, as one JSON line |
| `diagnostics export <file.jsonl.gz>`, `diagnostics delete` | Writes the server's [records of its own errors and timings](diagnostics.md) to a new file, without reading content; deletes them all |
| `relay` | Runs the push relay for Apple devices (see [Push](#push)) |

Commands read only what they need: the state and assets folders (`WORDPERCH_STATE_DIR`, `WORDPERCH_ASSETS_DIR`), and `WORDPERCH_KEY_FILE` for `init-key`. Each failure prints "WordPerch could not start or run the command: …" and exits 1. `claim`, `recover`, `appoint`, `password`, `backup now`, `backup create*`, `import-writes`, `return-left-out` and `plugins install` migrate the database first. `verify`, `restore` and `export-since` never open the live database for writing.

### Settings

The server reads `WORDPERCH_*` environment variables: the bind address and port, `WORDPERCH_BASE_PATH`, `WORDPERCH_PUBLIC_ORIGIN`, `WORDPERCH_WEB_DIR` (the Flutter web reader), the state, assets, backup and plugins folders, the folder the owner shares with [plugins that read files](background-music.md#folders-for-any-plugin) (`WORDPERCH_SHARED_DIR`, or `WORDPERCH_MUSIC_DIR` as before #337), the [plugin shelf](plugin-marketplace.md#the-shelf) (`WORDPERCH_SHELF_DIR`, and `WORDPERCH_SHELF_ENABLED` for items that are off by default), the key file, `WORDPERCH_KAVITA_URL` and `WORDPERCH_KAVITA_CA_FILE`, `WORDPERCH_CATALOG_PAGE_SIZE` (1 to 100, default 30), `WORDPERCH_DEVELOPMENT_MODE` ([development mode](diagnostics.md#development-mode) for the owner's own accounts, on a development install), and the AI settings (`WORDPERCH_AI_PROVIDERS`, `WORDPERCH_OPENROUTER_BASE`, `WORDPERCH_MODEL_COMPARISON`, and the agent settings). [Household setup](household-setup.md) and [deploy](../../../deploy/README.md) list what an install sets. `WORDPERCH_ADDRESS_DIR` turns on [the secure address](server-address.md) and names its folder. [The server manager](server-manager.md) sets that one and four more: `WORDPERCH_UPDATES_DIR` names the folder where the server leaves [requests for an update](server-manager.md#from-the-app), `WORDPERCH_MANAGED=1` keeps the setup link out of the log and says that `wordperch` is the command here, `WORDPERCH_LOCAL_BUILD=1` makes the log, the release notes and `GET /api/v2/release` say that nobody signed the build, and `WORDPERCH_REHEARSAL=1` serves without starting any background work, for trying a version on a copy. The household's `start` script sets `WORDPERCH_LAUNCHER=start`, so messages and pages name `./start` instead.

### Start-up

1. Migrate the database ([Storage keeps its format](#storage-keeps-its-format)).
2. Make the installation key on a new server ([the rules](household-setup.md#the-encryption-key), `api/installation_key.rs`).
3. When a library can be served (a first library or `WORDPERCH_KAVITA_URL`, an address that parses, the installation key and a usable CA bundle), move readers' Kavita keys into their vaults and fill in missing ISBN-13s (`api/library_start.rs`). Each runs in its own transaction; a failure is logged and leaves that step's rows as they were.
4. Mark AI tasks the last run left queued or running as failed (`server_restarted`), and remove agent containers the last run left.
5. Check the web folder holds the Flutter reader with its assets (`wordperch_http::require_reader_client`).
6. Listen, and start the loops: the job queue, push, automations, the hourly Home edition, the minute sweep, [tidying notes](../intelligence/notebook.md#tidying) if it is turned on, image updates and plugins.

On `SIGTERM` the server stops accepting connections, drains them for up to ten seconds and closes the plugin host.

### Requests

Every request goes through the same steps before its route (`crates/http/src/api`):

- **Script keys** (`script_keys.rs`). A first `Authorization` that is an API key (`Bearer wpk_…`) is authenticated in one write transaction. A key that isn't live gets 401 `api_key_invalid`; one without the route's scope gets 403 `api_key_scope`. Every request a live key makes is logged to `api_key_use` with its path and status. Any other `Authorization` is left to the route. A key belongs in that header only. In the reader cookie it signs nobody in, because that way it skipped its scopes and the log ([API keys](api-keys.md)).
- **Reader permissions** (`fallback/permission.rs`): 403 `permission_denied` before routing.
- **Routing** (`fallback/`). The handlers are asked first. The route tree in `api/fallback/routes.txt` decides only what none of them takes, and odd spellings of a path. `every_contract_operation_is_found` keeps it complete, because the check that every route declares what it needs goes through that list. Empty segments are dropped and each segment is decoded on its own, so `/api/v2//me` and `/api/v2/m%65` reach `GET /me`. A path with a malformed escape is a plain-text 400 `Url decode failed for …`. A miss is an empty 404, a known path with another method an empty 405 with no `Allow`, and the voice socket without its upgrade headers an empty 400. `{base}` and `{base}/reader` redirect with an empty 302 to `{base}/reader/`.
- **Queries** (`crate::query`). A name without `=` has an empty value, `+` is a space, and bytes that aren't UTF-8 decode leniently. An escape that can't be decoded is a plain-text 400 `Unable to decode query parameters`. Numbers accept digits of any script.
- **Bodies** (`wordperch_core::json`). JSON bodies are read strictly: whole numbers may be quoted or use exponents, a repeated key keeps its last value, and `null` is allowed only where a value may be missing. A body the reader refuses gets the route's 400 code. `ignoreUnknownKeys` mode is used only for imports.
- **Headers** are read as their first value, in ISO-8859-1.
- **Stored state that doesn't read** (`wordperch_core::thrown`): a plain-text 500 with a precise message. This shouldn't happen; none is declared in the contract.
- **Private replies.** A reply that depends on who asks carries the private cache headers. Where a refusal comes after the reply was made private, they are sent twice; clients and the conformance suite expect this.
- **Health.** `/health/live` answers once the process runs. `/health/ready` answers 200 `{"status":"ok"}` once the installation's row reads, else 503 `storage_unavailable`.
- **The web reader's files** (`reader.rs`, `mimes.rs`): segments decoded, `.` and `..` resolved without leaving the folder, a folder serves its `index.html` or nothing, a `.gz` beside a file for a client that takes gzip, SHA-256 ETags and 304s.

### Compressed replies

`api/compress.rs` sends a reader's long JSON replies as gzip when the request's `Accept-Encoding` takes it. These are Home, the shelves, series, authors, lists, a book's page, notes and bookmarks, highlights, statistics, conversations, X-Ray and a book's text. The apps and browsers ask for gzip and unpack it on their own. A reply that could have been compressed says `Vary: Accept-Encoding` either way.

These stay as they are:

- anything under 1,400 bytes, which fits one network packet already;
- replies with an `ETag` (a reading position), so the tag stays strong and `If-Match`, `If-None-Match` and 304 mean what they did;
- anything but a 200, so ranges and refusals are untouched;
- anything but JSON of a known length: event streams, live voice, covers, audio, downloads and exports.

**BREACH.** Compression can give away a secret when one reply holds both the secret and text an attacker chooses, because a right guess makes the reply shorter. So the list names the routes that are compressed, and a new route is left out until someone adds it.

- Sign-in, setup, invitations, passkeys, pairing, API keys, agents, reading-app passwords, one-time links and everything in Admin are never compressed. Neither is any reply that sets a cookie.
- Search is never compressed: its reply repeats the words asked for, next to the reader's own library.
- A shelf's `nextCursor` is sealed with a new nonce for every reply, so no two replies hold the same bytes to guess at.
- The attack also needs a victim's browser to send many requests from another site. The session cookie is `SameSite=Strict`, so those arrive signed out.

The level is 4. Of the levels measured (1, 2, 3, 4, 6 and 9), 1 makes the longest reply half as large again as 4 does. Going from 4 to 6 saves 5% more bytes there for a third more processor time, and 9 is slower than 6 and no smaller. A reply over 64 KB is compressed on a blocking thread, so it holds up nobody else. The sizes and times are in [the performance baseline](rust-baseline.md#compressed-replies).

### Rate limits

Installation-wide windows, with `X-RateLimit-*` headers and a 429 (`api/limit.rs`): `reader-sign-in` 15 a minute, `oidc-sign-in` 60 (start, callback and back-channel logout), `display-pairing` 180 (pairing, and a TV's study tickets), `agents` 300 (`/mcp`), `reading-apps` 600 (`/opds`).

### What lives in memory

Almost everything is a row, read on each request. The exceptions are per process and end with a restart:

- the rate limit windows;
- one-time links: an original's download, a reader's export and a highlights export (five minutes each);
- which file each reader last had checked for a book, and the ten-minute throttle on offline confirmations;
- AI tasks while they run, the task stream, and the key that seals X-Ray's offers and Study's tickets;
- OpenRouter's public model list (six hours) and a library's writers (six hours);
- the plugin host's instances.

The boot ID, made at each start, marks which reading leases are live: a lease from an earlier start is over.

## Accounts and sign-in

The storage is `crates/accounts`; the routes are in `crates/http/src/api` (`setup.rs`, `sessions.rs`, `sign_in.rs`, `local.rs`, `oidc.rs`, `display.rs`, `keys.rs`, `readers.rs`).

- **Setup and the owner.** `GET /setup`, `POST /setup/claim`, the setup checklist, recovery, and the owner's readers and their permissions. A reader's permissions are the owner's choice or follow the provider's groups.
- **WordPerch accounts** (`wordperch_accounts::local`, `passkeys`). A password, a passkey or the admin's one-time code opens a reader session, and so does a linked identity. Nothing else does. See [every way in](independent-accounts.md#every-way-in).
- **Connecting Kavita** (`wordperch-kavita`): `GET /api/Account` and `POST /api/Account/login`, 3 seconds to connect and 8 in all, no redirects and no proxy. HTTPS uses rustls with *ring*. A `WORDPERCH_KAVITA_CA_FILE` bundle is the only trust for an `https` Kavita; without one, Mozilla's roots are used. A reader's Kavita key is kept in their vault (`reader_credential`, sealed with their data key, which the installation key wraps), with an audit row for each change.
- **OpenID Connect** (`wordperch_accounts::identity`). The provider is the environment's or the one the owner saved. Tokens are checked with *ring* (RSA up to 8192 bits, ECDSA, Ed25519) and the nonce compared in constant time. Once a minute, sessions the provider has ended are ended here too. An identity opens only the account it was linked to (`wordperch_accounts::outside`).
- **Sessions and TVs.** `GET /me`, sign-out, capabilities, display pairing (five routes), devices. A paired TV acts as its reader under `/api/v2/display`.
- **API keys.** The owner's and readers' keys (`/admin/keys`, `/me/keys`), with scopes and a use log.

## Library and reading

The storage is in `crates/library` (catalogue, shelves, fonts, loans, the Inbox, notes, highlights, bookmarks, Home) and `crates/reading` (settings, places, reading evidence, statistics and goals, marks, feedback, export and import). Pure rules are in `crates/core`.

### Text rules

Stored text and offsets count UTF-16 code units (`wordperch_core::utf16`). A cut never leaves half a surrogate pair; a lone one is written as `?`. Words split at ASCII whitespace. Case folding in patterns is ASCII-only unless a rule says otherwise. These rules match how existing positions, anchors and stored text were written, so they never move.

### The library and its catalogue

- **Served or not** (`api/served.rs`). A library is served when there is a first library (or `WORDPERCH_KAVITA_URL`, written as the first library), its address parses (HTTP only with `WORDPERCH_ALLOW_PRIVATE_HTTP=true`), the installation key loads and, for HTTPS, the CA bundle. Otherwise reader routes answer 503 `reader_unavailable`. Only the first library is served; others are listed as `disabled` or `unavailable`.
- **Setup and replacement** (`api/library_setup.rs`): connecting the first library, and previewing and activating a replacement source.
- **Catalogue syncs** (`wordperch_library::catalog::sync`). A reader's request queues a `catalog_sync` job when their catalogue is older than 15 minutes (2 minutes after a failure, or sooner when the library only failed to answer: see below). The runner claims up to eight at once, finds the reader's key, writes the catalogue in transactions, and reports progress. Failure reasons are `reader_signed_out`, `upstream_key_rejected`, `library_unreachable`, `library_changed` and `unexpected_error`. A refused key signs the reader out. Reading the state and submitting the job happen in one write, so one reader never has two syncs queued.
- **Slow libraries** (`crates/http/src/api/catalog/arriving.rs`). Home and the shelf carry an optional `arriving` while books may be missing: `loading` during a library's first sync, `slow` when a library didn't answer, `failed` when its first sync ended in an error or its plugin is off. With several libraries, `loading` wins over `slow`, and `slow` over `failed`, and `arrivingFrom` names the libraries it's about. The other libraries' books still show. A page waits for a library as long as it usually takes, and at least 3 seconds; then the page leaves it out as `loading`, and the request to it goes on in the background. A library whose age limit isn't known yet gets its full 10 seconds. One that didn't answer is left out at once. Every 5 seconds a single page asks it again and waits a second at most, so a silent library holds nobody up (`crates/http/src/api/catalog/reached.rs`, [#388](https://github.com/StevenBuglione/wordperch/issues/388)). Opening a book from it still waits. After a minute without an answer, `silentForAWhile` is set and the app says the library isn't answering instead of slow. A library that didn't answer rests for 10, 20, 40, 80 and then 120 seconds before a request queues its sync again, and the first answer clears that. A page waits three seconds for authors' names at most, and a library plugin's 10 seconds start once the call has its turn. The app shows the state in words, naming the library when there is more than one. The Library page says it's loading after two seconds. The app looks again by itself while the page is open: after 3 seconds, then 10, 20, 40, 80 and 120. Books already on screen stay. An app that doesn't know the field shows an empty library as before. `tests/integration/slow_library.py` checks it with a library that takes 4 seconds for each answer.
- **Reading the catalogue** (`catalog::query`): visibility, full-text search, orders, keyset pages, series, writers, smart-shelf rules and series totals. Every read may write: it renews the session, keeps the account's creation time and may queue a sync.
- **Before the first sync**, a reader's shelf, writers, series, search and Home are listed live from Kavita, with sealed `live.` cursors.
- **Cursors** are sealed with the installation's AEAD and bound to the library, the reader, their session (or TV) and the list's filters. Anything wrong with one is 422 `invalid_catalog_cursor`.
- **IDs.** A library's own ID is written as a JSON number when it is a plain number of up to nine digits, otherwise as a string.
- **Search** (`catalog::search`): series, the 30 best book titles, writers whose names hold every word, the nearest spelling (Damerau-Levenshtein), and people from X-Ray in the reader's six most recent books, only up to where they have read. Queries are trimmed and at most 100 UTF-16 units.
- **Works** (`wordperch_library::matching`): the owner's matches, decisions and splits of copies.

### Access to a book

`book::checked_edition` is the access check for every per-book route:

1. Find the edition's book (`book_not_found`) and end past-due loans.
2. Read the active library's copy and its catalogue row.
3. Ask Kavita for the reader's account, libraries and the copy's series at once. A refused or unknown series hides the copy without signing the reader out.
4. The book is readable when its series' library is one the reader may see, the age rating is allowed and the reader may download (`download_denied`).

A refusal that means the reader can no longer read the book deletes their offline access. When the library doesn't answer at all, a book confirmed in the last 30 days stays readable.

**Lent books.** A book another reader lent this one is opened through the lender's access: the borrower's age limit, then the lender's account (ending the loan with `lender_lost_access` when the lender can no longer open or download it), then both readers still signed in.

### Places, evidence and shared reading

The rules are pure functions in `wordperch_core::reading`, pinned by vectors in `tests/fixtures/reading.json` and `tests/fixtures/reading-rules/` (`crates/core/tests/reading_rules.rs`). `./tools/verify fixture-parity` runs them with the Dart client's.

| Module | What it decides |
| --- | --- |
| `anchor` | Valid offsets and quotes for an anchor |
| `coverage` | Merged read ranges and the confirmed prefix |
| `edition_map` | Places, ranges and headings carried between editions |
| `reach` | The spoiler fence (`ConfirmedReach`), with its front-matter allowance |
| `evidence` | Dwell, the writer's start, acknowledged ranges and reading time |
| `checkpoint` | Device labels, preconditions and whether a save wins |
| `kavita` | Kavita's places and times |
| `chapters` | Completed chapters |
| `shared` | Shared reading's commands |

- **Places** (`PUT /editions/{edition}/progress`): preconditions (428), the body, `WordPerch-Reader` (`checkpoint_reader_changed`), then the book. A save another device overtook answers 412 `checkpoint_changed` with the newer place and its `ETag`. A reused operation answers 409. A TV's save is clamped to its section's length.
- **The evidence writer and shared reading.** Every lease and session is a row (`reading_evidence_writer`, `shared_reading`, `shared_reading_receipt`), live only under the boot it was written in and while its time holds. A command's receipt is kept for 1024 revisions.
- **Display.** The word a phone puts on its TV, the TV's reports and the phone as its remote are rows too (`display_reader_session`, `display_now`, `display_remote_command`). A TV is live for 20 seconds after its last report; a remote request lapses after 30.

### Notes, highlights and the rest

- Notes with revisions, drafts, suggestions (merges and tags), the notebook, highlights and their export, bookmarks (at most 500 a book), marks, feedback and statistics. A highlight emits `highlight.created`, a note `note.created`, except for a book the reader keeps private from AI.
- Flashcards' review rows are kept by SQLite triggers; connections open with foreign keys on.
- **Home** (`wordperch_library::home`, [#99](https://github.com/StevenBuglione/wordperch/issues/99)): the reader's rows, the owner's controls and dates, and the household edition, built 30 seconds after start and every hour, with no model. A reader's day uses their clock's offset when it is a real one, else the server's zone.
- **Covers and the sign-in wall.** Readers see the cover of an authorized copy. A rejected library key requires re-linking. Denied, missing, empty, unsupported and oversized covers appear unavailable. Supported types are JPEG, PNG, WebP and GIF up to 2 MiB. The signed-out reader defaults to bundled artwork. Only an explicit owner setting enables the 24-slot wall under `WORDPERCH_ASSETS_DIR/showcase/everyone-<source>`. It holds only covers of books that every current reader may open (`api/covers/everyone.rs`), checked when a cover is kept and again each time the wall is read. With a Kavita, every copy of the book has to be in one of its libraries that each reader's last finished sync listed, within the owner's permissions and that reader's age limit. A reader without a Kavita account, or whose libraries aren't known, leaves the wall empty. Without a Kavita, the shared folders every reader is allowed count. Private books, unshared added libraries and readers' own linked servers are never on it. Pictures in the folders of earlier versions are no longer read. See [account and library administration](account-library-review.md).
- **Whole covers.** Kavita makes every cover 320 × 455 and squeezes or cuts any other shape. When the server keeps the book's file, `prepare/covers.rs` answers with the EPUB's own picture instead, everywhere the cover is served. It does so only when the file's picture decodes, is at least as large as the library's in both directions, has a shape between .5 and 1, and shows the same thing. A cover chosen by hand in the library therefore stays. The helper compares the two pictures and scales the file's to at most 960 pixels high, as JPEG. The result, or the refusal, is kept under `staging/whole-covers/<digest>/`, named for the library's picture and the rules (`RULES` in `book_cover.rs`), so a changed cover is compared again. It leaves with the book's file and is never backed up. The check for blank and repeated covers still looks at the library's picture. For books without a file, see the next point.
- **Whole covers without the file** ([#392](https://github.com/StevenBuglione/wordperch/issues/392)). For a book the server has no file of, the job `whole_covers` (`api/whole_covers.rs`) reads the cover out of the library's file without fetching the whole of it. It follows every cover check. An EPUB is a zip archive, so the end of the file says where everything is: `LibraryProvider::part` asks for that end, the package document and the picture, and `wordperch_content::parts` puts them together. The picture must pass the same rules as above. It is kept as `staging/fetched-covers/<digest>.jpg`, named for the library's picture. A cover that is missing, broken or refused leaves an empty `.none` file, named for the picture, the copy and the change of its series, so the book is asked for again only when it changes in the library. The cover route only looks for the kept picture and never waits for the library. Serving a kept file still comes first.
  - One library is asked for one part at a time, with half a second between books. The job waits while somebody opens a book and while the library's covers are being checked.
  - One request without an answer ends the round, and a library known to be silent isn't asked at all. The book that ended a round goes last in the next one. A reader who may not download has their round ended too, and isn't tried again for a day. A library that ignores byte ranges ends the round after three books.
  - Books with a cover of their own, books that aren't EPUBs and folder libraries are left out.
- **Covers in sizes.** `size=small` (at most 240 pixels wide) and `size=medium` (540) on both cover routes, for readers and paired TVs. Without `size` the full picture is sent as before, and an older app sees no change. Every request passes the same check as the full cover, with the reader's access asked live, before anything kept is used. The helper makes both sizes in one run, never larger than the source, and keeps the source itself where that is lighter. `prepare/sized.rs` keeps them under `staging/sized-covers/<book>/`, named for the picture they were made from. A small note beside them says which picture a copy of the book has, for which file and which change of its series. A changed series, a new or evicted file, or a day's age fetches the library's cover again. After ten minutes the kept one is sent and the library's is looked at in the background. A cover chosen here is named by its own version, so it shows at once. Requests for the same cover wait for the one that is making it. The folder holds 512 MB: the longest unused leave first, and anything unused for 60 days. A book's folder leaves with the book and when its chosen cover changes. Nothing is in the database or in a backup. Answers carry an `ETag` and `private, no-cache`, so an unchanged cover answers 304. A cover the helper can't draw is sent as it is. The phone, iPad and browser ask for the smallest size at least as wide as the cover is drawn on that screen (`HeldCovers`), use a larger one they already hold, and take the full picture from a server without sizes.
- **A reader's data** (`api/reader_data.rs`): forgetting a book, deleting a profile (71 personal tables; the Kavita account stays), and importing an export's ZIP or JSON (at most 32 MiB and 500 books), with notes placed by their words.
- **Time zones** (`wordperch_core::java::zone`). Statistics and metadata schedules read region zones from the system's time-zone database through `jiff`. The server package sets `TZDIR` to Nix's `tzdata`, so a release never reads the host's copy. Loan due dates, Home's day and the hourly edition use the server's own zone (`system_offset`).

## Book formats

Preparing a book, and every route that reads a book's file, are in `crates/content` (synchronous, no database), the helper program `crates/content-helper`, and `crates/http/src/api/prepare/`.

| Format | Text version | Read by |
| --- | --- | --- |
| EPUB | `wp-epub-text-1` | `wordperch_content::epub` |
| KEPUB | `wp-kepub-1` | converted to EPUB, then read as one |
| FB2, FB2 in a zip | `wp-fb2-1` | converted to EPUB, then read as one |
| CBZ, CB7, CBR | `wp-comic-1` | `wordperch_content::comic` |
| PDF | `wp-pdf-text-2` | pdfium, in the helper |

- **Text never moves.** A text version promises the same text, blocks, metadata, markup and layout for the same file. `tests/fixtures/formats/` records the expected output for every book in `tests/fixtures` and for a synthetic corpus of awkward inputs (`tests/fixtures/formats.py`); `./tools/verify fixture-parity` checks it. Generated files (converted EPUBs, drawn pages) are caches and may differ.
- **The rules underneath** (`wordperch_content::java`): float formatting, UTF-8 decoding with replacements, `\s`, `\p{Z}` and digits from Unicode 13, simple case mapping, URI and URL decoding for hrefs, and the sort and map orders comic pages are listed in. `wordperch_content::zip` reads archives entry by entry from the central directory.
- **Native code runs in a helper process.** pdfium (PDF) and UnRAR (CBR) are C and C++ libraries that read whatever a library holds, so the server never links them. For each such job it starts `wordperch-content-helper`, installed next to `wordperch` (or named by `WORDPERCH_CONTENT_HELPER`). It writes one JSON request to its standard input and reads one JSON reply (`wordperch_content::helper`, protocol 1). The helper caps its own address space, CPU time and file size and turns off core dumps before it reads anything. The server runs it with an empty environment, kills it at a timeout and stops reading past an output limit. A crash, a timeout or an unreadable reply fails that job only. The tags and covers of the owner's [music files](background-music.md) are read there too: that library is Rust, but the files are as untrusted. The architecture tests keep `pdfium-render`, `unrar` and `symphonia` in the helper. The helper does not yet confine what it can read (seccomp or Landlock); it is given paths the server checked.
- **Kavita's original.** `Kavita::download` streams `Download/chapter` to a file, hashing as it writes, at most 512 MiB, within 8 seconds. 401 and 403 are `download_denied`, 404 `book_not_found`, too large `epub_size_limit`, an empty or short body `incomplete_epub`, anything else `upstream_unavailable`.

### Preparing and the book routes

`POST /books/{id}/prepare` (`prepare/mod.rs`):

1. The reader's access (or a loan's), and `download_denied`.
2. The file this reader had checked before, if the library reports no change. It is checked again behind the answer.
3. The reading order (`Series/volumes`).
4. The download to a temporary file, then the 32 MiB limit; only a comic may pass it.
5. An EPUB, KEPUB or FB2 digest already prepared reuses its edition without reading the file again.
6. The format, detected in this order: PDF, comic, KEPUB or FB2, a Kindle book (refused with `unsupported_kindle_book` or `unsupported_ebook_drm` after the size check), then EPUB.
7. The original kept under `originals/<sha>.epub`, and the edition, resources, blocks and metadata written in one transaction, with notes and places carried from the reader's earlier edition.

**A file that was checked before** opens without waiting for a download. The server remembers, for each reader and book, which file it had from the library and when. It keeps this in memory, so the first opening after a restart downloads the file.

- **Before the answer**, as for every opening, the server asks the library whether the reader may still open the book. An hour after the last check it also asks whether the library still lists the file.
- **Behind the answer**, the server downloads the file again and compares it. The same file counts as checked for another hour. A different one is used from the next opening on, with notes and places carried as in step 7. A change the library has already scanned is noticed before the answer.
- **Refusals.** When the download is refused or the book is gone, the reader's checked file and their right to open the book offline are forgotten, so the next opening asks for the file first. An opening more than an hour after the last check waits for the answer of an earlier one that is still running. If the library is away, nothing is forgotten and the next opening checks again.
- **How often.** Within the hour, at most one check in ten seconds for a book. The server never downloads the same book twice at the same time to open or check it, whoever asks.

A book opened exactly as it was left has nothing to save but two times: when it was last opened and when its file was last used. The server then answers from a reading connection and saves the times right afterwards, through the same write path as everything else, because waiting for the disk took up to 117 ms on a busy computer. Anything else to put right (another edition, a note or bookmark elsewhere, a joined copy, a file that was let go) is saved before the answer, as always. Until the times are saved, the file can't be evicted; if saving them fails, it stays protected until the server restarts and the failure is logged. A stopping server waits up to ten seconds for these saves.

Prefetching the next book and evicting originals within the owner's cap run after each preparation and at start.

- **Routes.** For an edition: `markup`, `image`, `pages`, `pages/{page}`, `pages/{page}/words`, with the TV's twins, and `content-link` and `content` for the original. `content` answers a single range with 206 (several ranges merged into one), 416 outside the file, the whole file when `If-Range` names another tag, with `Accept-Ranges`, `ETag` and `Content-Disposition`. A KEPUB, FB2 or comic downloads as it came, with its own type.
- **`pdf_pages`.** Every page of a PDF or a comic is drawn in the background in one lane, with progress and a checkpoint. A page drawn on demand queues the rest at most once a day.
- **Older PDF editions.** A `wp-pdf-text-1` edition (`PDFBOX_TEXT_VERSION`) answers `edition_requires_prepare` for its markup, images, layout, pages and words, so the reader prepares the book again and gets a `-2` edition. Notes, bookmarks and places carry across by the edition map.

### Reader fonts

`POST /me/fonts` (`wordperch_content::fonts`, `wordperch_library::fonts::add`) checks sfnt, WOFF and WOFF2 fonts, names them and keeps their plain bytes, weight, slant and writing systems. WOFF2's Brotli stream is decoded with `brotli-decompressor`, and its transformed `glyf`, `loca` and `hmtx` are rebuilt. `fontbox` reads every table in the directory as FontBox 3.0.8 does, up to the point where it would refuse the font: the `cmap` subtable choice, `name` decoding, `GSUB`, `post`, `kern`, `VORG` and, for an OTF, the whole CFF.

- **Limits.** 10 MiB a font, checked from `Content-Length` and then the bytes; 40 fonts and 200 MiB a reader. The rest of an upload is read and dropped (up to 64 MiB) so a client still sending gets the answer.
- **Hostile files.** Where FontBox would loop or allocate without bound, the reader reads lazily and reaches the same answer. Two approximations are documented in the module: bytes after a WOFF2's Brotli stream longer than 4 KB, and a composite glyph 0 nested deep enough to overflow FontBox's stack, which is not followed.
- **Vectors.** 315: the fixture fonts, a synthetic corpus (odd directories and names, every `cmap` format, composite glyphs, named and CID-keyed CFF, WOFF, WOFF2 with transformed tables, collections), 12 seeded damaged copies and two truncations of each.

### PDF

- **pdfium.** The flake takes `pdfium` from the pinned nixpkgs (build 8110). `pdfium-render` 0.9.7 loads it at run time from `WORDPERCH_PDFIUM_LIBRARY`, which the server's Nix build bakes into the helper. Without a library the helper answers `pdfium_unavailable`. `pdfium-render` needs its `thread_safe` feature even in a single-threaded helper, because only then does `Pdfium::new` initialise the library.
- **Helper jobs.** `PdfRead` gives every page's size, rotation and text, plus the outline, title, author and language. `PdfWords` gives one page's word boxes. `PdfRender` draws one page. Encrypted files are `unsupported_pdf_encryption`, files over 5,000 pages `pdf_text_limit`, anything pdfium can't open or a panic `invalid_pdf`.
- **Text.** `wordperch_content::pdf::strip` orders pdfium's glyphs by PDFBox's `PDFTextStripper` rules: position sort, overlapping and duplicate glyphs, diacritics, word and line separation, paragraph starts and indents, list items, NFKC and bidi word order. Then come the chapter plan, page-number lines, hyphen joins, title and limits. pdfium reports no font height or space width, so standard-14 fonts that aren't embedded use the AFM heights and space widths. Other fonts use the glyph box height × 0.625 and the page's own space advance.
- **Files.** The layout is `pages/<sha>/layout-2.json`, the words `words-<n>-2.json`, and drawn pages `<page>-<width>-2.png` with the version in their ETag. Page images keep the target width and a height that is the page's aspect ratio floored. Text pages are PNG and scans JPEG at quality 85, on white, with annotations and form fields drawn.
- **Carried notes.** For each fixture, a note, a bookmark and a confirmed range at every 10th word of the `-1` text, 1 to 12 words long, carry to `-2` with the edition map: every one on every fixture (`text.pdf` 183, `columns.pdf` 249, `hyphenation.pdf` 89, `indents.pdf` 131, `ligatures.pdf` 53, `rotated.pdf` 124, `rtl.pdf` 45). A note that doesn't carry is marked for review, never lost.

### EPUB

- **Readers.** `wordperch_content::epub` (`wp-epub-text-1`). Chapters are parsed by html5ever into WordPerch's own tree (`wordperch_content::html`), which follows jsoup 1.24's model: its tag sets, `text()` rules and errors. The container and package go through `wordperch_content::xml`, which decodes bytes as Xerces does and parses with roxmltree, DOCTYPE refused.
- **Where jsoup leaves the HTML standard.** html5ever follows the standard, so a wrapper between its tokenizer and tree builder (`html/tokens.rs`) does what jsoup does instead:
  - CR and CRLF stay as written. This matters where whitespace is kept (`pre`, notes, `alt`).
  - The first line break after `<pre>`, `<listing>` or `<textarea>` is dropped however it was written.
  - Whitespace after `</body>` goes to the `html` element, and after `</html>` to the document.
  - A `<noscript>` holds markup, not raw text, until its own `</noscript>` (`html/island.rs`).
  - Lone surrogates written as references survive, and `<template>` contents are ordinary children.
- **Where Xerces leaves roxmltree.** `xml` picks the reader from the byte order mark or first four bytes (UTF-8, UTF-16, UCS-4, EBCDIC) and switches right after `?>` to the declared encoding:
  - UTF-8 is strict, with overlong forms refused; `US-ASCII` refuses bytes from 0x80 up.
  - Every single-byte charset Xerces names maps to its table (`xml/charsets.rs`): ISO-8859-x, windows-125x, KOI8-R and the IBM PC and EBCDIC code pages. Multi-byte charsets are under [KEPUB and FB2](#kepub-and-fb2).
  - The declaration's order, spacing and version are checked, and so are XML 1.1's line ends and control references.
  - XML 1.0 names follow the fourth edition's tables (`xml/names.rs`), narrower than roxmltree's fifth edition.
  - Secure processing's name and attribute limits apply.
- **Corpus.** `tests/fixtures/formats.py` writes 85 EPUBs beside the repository's own: HTML rules (misnesting, tables, ruby, `pre`, `noscript`, `template`, SVG and MathML, entities, 600-deep nesting, CRLF, `plaintext`), notes, metadata limits, 25 encodings and declarations, 28 package and archive rules, and 16 seeded random books. 104 EPUB vectors are checked, and `epub_fuzz.rs` runs 8,000 seeded random HTML and XML inputs.
- **Inputs read differently on purpose.** Three classes don't follow jsoup and Xerces. Each has a `residual-*.epub` vector, and the test requires it to differ exactly there:
  - **Nesting deeper than 512 elements.** jsoup closes the deepest open element when its stack reaches 512. html5ever has no limit and keeps its stack private. For `<div>` × 600 then `<p>a<b>b</b></p>`, jsoup gives `"a\n\nb"` and WordPerch `"ab"`.
  - **A tag that mixes line-break forms around an attribute value.** html5ever reports no positions inside a tag, so a CR inside an attribute value comes back only when every break in that tag is written the same way. For `<img\nsrc='…' alt='one\r\ntwo'/>`, the `alt` is `one\ntwo`.
  - **Charsets with no decoder here**, such as Big5-HKSCS (`residual-opf-big5-hkscs.epub`), are refused as `invalid_epub`.
- **Pictures inside SVG.** The recorded reading dropped every `<svg>`, so a cover page written as `<svg><image xlink:href="cover.jpg"/></svg>`, as Calibre writes them, was empty. WordPerch replaces each `<svg>` with the pictures it shows. Only the picture's `xlink:href` or `href` is kept, and only if it names a file in the book. Scripts, styles, links, words and outside addresses in the drawing are dropped. The text, its version and every reading position stay the same. Marks are read from the book when a chapter is opened, so a stored book needs no new preparation.

### KEPUB and FB2

- **Conversion.** `wordperch_content::ebooks` converts a KEPUB or FB2 to an EPUB (`converted/<sha>.epub`, written through a temporary file and a rename), then reads it with `epub::extract`. Every file in the converted archive is fixed byte for byte; the archive's own bytes are a cache.
- **KEPUB.** `koboSpan` wrappers are found with hand-written matchers over UTF-16 units: ASCII-only case folding, `\s`, and word boundaries as Unicode 13 sees them (`java::chars::is_letter_or_digit` and `is_non_spacing_mark` correct newer tables back to Unicode 13).
- **FB2.** Attribute lookups follow the DOM's attribute order, sorted by qualified name with namespace declarations included.
- **Charsets** (`xml/multibyte`). Multi-byte decoders for Shift_JIS, windows-31j, EUC-KR, GB2312, GBK, Big5, JIS X 0208 and 0212, EUC-JP, GB18030, ISO-2022-JP, -KR and -CN, for FB2 and the EPUB container and package alike. A malformed or unmappable sequence takes exactly as many bytes as the JDK's decoder takes; a short tail becomes one U+FFFD. The mappings are `encoding_rs`, corrected where the JDK 17 tables differ (`xml/multibyte/tables.rs`, 197 runs), plus the JDK's CNS 11643 planes for ISO-2022-CN. Encoding names follow the JDK's (`xml/java_names.rs`): `Cp1252`, `UTF8`, `SJIS`, `x-MacRoman` and the like all read. `tests/fixtures/formats/java-charsets.json` checks every two-byte input, every GB18030 four-byte sequence and 100,000 seeded random strings per decoder.
- **Inputs read differently on purpose.**
  - A document in one of the 51 charsets with no decoder here (Big5-HKSCS, EUC-TW, ISO-2022-JP-2, the IBM double-byte pages, UTF-32, CESU-8 and the like) is `invalid_fb2` or `invalid_epub`.
  - A KEPUB with two entries of one name, and a Kindle header cut short before its record offset, are `io` failures, answered as a 500.

### Comics

- **Readers.** `wordperch_content::comic` (`wp-comic-1`). CBZ goes through `wordperch_content::zip`. CB7 is read by sevenz-rust2 (LZMA, LZMA2, BZip2, Deflate, BCJ, Delta). CBR is read by RARLAB's UnRAR through `unrar`, only in the helper; `deny.toml` admits the UnRAR licence for `unrar_sys` alone. ComicInfo.xml is read with namespaces off.
- **Page sizes.** A page is a picture whose size can be read, so `comic::size` reads headers as the JDK 17 ImageIO readers and TwelveMonkeys WebP 3.12 do. It picks the reader in ImageIO's order (TIFF, BMP, WBMP, WebP, GIF, PNG, JPEG) and refuses where they would. JPEG follows libjpeg-turbo 3.1's marker reader. `formats/images.json` records 1,358 pictures.
- **Order.** Pages are sorted in natural order; `realistic_page_names_never_make_a_hash_map_bucket_a_tree` covers naming schemes up to 2,000 pages.
- **Drawn pages.** Page *n* is the picture the layout lists: the last entry with that name whose size can be read (`comic::page_bytes`). The helper draws it with the width cap, a 6,480-pixel height cap, halving and then a bilinear step, on white, JPEG at quality 0.88, named `<page>-<width>-2.jpg` (`COMIC_PAGES_VERSION` 2, also in the ETag). A 120-megapixel picture is `comic_page_limit`. A picture whose size reads but whose pixels don't decode is drawn blank. WBMP is decoded by the helper itself.
- **Approximations.** These inputs may read differently from ImageIO and Commons Compress. No vector differs, and each is documented in its module:
  - **Pictures.** An embedded ICC profile is checked as `ICC_Profile.getInstance` checks its header, not loaded by LittleCMS. A JPEG that starts with a tables-only stream has its tables read by an approximation of the native reader's rules. A TIFF is read only as far as its first IFD's size fields; one with no dimensions but tag 513 is refused.
  - **7z.** Deflate64 isn't decoded, so such a CB7 is `invalid_comic`. A damaged header, an LZMA dictionary over 1.5 GiB or a name with a lone surrogate may fail differently.
  - **RAR.** Every header is listed before any page, so damage there is `invalid_comic`. Files split over volumes are `invalid_comic`.

  If one of these ever needs to change what a book reads as, `wp-comic-2` would make the new reading a new edition, as `wp-pdf-text-2` did.

## Covers that aren't covers

The `cover_check` job looks at every cover once and says in `coverState` when the app should draw one instead. Nothing is ever written to a book or to the library, and the cover route keeps serving the library's own picture.

- **What it finds.** `none`: the library has no cover for the book. `replaced`: the picture is a page of printed text, an empty sheet, or one stock picture that at least three authors' books share. A field left out means the cover is fine or not checked yet.
- **It prefers to miss a bad cover.** An empty sheet has to be paper from edge to edge with nothing drawn on it, so a white cover with a pale title stays. Volumes of one series, editions by one author and covers made from a template may look alike. The rules are in `crates/content/src/cover.rs`, and `tests/fixtures/covers` holds pictures they must get right.
- **Where it runs.** The content helper decodes each picture and reads it at 192 × 288. A picture that can't be decoded counts as fine. A failed request is never taken for a missing cover: only the library saying the cover isn't there counts, and only once the same run has read another cover. A book without a cover is asked about again after a week.
- **The reader has the last word.** `PUT /me/books/{id}/cover` with `{"original": true}` keeps the library's cover for that reader on all their devices (`original`), and `false` undoes it. It is kept in `reader_original_cover`, which a backup and a rollback carry.
- **When a file changes.** Serving a cover compares it with the one checked. A different picture is checked again on the spot.

## Facts for the front pages

- **Filing.** `wordperch_core::names` splits a name of several people, folds accents and finds the surname with its particle. Authors, series and book matching all use it, so "Ruth K. Le Marsh" is filed the same way everywhere. Authors and series arrive in filing order and carry their `letter`, with `#` last. Lists sorted in SQL follow the same order, through the functions `filed`, `filed_title` and `filed_person` that every connection of the store gets ([filing.rs](../../../crates/store/src/filing.rs)). Another program that opens the database doesn't have them, so no table, index or trigger may use them. The app's own lists follow the same rules in [filing.dart](../../../apps/flutter/lib/domain/filing.dart).
- **Covers.** `covers=1` to `covers=3` on authors, series, search, collections and genres adds the book being read, the next one after it and then the rest in order. Without the parameter nothing extra is read.
- **Last opened.** `sort=opened` takes the newest of the place kept here, the edition last opened and the library's own progress. Books never opened follow, newest in the library first.
- **First published.** `work_first_published` has a row for each place that gives a year. The owner's wins, then the library's, then a source's. It never falls back to the edition's year. A series shows its years once every book the reader may open has one. The app shows only this year, and the edition's year as "This edition" in a book's details. The series fields `firstYear` and `lastYear` still carry years of editions. Nothing in the app shows or sorts by them.
- **An older highlight.** Home picks one a day and keeps the choice in `highlight_day`, so every device shows the same one. It takes only passages the reader has reached, in a book that isn't hidden. When a series is being read again, books after that place are left out.

## Background services

### The job queue

`crates/jobs` holds the queue's statements (`claim`, `report`, `finish`, `release`, `recover`, `submit`, `submit_unless_finished`), the owner's and readers' views (`GET /admin/jobs`, `GET /jobs`, a TV's `GET /display/jobs`) and the controls (`pause`, `resume`, `cancel`, `up`, `down`).

- **Kinds** (`kinds::Registered`): `backup` (one lane), `pdf_pages` (one lane), `cover_check` (one lane), `whole_covers` (one lane), `notebook_tidy` (one lane) and `catalog_sync` (eight lanes) while a library is served. A new kind goes in that table with its lanes, whether it pauses, and its advice. A catalogue sync or a cover check whose reader is no longer linked to the library when it ends, because the library was replaced or taken away, is cancelled instead of failing ([#338](https://github.com/StevenBuglione/wordperch/issues/338)).
- **A control changes only the row.** Pausing or cancelling a running job clears its run token; the run sees that at its next report and stops.
- **At start**, interrupted runs are put back up to their attempt limit. Finished jobs are deleted after a week and failures after a month, at start and hourly.
- **The minute sweep**: expired study jobs deleted, stopped runs failed or blocked, AI receipts still open after 15 minutes ended `unknown`, and ended receipts older than 30 days deleted.

### The server at a glance

`GET /admin/glance` (`crates/http/src/api/glance.rs`) answers everything the first page of a server shows: alerts and those put off, unread messages, people, open invitations, the asking admin's trusted devices, books, music folders, plugins, backups and the server's clock. Only an admin may ask. It names no reader and says nothing about what anyone reads. An open problem is an alert. The records behind `admin/diagnostics` are a history of the last 14 days and never count as open, so the answer leaves them out.

- **The next backup** is the first minute the nightly rule (`jobs::backup::due`) would start one, not a fixed hour. It rests after a try the way the rule does.
- **A missed night** is one that ended more than 20 hours after the last backup that worked. That can be a finished backup job whose files were deleted since, so deleting a backup never counts as missing a night. Finished jobs go after a week; without any trace left the answer is null.

### Backups

With [storage set up](backup-storage.md), the newest one is then encrypted and copied there.

A backup job or `backup create-with-originals` (`wordperch_store::snapshot`) writes:

- into `WORDPERCH_BACKUP_DIR` (else `backups` in the state folder), owner-only, with abandoned staging folders removed first;
- a new `wordperch-yyyyMMdd-HHmmss` folder in UTC, with `-nightly` or `-before-restore` for those, then `-2`, `-3` and so on when taken;
- SQLite's online backup, then each original the editions name (up to 512 MiB, checked by digest), hard-linked from an earlier backup when it is unchanged and copied when it can't be;
- the integrity and foreign-key checks, the schema version and the manifest (`tests/fixtures/store/backup-manifest-*.json`), then one rename into place and a verification.

Failures are `backup_write_failed`, `backup_check_failed` and `unexpected_error`. `backup restore` verifies the snapshot, stages a new folder, copies and checks the database and originals, refuses a snapshot newer than the build, clears sessions, devices, codes and grants, marks unfinished AI runs `unknown`, pauses metadata schedules, empties the job queue, runs the checks and moves the folder into place.

A restore from the app (`wordperch_store::replace`, `crates/http/src/api/backups.rs`) stages the same verified copy inside the state folder, carries over today's sessions, devices, trusted administration, displays, push devices and provider sign-ins, adds what was signed out or [forgotten from a book's chats](../intelligence/book-space.md) since, keeps keys revoked since the backup revoked (`replace/withdrawn.rs`), and records each step on disk. Each table's decision is in `crates/store/src/snapshot/reset.rs` and `snapshot/decisions.rs`, and a test fails for a table that has none. A restore's state on disk and the marker that refuses a second one change together, so a restore that says it failed can be tried again at once. The server then stops serving, drops its runtime and starts again in the same process (`crates/server/src/main.rs`). The next start swaps the files before it opens the database, and keeps the previous ones until the restored database has migrated and opened. If it can't, they go back. [Restore from the app](../WP-10-OPERATIONS.md#restore-from-the-app) describes what the owner sees.

### OPDS

Every route under `{base}/opds` (`crates/opds`, `api/opds.rs`): the root feed, `reading`, `recent`, `series`, `authors`, search with its OpenSearch document, covers and downloads. `tests/fixtures/opds/vectors.json` fixes the feeds' bytes.

- **Sign-in.** No `Authorization`, or exactly one `Basic` header with a reading-app password: at most 300 characters, login and password trimmed and lower-cased, the password's SHA-256 compared in constant time, `last_used_at` written at most once a minute. Any other `Authorization` is refused.
- **Cursors** are sealed with an `app` marker, so an app's cursor never opens a reader's screen. A cursor longer than 200 characters starts the shelf again.
- **Downloads** prepare the book as the reader's own screens do and send the kept original as `application/epub+zip`, noting the download against the password.

### Push

- **Routes** (`api/push.rs`): `GET /me/push/config`, `PUT` and `DELETE /me/push/devices/{id}`, `POST /me/push/devices/{id}/test`. At most 20 devices a reader.
- **The round** runs at start and every minute (`WORDPERCH_PUSH_ROUND_SECONDS`, 1 to 60, for tests) while a library is served. Each device is told what is new in the reader's Inbox, within quiet hours and the reader's choices. 404 or 410 ends a subscription; 20 failures in a row, 60 days unused or the end of its sign-in removes the device.
- **Web Push** (`wordperch-crypto::webpush`): RFC 8291 `aes128gcm` and RFC 8292 VAPID on *ring*. `tests/fixtures/crypto/webpush.json` holds messages encrypted with fixed keys. The VAPID pair is made once, in one transaction.
- **The address guard** (`wordperch-notify::guard`), shared with webhooks: the name is resolved once, every address is checked (never this machine, link-local or multicast; the home network only with `WORDPERCH_PUSH_ALLOW_PRIVATE` or `WORDPERCH_AUTOMATION_ALLOW_PRIVATE`), and the connection goes to exactly those addresses. Redirects are never followed.
- **The relay** (`wordperch relay`, `crates/server/src/relay.rs`, `wordperch_notify::apns`) wakes Apple devices. It reads only the `WORDPERCH_RELAY_*` settings and opens no database. `POST /v1/wake` takes `{"token","collapse"}` with the shared secret (at least 32 UTF-16 units) as a bearer token, and answers 202, 400, 410 or 502. APNs is reached over HTTP/2 with an ES256 provider token made again after 40 minutes. `WORDPERCH_RELAY_APNS_BASE` exists for tests and accepts only a loopback address.

### Automations

- **Routes** (`api/automations.rs`): list, add, change, delete, receipts, test and retry. At most 20 automations a reader. Webhook secrets and Readwise tokens are sealed with the installation key.
- **The round** runs every two seconds while a library is served: the next waiting event of each automation, oldest first, at most 20 a round. Retries back off from 30 seconds to six hours (a quarter more at random; `Retry-After` up to a day), give up after 10 tries, and keep 100 receipts.
- **Targets** (`wordperch-notify::targets`): a signed webhook (HMAC-SHA256 over `<timestamp>.<body>`, the address checked before every send by the guard above), Readwise's highlights API (`WORDPERCH_AUTOMATION_READWISE_URL` for tests), a Markdown file per book under `WORDPERCH_AUTOMATION_EXPORT_DIR`, and a plugin's hook ([Plugins](#plugins)).

## Intelligence

The storage and logic are in `crates/intelligence`, the pure rules in `wordperch_intelligence::rules`, the routes in `crates/http/src/api` (`ai.rs`, `ai_accounts.rs`, `ai_settings/`, `ask.rs`, `assistant.rs`, `study_ops/`, `voice/`, `mcp.rs`, `agents.rs`). The design is in [the Intelligence plan](../11-intelligence.md) and [its implementation record](../intelligence/implementation.md).

- **Without a model.** X-Ray, debriefs, recap scopes, notes search, the assistant's turns (edition choices, reading pace, lookups), Ask's built views (table, glossary, chart, notes, quiz) and the word lookup all answer from the book, within what the reader has read.
- **Kept for older apps.** No screen shows Ask's answers without a model or the scored quiz any more. They stay in the first release, in English only, because an older app may still ask for them. Remove them with the next change of the contract that may break older apps. `start_study_session` for outside agents still starts that quiz, so decide about it at the same time.
- **Tasks and conversations** (`tasks`, `threads`). Every model call is one AI task, or a step of the caller's. `GET /me/ai/tasks/events` is an NDJSON stream: the snapshot, then each change, with `{"type":"ping"}` after 25 quiet seconds; a reader who falls 256 lines behind loses the oldest. Stop cancels a task.
- **The gate** (`gate::run_task`, `gate::run_local`). At the moment a provider would send, it checks the reader's choice still holds, the book isn't private, the evidence, any comparison's confirmation, the request limits, free-model terms, consent and the spend bound, then writes the `ai_operation` receipt. The receipt is settled as the call ends: completed, cancelled, unknown, failed, refused or withdrawn.
- **Readers' accounts** (`providers`): Claude (the reader's plan), Codex (the operator's ChatGPT plan) and OpenRouter through OpenCode. Every program runs in a container through the agent runtime; nothing starts a host process. Credentials live only in the vault or the reader's volume and appear in no reply, log or container setting. The model menu (`GET /me/ai/models`) lists each account's models and OpenRouter's public list.
- **Study and Compare** (`study`). Recaps, explanations, quizzes and progress as NDJSON, tickets (at most 512, 64 a reader, two minutes each), and comparisons with a second model when `WORDPERCH_MODEL_COMPARISON` is set.
- **Talk** (`api/voice/`). The voice socket `/api/v2/me/voice/live`, described by `voiceLive` in the contract's `x-wordperch-websockets`. A ping every 15 seconds (closed `1011` after 30 without a pong), messages of at most 64 KiB, the passage fence at the reader's confirmed reach, and Codex's App Server as one Codex step in a container. Listening windows of 30 seconds, 180 idle and 900 at most.
- **MCP** (`crates/mcp`, [MCP](mcp.md)): `{base}/mcp` for a reader's agent tokens (`wpa_`). The spoiler fence quotes at most 2,000 characters a call and 12,000 a token, book and day.
- **The agent runtime** (`crates/agents`, [Agent runtime](agent-runtime.md)): a private rootless Podman service, the sandbox spec and its gate, readers' volumes, recipe images with smoke tests and rollback, daily updates, the egress proxy (a Go helper) and the run log.

### Retired features

These were removed rather than kept, from the contract, the Dart client and the server:

- **Local models** ([#271](https://github.com/StevenBuglione/wordperch/issues/271)): `localProviderStatus`, `createLocalStudyPrompt`, `queueStudyJob` and the provider kind `local_ollama`.
- **The voice-bookmark lab**: the five `POST /books/{id}/intelligence/bookmark/…` operations.
- **Presenting on a display**: the four `/displays/{id}/presentation` operations. TV Home's `presentation` field stays, always `null`, for TV builds that read it.

`adminIntelligence`, `listProviderGrants` and `changeProviderGrant` still answer, with no models or grants and a refusal to grant, because older Admin builds ask for them. Stored rows from these features are kept and read as "not configured". A retired route gets an empty 404. `tests/integration/test_frozen_clients.py` checks that no client revision calls a retired operation outside the handled case.

## Plugins

Plugins are WebAssembly components ([Plugins become WebAssembly components](#plugins-become-webassembly-components)). The host is `crates/plugins`; the routes are in `crates/http/src/api/plugins/`. Authors start from [Publishing a plugin](plugin-publishing.md).

- **The contract** (`plugins/wit`, `wordperch:plugin@2.0.0`). `plugin.wit` is the source of truth: the imports `log`, `clock`, `settings`, `storage`, `reader-storage`, `http` and `library`, and seven exports (`plugin`, `endpoints`, `views`, `hooks`, `metadata`, `assistants`, `schedules`). View trees, settings and bodies cross as JSON text. `library-provider.wit` and `provider.wit` are test-only worlds for the contract kits.
- **Packages** (`package::read`): at most 64 MiB, a component (not a core module), exactly one `wordperch-plugin` section of at most 64 KiB holding `plugin.json`, imports only from the plugin world, and all seven exports. Components compile when they load and are cached by digest.
- **The host** (`wordperch_plugins::Host`): the plugins folder (`WORDPERCH_PLUGINS_DIR`, else `plugins` in the state folder), approval of exactly the requested permissions, settings, upgrades, a 2-second watch (a file must be unchanged for 750 ms), and contributions checked as a whole when a plugin starts. A leftover `*.jar` is never opened: it is listed `FAILED` with "Built for the Java plugin system. Install its WebAssembly version.", unless a WebAssembly plugin took its id.
- **Instances and limits.** One instance per plugin and caller (the owner, each reader, or the plugin itself for schedules, lookups and hooks; a TV acts as its reader). At most 32 instances a plugin, stopped after 10 idle minutes. Each call has a deadline (30 seconds, 5 for a view, 15 for a lookup), 10^10 fuel and 16 MiB of memory (`WORDPERCH_PLUGIN_MEMORY_MB`, 1 to 256). A call that traps, times out or runs out of fuel drops its instance only.
- **Imports** check their grant when called; an ungranted one traps. `http` needs a `network:` grant: `https` only, no credentials, a granted host, 1 MiB out, 4 MiB in, `User-Agent: WordPerch-plugin/<id>`, no redirects. `library` (with `library:read`) finds a book only when the server confirmed the reader's access to it recently.
- **Signatures and registries** (`signing`, `registry`): plugins come from OCI registries, and the catalog and every package carry a cosign signature by a P-256 key the owner added ([decision record](plugin-registry.md)). Registries are read over `https`; a catalog is at most 1 MiB and 500 entries.
- **Routes.** Admin's plugins and registries; the upload (`application/wasm` or `application/octet-stream`; a JAR gets 422 `invalid_plugin`, another type 415 `expected_plugin_package`, more than 64 MiB 413); endpoints under `/plugins/{id}/api/{path…}`; views (`wordperch_plugins::view`, checked against `tests/fixtures/plugins/views.json`); metadata suggestions; reading assistants in `GET /providers`; and hooks as automation targets. Script keys get 401 or 403 on every plugin route.
- **`wordperch plugins install`** installs a package into a stopped server and approves exactly the listed permissions. A package already installed with the same digest and grants is left alone, so an owner's choice to turn it off stands. Without `--grant`, what the owner allowed before stays allowed. A package that asks for more than that leaves the working version in place and says to review the update under Plugins.
- **The SDK and kit.** `plugins/sdk/rust` (`wordperch-plugin`) and `plugins/sdk/library` (`wordperch-plugin-library`) with test hosts and contract tests, the `wordperch-plugin` command (`new`, `test`, `pack`, `check`, `catalog`), and `tools/plugin-kit` ([Plugin developer kit](plugin-kit.md)). Open Library ships in the [offline collection](plugin-collection.md). The samples are built by `nix build .#plugin-fixtures`. Both are recorded in `plugins/fixtures/SHA256SUMS`. Open Library caches an answer only after it parses.

## Decisions

### The contract comes from Rust, the Dart client from the contract

- **The source.** Rust wire types in `wordperch-contract` are the source of truth: `serde` for the wire and `wordperch-wire-derive` for their JSON Schema. The operation table in `wordperch_contract::operations` lists every route. `cargo xtask contract` writes `contracts/v2/setup.openapi.json` from them, and the file must match the generated output byte for byte.
- **Why our own derive, not utoipa.** utoipa adds formats and structure the contract doesn't have, such as `int64` on every integer. It also can't write some of the contract's shapes, such as `allOf` and the nullable-reference forms, without workarounds on each field. The WordPerch derive is about 400 lines. It reads serde's own attributes (`rename`, `rename_all`, `deny_unknown_fields`, `transparent`) and so describes exactly what serde sends. `#[wire(...)]` adds the constraints, and doc comments become descriptions.
- **The Dart client.** `cargo xtask dart` generates `apps/flutter/lib/data/api/` from the same document. It contains:
  - immutable models with strict `fromJson` and `toJson`;
  - the `Operation` table;
  - a typed call per operation;
  - NDJSON and WebSocket helpers;
  - the display (TV) route mapping, from `x-wordperch-display` annotations (`same` or the twin operation).

  The transport in `api.dart` stays hand-written, because headers, cookies and size limits are policy.
- **Why our own generator.** The common generators produce `build_runner`, freezed or dio code, which this Wasm-first app does not use, and they don't cover WordPerch's streams. `flutter_rust_bridge` is for Rust code running inside the app; the clients talk to the server over HTTP.
- **Where the checks run.** The contract and client checks run in the main gate (`tools/dev/rust-gate` and `tools/dev/flutter-review check`) and in the pre-push hook. GitHub Actions stays reserved for Release Please, as [AGENTS.md](../../../AGENTS.md) requires.

This answers [#98](https://github.com/StevenBuglione/wordperch/issues/98):
- client wire types are generated, not shared;
- realtime channels are described in the contract with `x-wordperch-*` extensions;
- rules both sides need are fixed by shared fixtures (`tests/fixtures`) checked in Dart and Rust.

### Storage keeps its format

- **Driver.** `rusqlite` with bundled SQLite in WAL mode: one writer connection on its own thread, and a pool of readers.
- **Migrations** (`wordperch_store::migrate`). The SQL files are in `crates/store/migrations` and never change once released. The server migrates at every start, before it listens:
  1. The state and assets folders must be writable, and the state may not be on a network file system.
  2. A POSIX record lock (`fcntl`) on `<state>/.schema.lock` keeps two processes apart.
  3. A leftover `.partial` copy is deleted. A copy from before an interrupted upgrade is put back. A database a newer build migrated is refused and left byte for byte, and so is one that was migrated past a number this build carries: a build that shipped 107 without 104 leaves a gap that is never filled in later. A number no build shipped isn't a gap. A restore makes the same check before it changes anything.
  4. If a migration is pending, the database is first copied to `wordperch.before-upgrade.sqlite3`.
  5. The history is validated: a failed, missing, renamed or changed migration is refused, and so is a non-empty database without a history.
  6. Each pending migration runs in a `BEGIN IMMEDIATE` transaction with its history row, except those whose `.sql.conf` sets `executeInTransaction=false`. Then the copy is deleted.
  7. The installation row is written if there is none.

  The history table is `flyway_schema_history`, the name existing databases already have, with its CRC32 checksums, an empty `installed_by` and `success` 1. `tests/fixtures/store/flyway-table.json` and `schema.json` fix its shape and the schema after every step.
- **Checking SQL.** `cargo xtask sql-check` prepares every SQL statement in the server crates against a fully migrated database. Statements built from run-time values are listed with a reason in `xtask/src/sql/allowed.rs`. A statement shared by one file may be a `static` that a `LazyLock` formats once; it is checked where it is written.
- **Search** uses SQLite FTS5. Search words are written as quoted prefix terms, so `OR`, `AND` and `NOT` are searched for, never read as syntax ([#272](https://github.com/StevenBuglione/wordperch/issues/272)).

### Encryption reads existing keys

`wordperch-crypto` reads the cleartext Tink keyset (AES-256-GCM) and the Tink ciphertext format: the `0x01` prefix, the 4-byte key ID, a 12-byte nonce, then the ciphertext and tag. It also unwraps the vault's per-reader data keys. Golden vectors in `tests/fixtures/crypto`, made with a throwaway key, fix the format. No test reads a real key.

### Book text never moves

- **Fixed output.** Extraction for EPUB, KEPUB, FB2 and comics gives the same output for the same file under the same `textVersion` (`wp-epub-text-1`, `wp-kepub-1`, `wp-fb2-1`, `wp-comic-1`), checked on the fixture corpus.
- **A new reading is a new edition.** When the reading of a format must change, it gets a new `textVersion`, as PDF did with `wp-pdf-text-2`, and the edition maps carry positions across.
- **Stored text.** Text already stored in `reading_resource` and `reading_block` is reused, so highlights, notes and positions keep their anchors.

### Plugins become WebAssembly components

Plugins are WebAssembly components rather than native libraries, so a plugin runs in a sandbox with its own limits and needs no rebuild per platform.

- **The host** is wasmtime with the component model: WIT contracts in `plugins/wit`, fuel and epoch limits, memory limits, and an instance per caller. This completes the direction of [#94](https://github.com/StevenBuglione/wordperch/issues/94).
- **What stayed.** Signed packages, permission approval and plugin views. The registry format stayed too, until OCI registries replaced it ([#307](https://github.com/StevenBuglione/wordperch/issues/307)).
- **What was rewritten.** Open Library, the samples and the test plugins are Rust components on the `wordperch-plugin` SDK.

### Native account bridges live in the Flutter hosts

The device-side desktop connector is retired ([#171](https://github.com/StevenBuglione/wordperch/issues/171)): server-side Codex with model choice ([#241](https://github.com/StevenBuglione/wordperch/issues/241)) covers ChatGPT plan explanations, and OpenRouter runs through OpenCode on the server. The native Android and iOS account bridges live in the Flutter hosts ([apps/flutter/ios](../../../apps/flutter/ios)).

### What stays as it is

- The Go helpers that run inside agent containers (egress proxy, launcher, relay, turn tools). Nix builds them (`.#wordperch-agent-helpers`) and they install beside the server.
- SQLite FTS5 for search.
- Podman's Docker-compatible socket protocol for agent containers, through `bollard` for attaching to a container's streams.

### Libraries

| Area | Choice |
| --- | --- |
| Runtime and HTTP | tokio, axum, tower-http, hyper |
| API description | `wordperch-wire-derive` (our own derive over serde), generated by `cargo xtask contract` |
| Storage | rusqlite (bundled) |
| Outbound HTTP | reqwest with rustls (OpenSSL is refused) |
| OpenID Connect | openidconnect |
| MCP | rmcp (types and the test client) |
| Containers | bollard |
| Plugins | wasmtime and wit-bindgen |
| Book formats | pdfium-render, flate2 (zlib-rs) under our own `ZipFile` reader, html5ever under jsoup's rules, roxmltree under Xerces's decoding, sevenz-rust2, unrar, image, quick-xml |
| Time zones | jiff (system database) |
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
| `wordperch-server` | The `wordperch` binary: command line, `WORDPERCH_*` configuration, wiring and the relay |
| `wordperch-contract` | Wire types and the generated OpenAPI document. No IO. |
| `wordperch-http` | axum routers, extractors, error mapping, rate limits, static reader files, streams |
| `wordperch-core` | Pure rules: anchors, coverage, edition maps, the spoiler fence, shelves, statistics, study, UTF-16 text, the JSON reader, time zones. No IO. |
| `wordperch-store` | SQLite pool, transactions, the migration runner, backups |
| `wordperch-signals` | What the server may record about itself, by type, and the ids that tie it together. No text without development mode. |
| `wordperch-telemetry` | The records' own file, its limits and the export to the owner's collector |
| `wordperch-address` | The server's secure address: the choice, the sealed Tailscale sign-in and the private sockets to the program that makes it |
| `wordperch-crypto` | Tink-format AEAD, vault keys, token verifiers, signatures, Web Push |
| `wordperch-content` | Book formats and fonts. Synchronous, no database. |
| `wordperch-content-helper` | The program that runs one format job (pdfium, UnRAR, music tags) outside the server, under resource limits |
| `wordperch-accounts`, `-library`, `-reading`, `-study`, `-intelligence`, `-jobs`, `-notify`, `-opds`, `-music`, `-backup-storage` | One area each, with its SQL |
| `wordperch-kavita`, `-library-protocol` | Upstream library adapters |
| `wordperch-agents` | Container engine, recipes, volumes, egress, agent harnesses |
| `wordperch-mcp`, `-plugins` | MCP server, the WebAssembly host |
| `wordperch-testkit`, `-conformance` | Test support and stand-ins; the black-box suite |
| `wordperch-wire-derive` | The JSON Schema derive for wire types |
| `workspace-hack`, `xtask` | One feature set per dependency; workspace tasks |

The [architecture tests](../../contributing/rust-architecture.md) in `crates/architecture` enforce these boundaries in the gate:
- axum only in the HTTP adapter and the binary;
- wasmtime only in the plugin host;
- bollard only in the agent runtime;
- pdfium-render, unrar and symphonia only in the content helper, which uses no IO crates and no workspace crate but `wordperch-content`;
- no IO in the pure crates;
- no process launcher in shipped code except the content helper's (`crates/architecture/tests/sources.rs`);
- the conformance suite reaches the server only over HTTP.

## Tests

- **Conformance** (`crates/conformance`, `tests/integration/conformance.py`). A black-box suite of scenarios against disposable installs from `serve.py`, with every reply judged against the contract. `tools/dev/rust-gate conformance` runs it against two builds (`--compare rust,rust --oidc`) and a fresh pair, and requires 0 differences: replies and database writes must not depend on timing.
- **Vectors.** `tests/fixtures` holds the expected output of the reading rules, book formats, fonts, OPDS feeds, crypto, assistant, study, intelligence streams, MCP, plugins and time zones. The Rust tests read them; `./tools/verify fixture-parity` runs them with the Dart client's.
- **Sealed.** nextest runs every test through `tools/dev/sealed-test`: a new home with its own XDG folders, `WORDPERCH_TEST=1`, and no provider keys or tokens. Agent programs, engines and providers are stand-ins from `wordperch-testkit` (a fake container engine, an MCP client, a plugin registry, APNs, Kavita and OpenRouter). No test reaches a real account.

## Builds

- **Development.** Builds use [forge](https://github.com/0xtlt/forge), then rustc's Cranelift backend, then LLVM, through `tools/dev/cargo`. Each step is taken only when the compiler crashes.
- **What ships.** Only stable Rust 1.100.1 with LLVM, through `nix build .#wordperch-server` (crane), and the gate checks exactly that toolchain. The package builds `wordperch` and `wordperch-content-helper` together, wraps `wordperch` with `TZDIR`, and links the agent helpers in at `libexec/wordperch/agent/<program>-linux-<arch>`.
- **Container image.** `nix build .#wordperch-image` builds a layered image (busybox, CA certificates, time zones, service account 10001, owner-only state folders); `deploy/Dockerfile` adds the Flutter web reader.

Details are in [Rust development](../../contributing/rust.md).
