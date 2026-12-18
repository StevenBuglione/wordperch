# State the Kotlin server keeps in memory

This is the cache audit of milestone M2 ([#262](https://github.com/StevenBuglione/wordperch/issues/262)) of the [Rust server](rust-server.md) rewrite ([#259](https://github.com/StevenBuglione/wordperch/issues/259)).

From M3, the Rust front door serves some routes itself and passes the rest to the unchanged Kotlin server, which runs as its child. Both processes share one SQLite database. Any state the Kotlin server keeps in memory, derived from the database or meant to stay consistent with it, can go stale once Rust writes the same rows. This record lists every such place, so the route groups can be moved around them.

**Scope.** The audit read `services/server/src/main/kotlin` and the modules the server uses: `shared/core`, `shared/intelligence`, `services/plugin-host`, `plugins/api`, `plugins/kavita` and `plugins/library-protocol`. Line numbers are as of commit `d758be19`.

**Paths.** Paths start below `services/server/src/main/kotlin/wordperch/server/`. A path that starts with `shared/`, `services/` or `plugins/api/` starts at the repository root.

## Severity

| Severity | Meaning |
| --- | --- |
| **breaks** | Another process writing the same rows gives wrong answers or weakens security. |
| **stale-ok** | Stale for a while, but it heals by itself or on a timer. |
| **memory-only** | Never persisted, so nothing to share. The Rust port must move the state together with every route that uses it. |

The groups are those of the milestones: **accounts** and sign-in (M4), **library** and reading (M5), book **formats** (M6), **background** services (M7), **intelligence** (M8) and **plugins** (M9).

## Findings

29 findings: 14 **breaks**, 7 **stale-ok**, 8 **memory-only**.

| # | Where | Holds | Tables | Filled and invalidated | If another process writes | Severity | Groups | Recommendation |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| S1 | `auth/IdentitySetup.kt:78-79, 94-105, 190`, `IdentityProvider.built`, `loaded` | The owner's identity provider: issuer, client ID and secret, role claim, admin and reader groups, and its `ProviderSessions` | `server_setting` (`oidc.*`), `server_secret` (`oidc.client_secret`) | Built on first use. Cleared only by `reload()`, after Kotlin's own save or removal. | Kotlin keeps signing readers in with the old provider. A removed provider still works. Changed admin groups still grant owner sessions. `passwordSignIn()` reads `oidc == null` from it, so password sign-in can stay wrongly on or off. | **breaks** (security) | Accounts | Move admin sign-in, provider sign-in and back-channel logout together. If any stays in Kotlin, hook `identity`. |
| S2 | `auth/OpenIdConnect.kt:169-170, 174-188, 367-380`, `discovered`, `keys` | The provider's discovery document and signing keys | None (the provider's) | One-hour timer. Keys are fetched again for an unknown key ID, at most once a minute. | Not from the database. Each process keeps its own copy. | stale-ok | Accounts | No action. |
| S3 | `auth/ProviderSessions.kt:36, 105-177`, `Main.kt:466-478`, `rounds` and the one-minute loop | The guarantee that a rotated refresh token is spent once | `oidc_sign_in`, `reader_session`, `admin_session`, `display_device`, `oidc_sign_in_display`, `reader_oidc_identity` | The lock is in memory. Rows are read each round. | Two processes checking one sign-in spend its refresh token twice. The provider refuses the second, and the sign-in ends: the reader, the owner session and paired TVs are signed out. | **breaks** (security, availability) | Accounts | Exactly one process runs `round()`. Stop Kotlin's loop in the build that starts Rust's. |
| S4 | `Main.kt:489-509`, `http/HttpSupport.kt:70-74`, `mcp/Mcp.kt:245`, `opds/Opds.kt:166`, Ktor `RateLimit` | One installation-wide bucket per name: `reader-sign-in` 15 a minute, `oidc-sign-in` 60, `display-pairing` 180, `agents` 300 (`/mcp`), `reading-apps` 600 (`/opds`) | None | In memory, refilled every minute | Never persisted. If one bucket's routes are served by both processes, the limit becomes the sum of two buckets. `display-pairing` covers pairing (M4) and study operation polling (M8), so it split at M4; since M8 slice 7b the front door spends its `pairing` bucket for that polling too, and the two are one again. | memory-only (security) | Accounts, intelligence, background | Move each bucket with all its routes. Rust keeps the names, sizes and one shared key. Accept the `display-pairing` split, or give study operations their own bucket first. |
| S5 | `library/LibrarySetup.kt:36-42, 79-88, 166, 253-276`, `library/LibraryMembers.kt:31-37`, `library/Library.kt:124-142`, `LibrarySetup.active`, `Library.members`, `LibraryIds` | The libraries served: the first library's connection, origin and key; the others in order with the owner's links; their ID keys | `library_connection`, `library_active_source`, `library_member` | Read at start. Rebuilt only after Kotlin's own setup and library changes. | Kotlin keeps serving a removed or disabled library through the owner's link, in the old order. After a source replacement, Kotlin stays on the old connection, and every reader request fails, because `stillCurrent` joins `library_active_source` (`library/Library.kt:5084`). | **breaks** (access, availability) | Library | Keep library setup and library admin in one process. Kotlin still serves M6 to M8 through this object after M5, so Rust calls hook `library` after each change. |
| S6 | `library/Catalog.kt:726-737, 1018`, `snapshot`, `indexed`, `Catalog.version`; `library/Library.kt:2146, 2205-2213, 2285-2300`, `curatedRows`, `homeBookSets` | Every catalogue book (title, series, writers, tags, age rating), its indexes, and each reader's Home rows | `catalog_book`, `catalog_series`, `catalog_writer` | Rebuilt when the in-process counter `Catalog.version` changes. Only Kotlin's own catalogue writes and the works split (`admin/AdminRoutes.kt:210`) raise it. | After a Rust sync or works split, Kotlin's Home (reader and TV) shows the old books until Kotlin next writes the catalogue. A book whose age rating rose can still show to a reader with an age limit. | **breaks** (wrong answers, age limit) | Library | Move catalogue writes and Home in the same build. If Home stays in Kotlin, Rust calls hook `catalog` after each catalogue write. |
| S7 | `library/Catalog.kt:81-152, 219-222`, `running`, `syncing`, `pending`, `wanting`, `formatChecked`; `library/Library.kt:5051-5060` | Which reader's sync is running; a queued sync's Kavita key and libraries | `catalog_sync`, `catalog_series`, `catalog_book`, `catalog_writer`, `server_job` | In memory. Every signed-in request through `withUpstream` calls `refresh`, so any Kotlin route can start a sync. | A sync deletes the series it didn't see. Two syncs of one reader and library, one per process, can delete each other's series. | **breaks** (lost catalogue rows) | Library | Exactly one process syncs. Add a Kotlin switch that stops `refresh` from syncing, and turn it off when Rust starts syncing. |
| S8 | `library/Library.kt:262-267, 5520-5545, 5606-5608, 5633-5634`, `memberSections`, `memberAges`, `relinked` | Other libraries' sections and the age limit of a reader's own account there | `library_member_account` and the vault decide when they apply; the values come from the libraries | 60-second timer. Cleared by Kotlin's own link and unlink. | An unlink applies at once, because the links are read per request. A new link's sections and age limit wait up to 60 seconds. Its first sync may wait up to 15 minutes instead of starting at once. | stale-ok | Library | Move the member account routes with the library group. No hook. |
| S9 | `library/Library.kt:381, 407-418`, `accessWritten` | When each reader's offline access to a book was last confirmed | `offline_access` | Written at most every 10 minutes per reader and book | If Rust revokes offline access, Kotlin doesn't confirm it again for up to 10 minutes. | stale-ok | Library | No action. |
| S10 | `library/Library.kt:270-273, 2626`, `sharedBoot`; `reading/ReadingEvidence.kt:26, 33, 105-117`; `reading/SharedReading.kt:33-40, 123-135`; `library/VoiceBookmarks.kt:14, 42-47` | A random ID for this process. A lease row with another ID counts as left by a dead process. | `shared_reading.boot`, `reading_evidence_writer.server_epoch`, `voice_bookmark_turn.boot` | A new ID at each start | Each process treats the other's live leases as dead. Shared reading resets its playing state whenever the other process serves a request. Two writers of reading evidence can run at once. Voice bookmark turns are deleted. | **breaks** (reading positions) | Library, intelligence | The front door makes one boot ID per start and passes it to the Kotlin child. Move the web and TV shared reading routes together. |
| S11 | `library/Library.kt:1578-1598, 2027-2041, 4319-4375`, `originalTickets`, `highlightTickets`, `exportTickets` | One-use download links, five minutes each | None | In memory | Never persisted. A link issued by one process can't be redeemed by the other. | memory-only | Library, accounts, formats | Move each pair together: `POST /api/v2/editions/{edition}/content-link` with `GET …/content`, `POST /api/v2/highlights/export-link` with `GET …/export`, `POST /api/v2/me/export-link` with `GET /api/v2/me/export`. |
| S12 | `library/Library.kt:1326-1377, 1515, 1777`, `verifiedCopies`, `copyChecks` | Per book: its edition, file digest, catalogue revision and text version, reused for up to an hour | `reading_edition`, `catalog_series` (revision) | Set by Kotlin's own prepare. Dropped after an hour, when the revision changes, or when the file is gone. | If Rust prepares a new edition, such as one with a new text version, Kotlin's prepare keeps answering with the old one for up to an hour. | stale-ok | Formats | Move prepare with the book formats group. |
| S13 | `library/Library.kt:374-379, 506-513, 535-555, 1416-1429`, `originalsLock`, `evicting`, `prefetching` | In-process locks that keep placing an original and evicting one apart | `offline_original`, `offline_access`, the originals folder | In memory | Eviction in one process can delete a file the other just placed. The next open says `edition_requires_prepare`, and preparing again restores it. | stale-ok | Formats | Move preparing, prefetching and eviction together. |
| S14 | `jobs/Jobs.kt:116-121, 134-152, 207-244, 425-436` | The registered job kinds and running jobs. At start, `recover()` puts back every `running` row and clears its run token. | `server_job` | `recover()` runs at each start. `kinds` and `active` live in memory. | A restarted Kotlin takes back jobs Rust is running, so they run twice, and Rust's reports stop counting. A cancel made in the other process only stops a run at its next progress report. Lanes are counted per process. | **breaks** (jobs run twice) | Background, library (`catalog_sync`), formats (`pdf_pages`) | Before any kind runs in Rust, record which process claimed each run (a Flyway migration), so `recover()` resets only its own. Register each kind in one process. |
| S15 | `Main.kt:404-416`, `library/Library.kt:4260-4306`, push round | Nothing: the loop claims nothing | `push_device` | Runs every minute | If both processes run it, every device gets each Inbox notification twice. | **breaks** (duplicates) | Background | Exactly one process runs it. Stop Kotlin's loop when Rust starts its own. |
| S16 | `Main.kt:374-386`, `automation/AutomationService.kt:158-187`, delivery round | Nothing: the round claims nothing | `automation`, `automation_delivery`, `automation_event` | Runs every 2 seconds | If both processes run it, webhooks and exports are delivered twice. | **breaks** (duplicates) | Background | Exactly one process runs it. Stop Kotlin's loop when Rust starts its own. |
| S17 | `library/HomeEditions.kt:97, 445-470`, `building` | The lock that keeps Home edition builds apart | `home_edition`, `home_featured`, `home_book_tags` | Runs 30 seconds after start, then every hour | Both processes call the model for the same edition. Saving overwrites, so the result stays consistent, but the work is done twice. | stale-ok | Background, library | Run it in one process. |
| S18 | `library/Library.kt:4189-4214`, `vapid` | The server's Web Push key pair | `server_setting` (`push.vapid.*`) | Read once, then kept. Made if missing, with two separate inserts. | The key never changes once stored. Two processes making it at the same moment could store one process's private key with the other's public key. | stale-ok | Background | Rust reads the key and never makes it until push moves. Make it in one transaction then. |
| S19 | `library/LibrarySetup.kt:59-77`, `Main.kt:308-313`, `admin/AdminRoutes.kt:251-265`, `providers/AccountRoutes.kt:287-300`, `LibrarySetup.accounts` | Readers' AI routes. Whether readers' OpenCode (OpenRouter) is offered is fixed when they are built. | `server_setting` (`ai.reader_opencode`) | Built at start. Rebuilt only after Kotlin's own `PUT /api/v2/admin/settings`. | If Rust turns readers' OpenCode off, Kotlin keeps offering and running it until it restarts. The Claude and Codex switches are read on every request and aren't affected. | **breaks** (owner's AI switch) | Intelligence | Hook `accounts`: since M8 slice 2 the front door answers `PUT /api/v2/admin/settings` and calls it after every change that names `readerOpenCode`. |
| S20 | `intelligence/AiTaskStore.kt:63-69`, `install/Installation.kt:71-73` | Nothing kept: on first use, every `queued` or `running` task is marked failed with `server_restarted` | `ai_task` | Runs once, lazily, the first time a request or job uses AI tasks | Kotlin's first AI use fails every task Rust is running, and Rust's start would fail Kotlin's. Home editions use AI tasks too, so this can happen before M8. | **breaks** (tasks reported failed) | Intelligence, background | Limit the sweep to tasks this process started (a boot ID column), or move it to the front door's start, before Kotlin starts. |
| S21 | `intelligence/AiTaskStore.kt:60-91, 118-231, 447`, `live`, `events`, `trails` | Each running task's work, for Stop; the event flow behind `GET /api/v2/me/ai/tasks/events`; reasoning and tool calls not yet taken by a thread | `ai_task` (written through) | In memory. Each update writes the whole row from the in-memory copy. | Never persisted. The stream only carries tasks this process runs. If the other process writes the same task row, the next update here overwrites it. | memory-only | Intelligence | Move every task producer and the stream in one build. |
| S22 | `intelligence/AiThreadStore.kt:96, 245`, `writing` | The answer being written in each thread, for Stop and for one answer at a time | `ai_thread`, `ai_message` | In memory | Never persisted. If both processes answer in one thread, it gets two answers at once. | memory-only | Intelligence | Move thread routes with the tasks. |
| S23 | `intelligence/StudyOperations.kt:19-110`, `entries`, a per-process key; `library/Library.kt:3434-3448`, `studyCache` | Short-lived study tickets (two minutes) sealed with a key made at start; up to 48 reusable study drafts | `ai_operation`, `ask_history`, `voice_bookmark_turn` and the study tables they guard | Cleared by `clearStudyMemory`, which `DELETE /api/v2/me/books/{id}`, `DELETE /api/v2/me/ask-history` and `DELETE /api/v2/me` call | Tickets are memory-only, so prepare, run, restore and operation routes must stay in one process. If Rust deletes a book's data or a profile, Kotlin keeps the tickets and drafts made from it. Work in progress can still finish, and a cached draft can be served again. | **breaks** (deleted data kept) | Intelligence, library, accounts | Move study operations together. Until M8, Rust calls hook `study` with the reader, and the book where there is one, whenever it runs one of those three deletes. |
| S24 | `providers/ReaderProviders.kt:81-83, 116-212, 277-307`, `flows`, `handoffs`, `running` | Readers' AI sign-ins under way, one-use QR references for a TV, and one task per reader per provider | None | In memory, with expiry times | Never persisted. A sign-in or QR reference started in one process can't be finished in the other. | memory-only (security) | Intelligence | Move all AI sign-in routes together. |
| S25 | `providers/DeviceCode.kt:147-153, 347`, `refreshing` and the one-minute refresh | One refresh at a time per reader, so a rotated refresh token is used once | The reader's vault | In memory | Two processes refreshing one reader's token use it twice. The provider refuses the second, and the reader must sign in again. Not used in production today; it applies once a device-code provider is listed. | **breaks** (sign-in lost) | Intelligence | Exactly one process refreshes. Move with intelligence. |
| S26 | `providers/CodexProvider.kt:101-121`, `listed`, `steps`; `shared/intelligence/src/main/kotlin/wordperch/intelligence/claude/Claude.kt:340, 376`, `locks` | The models Codex listed for each reader; one Codex step at a time per reader; one writer of a reader's Claude volume | None (container volumes) | In memory | Never persisted. If both processes run agents, two steps can use one reader's volume at once. | memory-only | Intelligence | Move the agent providers together. |
| S27 | `mcp/TurnTokens.kt:72-113`, `mcp/Mcp.kt:287`, `grants` | Bearer tokens for one chat turn's tools; revoking them | None | In memory by design: a restart revokes them all | Never persisted. `/mcp` refuses a token minted by the other process. Not minted in production today; it applies once #215 connects chat turns. | memory-only (security) | Intelligence | Move `/mcp` and the chat engine together, with the `agents` bucket. |
| S28 | `providers/AgentClaude.kt:40-47`, `AgentRuns`; `shared/intelligence/src/main/kotlin/wordperch/intelligence/sandbox/ImageUpdates.kt:42-44`; `shared/intelligence/src/main/kotlin/wordperch/intelligence/sandbox/EgressSupervisor.kt:70-72` | Each agent program's last runs, image update results and egress proxies | None (the image ledger file and the container engine) | In memory | Never persisted. Admin's agent status only shows this process's runs. The image ledger file is read, changed and written under an in-process lock only. | memory-only | Intelligence | Move the agent runtime as a whole. `AgentRuntime.sweep()` (`shared/intelligence/src/main/kotlin/wordperch/intelligence/sandbox/AgentRuntime.kt:313`) removes every WordPerch container; nothing calls it today, and no process may call it while the other runs agents. |
| S29 | `services/plugin-host/src/main/kotlin/wordperch/plugin/host/PluginHost.kt:69-79, 114-139`, `loaded`, `known`, `failures`; `plugins/PluginProviders.kt:115-133`, `PluginProviderSource.current` | The running plugins, their granted permissions, and the reading providers they add | `plugin_installation` | Reconciled at start, when the plugins folder changes, and after Kotlin's own admin calls | If Rust disables a plugin or changes its permissions, Kotlin keeps it running with the old grants. | **breaks** (security) | Plugins | Keep `/api/v2/admin/plugins` in Kotlin until M9. M9 moves the host, its admin routes and the providers together. |

## By route group

### Accounts and sign-in (M4)

**Move together:**
- `POST /api/v2/auth/kavita` with the `reader-sign-in` bucket;
- provider sign-in, its callback and back-channel logout, with the `oidc-sign-in` bucket;
- the owner's sign-in settings, `/api/v2/admin/sign-in*` (S1);
- the `ProviderSessions` round (S3): stop Kotlin's loop in the same build;
- display pairing, with its own `display-pairing` bucket (S4);
- `POST /api/v2/me/export-link` with `GET /api/v2/me/export` (S11).

**Hooks:**
- `identity` (S1), only if any admin sign-in route stays in Kotlin;
- `study` (S23), if `DELETE /api/v2/me` moves before M8.

Since M8 slice 2 the front door answers `PUT /api/v2/admin/settings` and calls hook `accounts` after a change that names `readerOpenCode` (S19).

Sessions, owner sessions, TVs, API keys, agent tokens, app passwords and permissions are read from the database on every request. They need nothing.

### Library and reading (M5)

**Move together:**
- catalogue syncs (S7), with a Kotlin switch that stops them;
- Home for readers and TVs, and the works split (S6);
- library setup and admin (S5);
- the member account routes (S8);
- shared reading for web and TV, and reading evidence (S10);
- `POST /api/v2/highlights/export-link` with `GET /api/v2/highlights/export` (S11).

**Hooks:**
- `library` (S5), always: Kotlin's `Library` keeps serving the later groups;
- `catalog` (S6), while any Kotlin route still reads the snapshot;
- `study` (S23), when `DELETE /api/v2/me/books/{id}` moves;
- the shared boot ID (S10).

Reading evidence and shared reading moved together in slice 8, once both servers shared the boot ID. Neither keeps anything else in memory: every lease, session and receipt is a row whose life is read from its boot and times, so a lease either server took holds for the other, and a Kotlin child's restart keeps it. Voice bookmark turns keep their boot check and stay with intelligence.

A phone's word on its TV, the TV's reports of what it shows and the phone's requests as its remote need nothing: the attachment, its lease and command receipts, the TV's last report and the waiting requests are rows (`display_reader_session`, `display_command_receipt`, `display_now`, `display_remote_command`), whose lapses are read from their times. None is tied to a boot, and shared reading ends an attachment by deleting its row, so these routes move on their own (slice 7e). An edition's stored text (manifest, blocks, publication metadata and a TV's section) is read from the rows preparing wrote and needs nothing either (slice 7b).

### Book formats (M6)

**Move together:**
- prepare and its reuse (S12);
- placing, prefetching and evicting originals (S13);
- the `pdf_pages` job kind (S14);
- `POST /api/v2/editions/{edition}/content-link` with `GET …/content` (S11).

They moved together in slice 6. Kotlin's `originals` switch sends every book it would prepare to the front door's `POST /internal/prepare`, so the verified copies (S12) and the originals' locks, prefetching and eviction (S13) live in the front door alone, and Kotlin never evicts. Its `pdf-pages-runs` switch leaves every `pdf_pages` job to the front door, which puts back only that kind's runs at start (S14). One-time content links stay in the process that issued them (S11). A ticket the front door doesn't know goes to Kotlin, which refuses it as before, so a link is never redeemed twice. The front door reads every format, comics included, so Kotlin never prepares a book while the switch is set.

### Background services (M7)

**Before anything else**, the job queue needs to record which process claimed each run (S14).

**Move together, each loop to exactly one process:**
- the push round (S15), with the VAPID key (S18);
- the automation round (S16);
- Home editions (S17);
- the `backup` job kind;
- OPDS with its `reading-apps` bucket (S4).

The study and metadata workers already claim rows with a fence and a lease, and the expiry sweep is safe to run twice. They need nothing.

The push round and the VAPID key moved in slice 4 (#267). The front door sets Kotlin's `push` switch whenever it answers its own routes, so only one process runs the round (S15); `tests/integration/notify_frozen.py` checks the front door sends each item once with the Kotlin child stopped. Rust makes a missing VAPID key's two halves in one transaction and reuses a pair Kotlin stored (S18).

The automation round moved in slice 5 (#267), except plugin hooks. Kotlin's `automation-sends` switch, set by the front door whenever it answers its own routes, makes Kotlin's round take only deliveries to plugin hooks, and the front door's round only the others, so each automation's queue is sent by exactly one process (S16). Both prune finished deliveries, which is the same delete.

The `backup` kind moved in slice 2 (#267). Kotlin's `backup-runs` switch leaves every `backup` job to the front door. Controls stay row changes, so a run stops at its next report.

The whole queue moved in M10 slice 4 (#270). The front door sets Kotlin's `jobs` and `catalog-sync` switches, so only the front door puts back interrupted runs at start, of every kind, and only it prunes and runs jobs (S14). It also queues every catalogue sync, for every library (S7). What a job offers depends on the front door's own kind registry and its own rule for whether a library is served. Kotlin is no longer asked about either.
The database-only routes moved in M7's first slice (reading-app passwords, study notes and jobs, metadata batches, jobs, schedules, fields and bundles, curator and local-model grants) read and write rows only: Kotlin keeps none of them in memory, the OPDS sign-in reads each reading-app password from the database, and none of these routes is in a rate-limit bucket. Rust's copy of the expiry sweep (study and metadata halves) runs every minute beside Kotlin's; each step is a conditional update or delete, so running it in both processes changes nothing twice. They need no hook.

Every `/opds` route moved in slice 3 (#267), so the front door spends the `reading-apps` bucket (S4) for each of them, refused sign-ins and the redirect included. A feed Rust hands to Kotlin (an `Authorization` header that isn't `Basic`) also spends from Kotlin's bucket and carries Kotlin's count, so a household gets slightly more room, never less. Since M10 slice 4, a reader whose first catalogue sync hasn't finished, a `live.` cursor and a borrowed book are answered in Rust. OPDS keeps nothing else in memory: passwords, their last use and the download log are rows (`reading_app_password`, `reading_app_download`), and a book's original is prepared by the front door already (S12, S13). An OPDS cover never goes on the sign-in wall, in either server.

### Intelligence (M8)

**Move together in one build:**
- AI tasks, their stream and the startup sweep (S20, S21);
- threads (S22);
- study operations and drafts (S23);
- readers' AI sign-ins and routes (S19, S24, S25);
- agent providers and the agent runtime (S26, S28);
- `/mcp` with the `agents` bucket (S27);
- study operation polling with its bucket (S4).

The AI tasks that Home editions record (S20, S21) must follow whichever process runs them.

AI usage limits (`ai_operation`) are checked and recorded in one transaction. They need nothing.

The reader's no-model Intelligence (slice 1: X-Ray's index, debriefs, recap scopes, the notes search, the assistant's rule-based turns and clearing the ask history) reads and writes rows only: pending choices and kept replies are `assistant_turn` rows, the search index is `note_search_fts`. Only `DELETE /api/v2/me/ask-history` touches Kotlin's memory, so the front door calls hook `study` with the reader before it deletes (S23). Kotlin's own clearing also deletes the unfinished `ai_operation` rows of the tickets it drops; the front door can't know them, so a run Kotlin has in flight keeps its row until it settles.

Kotlin's `intelligence-runs` switch (slice 0, #268) covers S20, S21, S24, S26 and S28; the front door sets it from slice 9. Kotlin then starts no model or agent run, sign-in or voice session, builds no agent runtime and doesn't sweep AI tasks.

Settings and accounts without runs (slice 2: the owner's settings and usage, receipts with OpenRouter's lookup, a book's privacy, consents, agent tokens and the vault's AI slots) read and write rows only, but Kotlin builds readers' AI routes from `ai.reader_opencode` when it starts and after its own settings change (S19). After a Rust `PUT /api/v2/admin/settings` whose body names `readerOpenCode`, the front door calls hook `accounts` (three tries, ten seconds each), and Rust reads `ai.*` on every request. If Kotlin can't be reached, the settings are saved and answered anyway. With the Kotlin child stopped (`SIGSTOP`), that request waits out the hook (about 30 seconds) and every other slice 2 route answers at once; the hook's requests wait in Kotlin's socket, so when it resumes it rebuilds its routes. A Kotlin that restarts builds them from the settings. Only a hook lost while Kotlin keeps running leaves its routes stale, until the next change that names `readerOpenCode` or a restart. Consents, receipts, the vault and agent tokens are read from the database on every request by both processes; a key's last use is a row.

`/mcp` (slice 3) moved with the `agents` bucket (S4): the front door spends it for every request to the route, a request it hands to Kotlin included (`get_book`, `get_reading_position`, a body kotlinx reads its own way, another `Authorization`), and puts its own count on Kotlin's reply. Such a request also spends from Kotlin's bucket, which sees only those, so Kotlin never refuses before the front door would, except in a burst of more than 300 handed-on requests across two of its windows. Agent tokens, their last use and the passage allowance are rows (`api_key`, `agent_activity`), read and written in one transaction per call. Turn tokens (S27) have no other user: nothing in either server mints one (`TurnTokens.mint` has no caller), so the front door keeps its own empty store and refuses every `wpt_` token, as Kotlin does today. When chat turns arrive (#215), `/mcp` and the chat engine must mint and check in the same process.

AI tasks and conversations (slice 7a, S20–S22) keep live state in the process that runs them: the running tasks with their Stop signal, the event broadcast the stream reads, reasoning and tool-call trails, and the one answer being written per conversation. Rust's copy is used only with `WORDPERCH_RUST_INTELLIGENCE=on`. Rows are shared, so either process lists the other's tasks and conversations, but a task's live steps, streamed text and Stop reach only the stream and routes of the process running it. Since slice 7b the front door also answers a message, Ask, Word and X-Ray's person view while no reader can have an AI account (no provider listed, readers' OpenCode off), so with the setting on those answers, their tasks and their Stop are all Rust's; since part 2 they are Rust's where an account is possible too, each model call one task through Rust's gate, and only a local model sends them to Kotlin. X-Ray's offer is sealed with a key made at start, as Kotlin's `StudyOperations` key is, so an offer is taken up only by the process that made it; both X-Ray routes move together, so that holds. A conversation's one answer being written is in the memory of the process that took the message. The owner's background task list (`/admin/ai/tasks`) shows only the background tasks of the process answering it. The operator's dictionary is read once by each process. Ask history is rows (`ask_history`), written and pruned in the request's transaction. With it on, the front door sweeps `ai_task` before Kotlin starts and passes `ai-sweep` to Kotlin, so one process sweeps, before either runs a task. The model menu's settings, favourites, choices and recent models are rows (`ai_preference`, `ai_thread.choice`); OpenRouter's public list is a six-hour cache in each process.

Study (slice 7b, part 3, S23 and S4) keeps its tickets and drafts in the memory of the process that answers it. With `WORDPERCH_RUST_INTELLIGENCE` on (the default since S9) and no local model, prepare, run, restore, save, a ticket's state and cancel, `/study` and `/me/intelligence` are all the front door's, accounts and comparisons included. Tickets are sealed with the one key X-Ray's offers use, made at start, as Kotlin seals both with its `StudyOperations` key. A ticket never crosses processes: one prepared before the switch flips is unknown to the other process, which answers `intelligence_conflict`, and the reader prepares again. A ticket's state and cancel spend from the `pairing` bucket whatever the switch says, so the front door counts that polling with display pairing, as Kotlin's `display-pairing` bucket does. Sign-out ends the session's Rust tickets, and `DELETE /api/v2/me/ask-history` ends the reader's Rust tickets and drafts and their unfinished `ai_operation` rows before it calls hook `study` for Kotlin's. `DELETE /api/v2/me/books/{id}` and `DELETE /api/v2/me` are still Kotlin's. Under `intelligence-runs` they clear Kotlin's memory and then call the front door's `POST /internal/forget-study` on its loopback listener, with the internal secret, which ends that reader's Rust tickets and drafts for the book or for all books and deletes their unfinished `ai_operation` rows. A failed call fails the delete. With the switch off nothing of Study is Rust's, and Kotlin clears only its own memory, as before. The quiz record (`reader_study`), saved paragraphs (`reader_note`), settings (`ai_preference`), receipts and the Ask history are rows written in the request's transaction.

The OpenUI parser (`wordperch-openui`, slice 4) keeps nothing: `ReadingUi`'s catalogue and forms are constants in both servers, and each program is read on its own. It needs no hook.

The agent runtime (`wordperch-agents`, slice 5) is S28's other half, and stays dark until slice 9. With `WORDPERCH_RUST_INTELLIGENCE=on` the front door builds its own host beside the Kotlin child's: its run log, update results and proxies are its own and in memory (S28), so the owner's view shows only what Rust did. Both read the same engine, `agent-volume.key` and `agent-images.json`; Rust's update plans wait and only read images until slice 6, its proxies start only when a Rust run asks, and a rollback through Rust rewrites the ledger under its own lock, which Kotlin reads at its next use. Neither server sweeps containers. Slice 9 moves S28 whole: it sets `intelligence-runs` before the front door's host does anything, and only then may Rust's `AgentRuntime::sweep` run, once, before the Kotlin child starts.

Talk (slice 8) keeps its state per socket: the listening window, mute, the reply mode and the timers live only while the socket does, in the process that holds it, as in Kotlin (`VoiceRoutes.kt:156-161`). Its rows are shared: the `ai_operation` receipt is written in one transaction with the limits and settled at the end, and the Talk task is an `ai_task` row. A session's App Server is one Codex step, so it takes the reader's S26 lock in the process that runs it. With the switch on, a Rust session and a Kotlin Explain each hold their own process's lock, and Codex's compare-and-swap write-back keeps the vault right, but both can use the reader's volume at once until slice 9 moves runs. A session Rust opens again on Kotlin (a lent book) is Kotlin's whole, its task and receipt included.

Readers' AI accounts (slice 6) move S24 whole with `WORDPERCH_RUST_INTELLIGENCE=on`: every sign-in, handoff, progress and sign-out route is the front door's, so a sign-in or QR reference never crosses processes. The front door rebuilds readers' OpenCode entry when `ai.reader_opencode` changes (S19), as Kotlin's hook does. Since slice 7b part 2 Rust runs the accounts it answers for, Kotlin those it still answers, and each process holds its own S26 locks: a Rust sign-in or sign-out and a Kotlin Explain can use one reader's Claude volume at once. Codex writes a refreshed sign-in back by compare-and-swap on the vault row, which holds across processes. Device-code refresh (S25) isn't ported, because nothing constructs it. Keep the switch off with a household engine until slice 9 moves S26 and S28 together.

The cut-over (slice 9) moves S20, S21, S22, S24, S26 and S28 to the front door together (S25 isn't ported, since nothing constructs it, and `device-code` keeps Kotlin's off): `WORDPERCH_RUST_INTELLIGENCE` is on by default, and while it is on (with no local model) the Kotlin child gets `intelligence-runs`, `ai-sweep` and `device-code`. Kotlin then builds no agent runtime, starts no model call, sign-in, QR handoff or voice session, and sweeps nothing. Every task, its stream and Stop, every conversation's answer, every sign-in and every agent container is the front door's, each Codex step and Claude volume is locked in one process, and the owner's runtime view shows every run. Before the child starts, the front door sweeps `ai_task`, removes the containers the last start left (`AgentRuntime::sweep`) and only then starts its image updates and proxies, so no sweep can reach a run of either process. Study (S23) still waits: its tickets, HMAC key and `studyCache` stay Kotlin's until slice 7b's study part lands, and Kotlin answers them without a model under `intelligence-runs`. With `WORDPERCH_RUST_INTELLIGENCE=off` Kotlin holds all of it again, as before slice 9.

### Plugins (M9)

**Move together:** the plugin host, `/api/v2/admin/plugins`, plugin routes and plugin reading providers (S29). Plugin storage is read from the database on every call.

Kotlin's `plugins` switch (slice 0, #269) covers S29, the plugins' schedules and their hook deliveries. With it set, Kotlin builds no plugin host: it loads, watches and runs no plugin and touches no plugin file, serves no plugin route, lists no plugin assistant in its providers and delivers to no hook. Kotlin refuses to start with `plugins` but not `automations`, since its round would then mark every hook "The plugin isn't running." while the front door's host runs it. The front door sets both whenever it runs plugins, which it does by default since the cut-over (slice 10). The `plugins` scope of `POST /internal/invalidate` then does nothing.

The Rust host (slice 2, `wordperch_plugins::Host`) holds S29's twin: the files it read, the running plugins with the grants each started with, the failures by digest, compiled components by digest, and each plugin's instances per caller with their schedules. The rows stay on disk: `plugin_installation` (sorted `granted_json`, `settings_json` in saved order) and `plugin_storage` (a reader's own part under `reader/<id or owner>/`) are written as Kotlin's `SqlitePluginStateStore` writes them, and settings and storage are read on every call. It must never run beside Kotlin's host: two hosts would run the same plugin with different grants, tick its schedules twice and deliver its hooks twice. The front door builds it unless `WORDPERCH_RUST_PLUGINS=off` (on by default since the cut-over, slice 10), and then sets Kotlin's `plugins` and `automations` switches before the child starts. With `off`, or with `WORDPERCH_RUST_ROUTES=off`, Rust builds no host and Kotlin builds its JAR host again.

Hook deliveries (slice 7c) follow the host. With the setting on, the front door's round sends to hooks too and Kotlin runs no round (`automations`, beside `automation-sends`, D6), so each automation's queue is still sent by one process (S16). A reader's choice of a registry plugin (`plugin_reader_choice`) is read on every list and delivery. Nothing about hooks is kept in memory beyond the running set.

The registries (slice 3) keep no state in memory: `wordperch_plugins::registry::Registries` reads `plugin_registry`, `plugin_registry_key`, `plugin_registry_install` and `plugin_reader_choice` on every call and writes the same rows Kotlin does, `permissions_json` sorted the same way, so the two servers can't disagree about a registry, an origin or a reader's choice. Since slice 6 the plugin routes call it, with the setting on.

The plugin routes (slice 6) follow the host: with the setting on, the front door answers all of them and `GET /providers`, and Kotlin, under `plugins`, serves none, so no route reads one host while the other runs the plugin. They keep two things in memory. The host's own running set, as before. And the books a reader's plugins may read (`api::plugins::library::Books`): each (reader, book) the server confirmed in the last ten minutes, from a view's or a suggestion's book, so the `library` import, which can't ask Kavita, finds that book for that reader. It is a cache of access this process checked, lost on restart; after that a reader's plugins find only books confirmed for offline reading (`offline_access`) until the reader opens the view again. Registries, readers' choices and grants (`canUseProvider`) are read on every call.

The cut-over (slice 10) adds no state in memory. The plugin routes now check a script's key in `Authorization` and resolve a reader's key in the reader cookie themselves, since Kotlin serves none of them: `api_key` rows are read on every request, a key's last use is written at most once a minute and each `Authorization` refusal goes to `api_key_use`, as Kotlin's API-key check writes them. `wordperch plugins install`, which the Preview's release command runs, uses a host of its own only while the server is stopped, so it never runs beside the server's host.

`wordperch relay` (M10 slice S2c) shares nothing with the server: it is a process of its own that opens no database. It keeps its provider token and its one connection to APNs in memory, as Kotlin's relay did.

`wordperch agents check` (M10 slice S2d) keeps nothing either. As in Kotlin, it builds a host of its own for one run: its proxies use random keys and are removed at the end, and its image ledger is a temporary folder, deleted afterwards. It never reads or writes the server's `agent-images.json`. Like Kotlin's check, building an image prunes that program's other images on the engine, so it belongs before a release starts its server, as the household update runs it.

Scripts' API keys on every route (M10 slice S3a) add no state in memory. The front door checks a key in `Authorization` on every request it answers, before the route runs, as Kotlin's `enforceApiKeys` does on every request it gets: `api_key` is read in one write transaction per request, its `last_used_at` written at most once a minute, and every request a live key makes, a refusal included, goes to `api_key_use` beside the reply with the full path and the status it got (uses older than 90 days let go in the same write). A request a route still gives back to Kotlin isn't logged by the front door: Kotlin checks the key again, finds its last use fresh and logs it itself, so each request is logged once by whichever server answered it. A reader's key in the reader cookie is read as its reader from `api_key` and `library_reader` on every request, never touched or logged, as Kotlin's `keyGrant` does.

A book's page, its next issue, a TV's open and read-to-place (M10 slice S5c) keep nothing in memory. They read the catalogue, the reader's checkpoint, saved ranges, notes and loans from their rows, ask Kavita for the series' books and live progress, and write only what Kotlin's routes write: the prepared edition (through Rust's own prepare, no longer `/internal/prepare`) and the saved ranges of a count up to the reader's place, in one short transaction each.

Home (M10 slice S5a) moves S6's Home caches and S17's builder. The front door keeps Kotlin's three Home caches for one catalogue version: every catalogue book (`everyBook`), each set of libraries and age limit's books (`homeBookSets`, cleared past 32) and each reader's curated rows with what they were worked out from (`curatedRows`). Rust counts the version itself, at every catalogue write it makes (a sync's write, the works split, library changes), where Kotlin raised `Catalog.version` and Rust already sends hook `catalog` or `library`. It keeps the caches only while it runs the catalogue syncs; with `WORDPERCH_RUST_ROUTES=off` nothing is kept. The hourly edition build runs in the front door, starting over 30 seconds after a `library` change as Kotlin's reopened libraries do, and Kotlin gets `home-editions` off, so one process builds editions (S17). Without a model nothing is built twice in one process either: an edition is the rules' one, made inside a write transaction, so two Homes on the same day save the same rows. Kotlin's `building` lock is not needed. Kotlin's `Catalog.version` still covers the Home routes Rust passes to it (a search, a catalogue not ready, a TV with a presentation waiting).

The plugin SDK (slice 1) runs inside a plugin or in a plugin's own tests. It keeps nothing in the server, and its test host's state belongs to one test.

The test plugins' WebAssembly twins (slice 4) keep state where their JARs did: storage rows, and view-lab's counts in memory, here in each reader's instance rather than one map, so a count is lost when the host stops that instance as the JAR's were when it unloaded.

Open Library and the samples (slice 5) keep state only in `plugin_storage`, in Kotlin's rows. Open Library's cache is `search:<SHA-256 of the address>` → `{"at":…,"body":…}`, so the JAR and the component read each other's rows, and one plugin id means only one of them runs. The one difference is that a 200 answer that isn't JSON is no longer stored, and a stored one that doesn't parse is fetched again. Hello Assistant's rows are `reader/<id or owner>/…`, the keys Kotlin's sample wrote. Nothing is kept in memory between calls.

The catalogue search (M10 slice S5b) reads the catalogue's rows, the reader's states and their editions on every request and keeps nothing in memory, so it moved without a hook. A started book it reads through the library is prepared by the same `prepare` as every other route (M6).

## Checked, with no state to share

These read the database on every use: reader sessions, owner sessions, paired TVs and pairing codes, API keys, agent tokens, reading-app passwords, reader permissions, group permissions, sign-in emails, the owner claim's attempt count, pending provider sign-ins, server settings, plugin storage, AI usage limits, and the study and metadata job claims.

The SQLite connection pool keeps only connections returned outside a transaction, so none holds an old read snapshot.

**Write coordination.** Kotlin queues its own writes behind `Store.writer` (`install/Installation.kt:69`). Against Rust's writes, only `BEGIN IMMEDIATE` and the 5-second busy timeout apply. A Rust write that holds the lock longer makes a Kotlin request fail with `storage_unavailable`. Keep Rust's write transactions short.

## Process-local state not taken from the database

These need no hook, but the Rust port must know about them:

- **Book content.** Chapter markup, PDF layouts and EPUB formats (`library/Library.kt:1524, 1562, 1604`) are keyed by the file's digest, so they never go stale.
- **Upstream data.** Kavita writers have a 6-hour timer (`library/Library.kt:272`). OpenRouter's model list also has a 6-hour timer (`intelligence/OpenRouterModels.kt:33-34`).
- **The sign-in wall (N5-1).** `library/Showcase.kt` loaded `index.json` once per library, so two processes adding covers to the same folder could overwrite each other's slots. Resolved in M5 slice 9: `Showcase` reads the files on every call, and with `sign-in-wall` switched off Kotlin never writes them. The front door records every cover either process serves, the ones it passes to Kotlin included.
- **Small per-process values.**
  - Release information (`release/ReleaseRoutes.kt:21-31`);
  - model reviews (`providers/ModelReviews.kt:34`);
  - the APNs provider token (`push/Relay.kt:42`);
  - the local model gate (`providers/OllamaProvider.kt:82`);
  - per-socket voice state (`providers/VoiceRoutes.kt:156-161`, `plugins/api/src/main/kotlin/wordperch/plugin/api/Actions.kt:20-21`); Rust's `voice::session::Live` since M8 slice 8, likewise per socket.

## Recommended order and hooks

1. **M3: the plumbing first.** No cache depends on the routes M3 serves. The Kotlin server has three hooks M4 onwards need ([#263](https://github.com/StevenBuglione/wordperch/issues/263)). Each is off unless its variable is set, so a Kotlin server started on its own behaves as before, and a value that isn't valid stops it before it starts. The [server's README](../../../services/server/README.md#behind-the-rust-front-door) lists them.
   - **A shared boot ID, `WORDPERCH_BOOT_ID`** (S10). The front door makes one per start and passes it to the Kotlin child: 16 to 128 of `A-Z a-z 0-9 _ -`. Every lease owner takes it from `BootId.current` (`frontdoor/FrontDoor.kt`): the library's `sharedBoot`, which shared reading, its evidence writer and voice bookmark turns use, and the evidence writer's default. Without it, each start makes a random ID as before. S20 doesn't use it: the `ai-sweep` switch below covers it.
   - **An invalidate route, `POST /internal/invalidate`**, mounted only when `WORDPERCH_INTERNAL_SECRET` is set (32 to 512 visible ASCII characters). The front door makes the secret at each start and never passes `/internal/` through. The route sits outside `WORDPERCH_BASE_PATH` and `/api/v2`, so it isn't in the contract, and API keys, reader permissions and rate limits don't apply to it. The secret goes in the `X-WordPerch-Internal` header, compared in constant time. A request without it, with another one or with another method gets the same `404` as a path that doesn't exist. The body is `{"scopes": [...], "reader": "...", "book": "..."}`. Every scope is checked before any applies. The answer is `204`; `400` with `invalid_scope`, `invalid_request` or `reader_required`; or `500` with `invalidate_failed` when a scope failed, after the others applied, so the front door tries again. The scopes:
     - `identity`: `IdentityProvider.reload()`;
     - `library`: `LibrarySetup.rebuild()`, which opens every library again as the database lists them, the first one included;
     - `catalog`: raises `Catalog.version`;
     - `accounts`: `LibrarySetup.refreshAccounts()`;
     - `study`: `clearStudyMemory(reader, book)` on the library served; `reader` is required, and without `book` it clears all the reader's books;
     - `plugins`: `PluginHost.reconcile()`.
   - **Single-runner switches, `WORDPERCH_KOTLIN_OFF`**: a comma-separated list of the runners Kotlin leaves to the front door. An unknown name stops the server.
     - `provider-sessions`: the one-minute `ProviderSessions` round (S3);
     - `catalog-sync`: catalogue syncs. A reader's request starts none, and the job queue doesn't run the `catalog_sync` kind (S7). Set by the front door since M10 slice 4, which queues and runs every library's syncs;
     - `jobs`: the job queue's `recover()` at start, its pruning and its runs (S14). Set by the front door since M10 slice 4, which runs the whole queue;
     - `push`: the push round (S15);
     - `automations`: the automation delivery round (S16);
     - `home-editions`: the hourly Home edition build, and the build after the owner turns the model on. Home still saves the rules' edition for a day it lacks (S17). The front door runs the build and sets the switch whenever it answers its own routes (M10 slice S5a);
     - `ai-sweep`: the sweep that fails every queued or running AI task when Kotlin first opens them (S20);
     - `intelligence-runs`: every model and agent run, the agent runtime and the AI task sweep (S20, S21, S26, S28);
     - `device-code`: the one-minute device-code refresh sweep. A request Kotlin serves still refreshes a token that is due (S25);
     - `sign-in-wall`: recording opened covers on the sign-in wall. The front door records the covers both processes serve (N5-1);
     - `originals`: preparing books (S12, S13). Every `prepareForGrant` asks the front door's `POST /internal/prepare` at `WORDPERCH_FRONT_DOOR_URL`, a loopback listener of its own that needs the internal secret. Kotlin neither evicts nor prefetches. The switch refuses to start without the address and the secret;
     - `pdf-pages-runs`: drawing a PDF's pages ahead. The front door runs every `pdf_pages` job, and Kotlin queues none (S14).
     - `backup-runs`: running backups. The front door runs every `backup` job; Kotlin still queues, lists and controls them (S14).
     - `automation-sends`: automations' sends to webhooks, Readwise and Markdown folders. Kotlin's round sends only to plugin hooks until M9; the front door sends the rest (S16).
     - `plugins`: the plugin host, its routes, its assistants and its hook deliveries (S29). Needs `automations` too, or Kotlin refuses to start.

   `PRAGMA data_version` doesn't replace the hooks: it is per connection, and Kotlin's own pooled connections change it too.
2. **Turn a runner off in the same Preview build that starts it in Rust.** A loop must never run in both processes, even briefly.
3. **M4 has the highest security weight:** S1, S3 and the sign-in buckets. Move sign-in, provider sessions and the owner's sign-in settings in one build.
4. **M5 depends on S5, S6, S7 and S10.** Call hook `library` after every change. Move catalogue syncs and Home together, and use the shared boot ID.
5. **M7 starts with the job queue's claim record (S14),** then moves each loop.
6. **M8 moves Intelligence as one piece.** Until then, the three deletes call hook `study` (S23). `PUT /api/v2/admin/settings` moved in slice 2 with hook `accounts` (S19).
7. **M9 moves the plugin host whole (S29).**

**The top risks:**
- S3: refresh tokens spent twice sign people out;
- S1: a stale provider setup grants owner access;
- S29: a disabled plugin keeps running;
- S19: the owner's OpenCode switch is ignored;
- S14: jobs run twice;
- S6 and S7: a stale or damaged catalogue;
- S10: shared reading resets;
- S20: AI tasks reported failed;
- S23: deleted data kept in study memory.
