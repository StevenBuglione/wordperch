# WordPerch 2.0 implementation status

**December 12, 2026 · WordPerch 2.0 on `main`.** See the [Intelligence implementation record](intelligence/implementation.md) for local permissions, connector scope, preview checks and recovery. Personal provider paths remain disabled in shipped builds. A [separate Linux developer check](intelligence/provider-lab.md) verified one ChatGPT registration, model listing, synthetic explanation and session revocation. The [paired reader trial](intelligence/provider-lab.md#paired-reader-trial) passed with a simulated provider. [Codex live voice](intelligence/providers.md#live-voice-through-codex-app-server) remains experimental and disabled.

> The current [web build and checks](../contributing/README.md#wordperch-20) use Kotlin/Wasm exclusively. Earlier web stack and build results below are historical.

The work from `v2.0` and `codex/premium-reader` is now on `main`. GitHub Actions is disabled for the repository. Use the [local checks](../contributing/README.md#wordperch-20). Published device records use an example tailnet hostname to protect the private installation.

The historical records below start from application baseline `da09aca` and reviewed plan `37bcd50`. Earlier workflow results apply only to the commits they tested. Moving the code to `main` leaves the release gates open.

## Packets and release gates

| Packet | Depends on | State | Verified work and remaining acceptance |
| --- | --- | --- | --- |
| WP-00 Capture baseline | — | Verified locally | Fixture generator, fixed fingerprints/UTF-16 goldens, V1 compatibility test, [export inventory](V1_EXPORT_INVENTORY.md), checksummed wrapper and branch CI. Fresh Linux, Android and both iOS simulator builds recorded below. Hosted Linux and iOS passed. The first Android CI job rejected the JDK version syntax before build. The corrected version passed all three jobs in the next hosted run. |
| WP-01 Adoption | 00 | In progress | Stock Kavita auth, catalog ACL, denied downloads, fingerprints, raw progress round trip and native upstream subpath passed on amd64. Stock installation and overlapping account ID probes passed. JVM and generated browser anchor vectors passed. The SQLite scheduler recovered a claimed task after its process was killed. Online SQLite backup restored at the intended snapshot boundary. See the [adoption decision](WP-01-ADOPTION.md) for partial proof and open probes. |
| WP-02 Server and install | 00 and 01 image evidence | In progress | Kotlin/Ktor setup, SQLite migrations (v29), claim race and recovery passed in both disposable Compose modes. Managed Compose also passed two independent readers opening scoped EPUBs. On a separate clean Linux x86_64 host (`venus`), the Sigstore-verified `amd64` bundle installed cold to healthy in 10s with zero Git checkout and was claimed over live Tailscale Serve HTTPS (`https://wordperch.your-tailnet.ts.net:8443`) from an independent second tailnet client (`nixos`), surviving container restart. Live sidecar Tailscale enrollment remains open. [Evidence](WP-02-SERVER.md) |
| WP-03 Per-reader catalog | 01 and 02 | In progress | Reader sign-in and encrypted link, scoped listing/search and pagination, detail/cover authorization and denial, rotation and relink verified against stock Kavita. Owner setup verified against real Kavita. Reader sign-in rate limiting and owner-issued single-use reader invitations passed. Independent same-origin reused account ID was rejected. Scoped private CA trust and hostname mismatch denial passed. Owner-reviewed replacement allocates a new generation, verifies the Kavita installation ID, fences old sessions and preserves the archive. Verified against two stock installs and an existing database migration. A reader-issued recovery code restores an exact bookmark to a verified identical edition after replacement. Broader principal recovery, native sessions and remaining ACL tests remain open. Live removal of a library grant blocked old online handles. Browse-only capabilities and the matching Chromium shelf passed. [Evidence](WP-03-LIBRARY.md) |
| WP-04 Reading and offline | 01 KMP and 03 | In progress | Stock EPUB preparation, exact ranges and offsets, browser offline relaunch, authorized checkpoint replay, conflicts, recovery and expiry passed. Web and TV use a fenced writer lease for continuous playback, exact bookmarks and confirmed coverage. JVM, Chromium and Android TV tests verified handoff and stale-writer denial. The full 30-minute SQLite reading load test passed (10 readers, 3,600 checkpoints, 720 synthetic study jobs, midpoint online backup/restore, 10.66 ms p95 / 53.05 ms max on ext4, WAL truncated to 0 B). Broader spoiler consumers and physical devices remain open. [Evidence](WP-04-READING.md) |
| WP-05 Devices and TV | 03 and 04 | In progress | Apple TV+ cinema UI designed first in Pen (`docs/tv-redesign/pen/Wordperch-TV-v2.pen`) and transcribed cleanly to Astryx (`apps/web/tv-cinema.tsx`, `DisplayCinema.kt`, `DisplayCinemaTest.kt`, `astryx doctor --built apps/web`: 29 pass / 0 warn / 0 fail). Display QR onboarding (`apps/web/qr-svg.ts`, `?pair=<CODE>` deep-link with sign-in preservation and one-tap approval), Android TV Tailscale tailnet auto-discovery (`TailnetDiscovery.kt`, `TailnetOnboarding.kt`), strict release HTTPS (`DisplayWebTest.kt`, `:app:testReleaseUnitTest`, `:app:assembleRelease` in CI), one-use exchange, scoped cookie, reconnect, cross-reader denial and revocation verified with stock Kavita and Chromium. Physical Sony BRAVIA 4K VH2 (`BRAVIA_4K_VH2`, Android 12 / API 31, WebView `158.0.8127.92`) passed debug ADB-reverse E2E, factory-cleared zero-config Tailscale HTTPS auto-discovery, AND black-box **release-signed strict-HTTPS APK** (`BuildConfig.DEBUG=false`, zero pilot CA) verification against `https://wordperch.your-tailnet.ts.net:8443` (`zbarimg` framebuffer decode -> phone sign-in approval -> Apple TV+ Cinema Home). V2 iOS/Even G2 client adapter (`src/v2-client.ts`) and `npm run build:ios` passed; physical iPhone/G2 hardware qualification remains. [Pairing evidence](WP-05-DEVICES.md) |
| WP-06 Providers and jobs | 01 provider/DB and 03 | In progress | Digest-pinned local Ollama produced a cited question. The fixture exercised skipped chapters, reader grants, per-reader scheduling grants, DST gap/overlap handling, consent, cancellation, worker fencing and a one-time schedule after sign-out. Local inference passed in a loopback-only namespace. Pluggable `ReadingProvider` registry (`/api/v2/providers`) and narrow official `CodexCliProvider` adapter (`--ephemeral --sandbox read-only`, stdin-only, process-tree kill, workspace cleanup) passed deterministic harness tests alongside the local `codex-cli 0.166.0` structured-output probe, with T3 Code and ACP documented as deferred. Production remote credentials and release egress checks remain. [Provider evidence](WP-06-PROVIDERS.md) |
| WP-07 Metadata workflow | 04 and 06 | Verified locally | Verified EPUB publication metadata and JSON export passed with stock Kavita and Chromium. Schema V26 adds multi-book selection batches (`/api/v2/metadata/batches`, cancel/retry, source-change blocking, idempotency), recurring calendar schedules (`once`/`daily`/`weekly`, `ZoneId` DST gap skip/overlap fire-once, missed-run coalescing, ETag concurrency), spoiler-bounded enrichment overlays (`/api/v2/editions/{edition}/enrichments`, contiguous coverage enforcement, protected human edits, conflict checks, curator grants), portable `.wordperch.zip` export/dry-run/import with unbound review queue, Astryx web UI (`metadata-workflow.tsx`) and `./ops/verify enrichment`. Live multi-book enrichment E2E (`tests/integration/local_enrichment_batch.py`) passed against stock Kavita 0.9.1.4 and real pinned Ollama (`qwen2.5:3b@357c53fb...`), verifying partial-batch isolation, spoiler-bounded reveals on BOTH Web and TV (`/api/v2/display/books/{id}/detail`), cross-reader denial, and `.wordperch.zip` export/dry-run import. [Metadata evidence](WP-07-METADATA.md) |
| WP-08 Notes, voice and native | 04–06 and 07 for generated features | In progress | Private AI study notes preserve verified edition anchors and survive job expiry. Duplicate saves, competing-edit checks, revision restoration and Markdown export passed. Schema V28, `AssistantNotebookTest`, `DisplayCinemaTest`, and live HTTP verification (`local_enrichment_batch.py`) verified A1–A5 plus Astryx web UI (`apps/web/assistant-notebook.tsx` — reading assistant turns, clarification, spoiler-safe FTS5 notebook search, scoped TV presentation/save-draft/undo/dismiss) and TV Cinema presentation rendering (`apps/web/tv-cinema.tsx`). V2 client adapter (`src/v2-client.ts`) passed unit tests. Physical iPhone/G2/audio qualification (`A6`) remains. [Notebook evidence](WP-08-NOTEBOOK.md) |
| WP-09 Migration | Inventory at 00. Complete after 04, 07, 08 | Verified locally | Read-only ZIP inventory and dry run passed on both sparse and populated V1 snapshots. Reviewed bookmarks, structured notes with full revision history, Markdown-only vault notes (with duplicate-ID conflict quarantine), TV boards with SHA-256 verified blobs, dictation PCM recordings and per-origin device outboxes (`web.json`, `iphone.json`) apply idempotently via `legacy apply-*`. `wordperch legacy reconcile` accounts for 100% of inputs across all categories (`totalUnaccounted = 0`), and backup/restore retains every migrated record (`./ops/verify migration`). Live operator cutover rehearsal (`tests/integration/migration_cutover_rehearsal.py`) passed end-to-end against stock Kavita 0.9.1.4 and live WordPerch 2.0 (maintenance stop, cutover apply + reconcile, backup/restore into fresh state dir, live Web bookmark/note history readback and live TV Cinema Home readback showing migrated progress, 2 notes and 1 board with Bob denied). [Migration evidence](WP-09-MIGRATION.md) |
| WP-10 Operations | Packaging at 02. Complete after 06 and 09 | In progress | Matched SQLite and EPUB backups, corrupt backup denial, SQLite full-page-limit transaction recovery, schema 16-to-20 rollback and managed Kavita recovery passed. Native amd64 and arm64 bundles (commit `6ce09a9`, run `48203393912`) passed Sigstore attestation, SPDX verification and `./ops/verify release-matrix`. Cross-host restore passed both on an independent arm64 hosted runner and on a separate physical Linux host (`venus`, 1s restore + owner recovery). Opt-in release check (`ops/check-v2-update`) and verified updater with pre-upgrade backup and automatic rollback (`ops/apply-v2-update`, `test_update_apply.py`) passed. Stable release tag publication remains. [Operations evidence](WP-10-OPERATIONS.md) |
| WP-11 Qualification | 00–10 | In progress | Native amd64 and arm64 bundles (commit `6ce09a9`, run `48203393912`) passed exact-byte Sigstore attestation, tamper refusal, checkout-free reinstall and `./ops/verify release-matrix`. `./ops/verify` covers `fixture-parity`, `kavita-contract`, `household`, `enrichment`, `install`, `legacy-inventory`, `migration`, `upgrade-restore` and `release-matrix`. Physical iPhone/Even G2 hardware, 24-hour managed upstream observation and stable release tag publication remain open. [Evidence record](QUALIFICATION-2026-12-08.json) |

**Release completion is 0 of 8 verified gates.** G1 install, G2 permissions, G3 reading, G4 metadata, G5 clients, G6 migration, G7 privacy and G8 maintenance each still require an end-to-end v2 implementation and evidence. Baseline compile success grants no v2 device capability.

## December 11 (late): finishing the planned 2.0 work

Everything here was built and tested against the sample server (18791) and the emulators: phone 5554, tablet 5556, TV 5564. The reader's own server (18790), the frozen reading setup and the BRAVIA were not touched, and both TV services stayed active throughout.

**Release checks.**
- CI's Linux steps were run locally, one by one:
  - These passed: `npm-check`, `astryx-doctor`, `py-server`, `py-integration`, `gradle check` (lint, tokens and icons), `web-kmp`, `android-app` and `catalog`.
  - `BigInteger.TWO` was replaced in the push key check. It doesn't exist before Android API 33, so the check would have crashed on Android 8 to 12.
  - The icon generator now makes `accessibility`. Settings uses the generated `monitorSmartphone` and `circleQuestionMark` instead of hand-added copies.
  - The migration fixture was fixed.
  - `android-tv` fails locally only because the Nix Android SDK lacks build-tools 35. Hosted CI installs it.
- Bug fixes:
  - On a wide window, the web quote card no longer runs off the screen.
  - A web Settings address (`#/settings/accessibility`) opens that section and survives a reload.
  - Unpairing a TV from the phone makes the TV leave by itself. The phone's TV list now waits until a newly approved TV has collected its pairing before it lists it.
  - On the TV, Settings › Account says whose library it shows and how to switch.
  - The chapter debrief has TV routes and a TV layout: larger type, focus on Keep reading, and Back by the remote. The TV reader offers it at a chapter's end, as the phone does.
  - On the TV, Settings sections are reached with Right or Select, and the focused row's options are no longer clipped.
  - A book can keep a page look of its own on a device (theme, typeface, size, spacing, margins and justification) apart from the device's default (`ReaderLook`).
- The API contract was reformatted after the new entries. `ContractCoverageTest` still passes.

**Search (F-08).**
- Search lists People met so far in the reader's books. A test checks that someone first met past the reader's place stays out.
- Notes come from the server's own search, and the results end with "Ask about “…”".
- Choosing a person opens the reader's X-Ray on them.
- Voice search fills the field.

**X-Ray and Ask.**
- X-Ray's actions for a person wrap instead of scrolling sideways, so Save is always on screen.
- Ask drops answer lines that echo the prompt, or that end in a broken word found neither in the passages nor in common English (`AskTest`).

**Handoff (F-12).**
- A TV save carries the revision it read (`DisplayProgressSave.expectedRevision`). The server refuses a save that would overwrite a place read further on another device, and returns the current place instead (`DisplaySaveReply`, `saveTvPlace`).
- Every 30 seconds the TV checks the place (`GET /api/v2/display/editions/{edition}/progress`). When it is further on, the header offers "Further on another device: Chapter N. Select to go there, Back to stay." Back keeps the TV's own place and saves it.
- The book menu on the phone, tablet and web lists each TV that's on, as "Read on <TV>". It sends `open:<book>`. The server checks the reader may open that book (`display_not_on` → 409 when the TV is off), and the TV opens it even from Home. The phone then shows the Remote.
- `DisplayRemoteTest` covers both: a stale TV save is refused, and an open request reaches a TV that's on.
- **Verified:** the offer appeared within 38 s. Select went to Chapter 4. Back stayed, and the TV's own place (Chapter 4, saved by the TV) was kept. From the phone, Read on opened the book at Chapter 5 on a TV sitting on Home.

**Reader display controls (F-07).**
- The Display sheet scrolls and has device-wide controls, under "These apply in every book on this phone":
  - Brightness, with Dimmer and Brighter or "Match the device".
  - "When you turn the phone: The page turns too / It stays upright".
- Android sets the window's brightness and locks a phone, never a TV, to portrait while a book is open. iOS sets `UIScreen` brightness and gives the device's own value back.
- **Verified:** `dumpsys` showed a window brightness of 0.4, which persisted after reopening. With "It stays upright", the screen stayed 1080×2400 with the emulator turned.
- **Deviation:** iOS has no portrait lock yet.

**Typography and footnotes (F-11).**
- EPUB preparation marks an epigraph in either case:
  - its `epub:type` or class says so
  - a short blockquote comes before any prose (`MarkupTest`)
- Epigraphs are set centred in italics. The large first letter moves to the first paragraph after the epigraph.
- A note number opens a card in place, below or above the number. Tapping outside, Close or Back closes it and returns focus to the paragraph. Paragraphs with notes have "Open note N" accessibility actions.
- The TV loads each chapter's markup through new display routes (`/display/editions/{edition}/markup` and `/image`). It sets headings, epigraphs, italics, the large first letter, pictures and note numbers. A remote can't point at a number, so each note's words stand in small type under its paragraph.
- The sample book "A Map of Quiet Rooms" now has an original epigraph and one footnote in Chapter 1. The Lantern Keeper is unchanged, so the parity fixtures don't move.
- **Verified:**
  - On the phone, the card opened directly under the number, and after Close the paragraph holding the note had focus.
  - On the TV emulator, the chapter showed its heading, epigraph, first letter, note number and note text.
- **Deviation:** focus returns to the paragraph, not to the number inside it.

**Ask beside the book, and Refine (F-16).**
- Inside a book, Ask opens beside the page instead of over it:
  - Phone: a sheet over the lower page.
  - Tablet: docked on the left.
  - Web: docked on the right.
  - Wide screens can also float it in a card under the reader's header.
- Every form can shrink to a bar ("Ask about <book>", Open, Close). The conversation and the reader's place are kept while it moves between forms (`movableContentOf`). The chosen form is remembered.
- The kit's new `WpCompact` sets the pane as a phone would, in the screen's own colours and type.
- Each answer part has Refine, with chips (Top 5, Only Chapter N, Only people or places) and a "How should it change?" field. Its follow-up is answered by the server's refiners (`AskPartsTest`). A chapter that names no one in what's been read says "No one is named yet in the part of Chapter N you've read." rather than failing.
- The part's buttons wrap in narrow panes.
- **Verified:**
  - Phone: the sheet; an answer kept through Minimize and Open; Back closed the pane and left the book open.
  - Tablet: docked left; Float kept the answer.
  - Web (Chromium): docked right, Float and Minimize.

**Notebook.** On a phone, Note and Export sit under the title, which keeps the whole width. It had been cut to "Your Dune…".

**Parity.**
- The catalog's fake server now answers Search's own route and the TV's `/display/books`, and sends each book's reading status.
- The parity baseline (`design/kit/parity.json`) was updated after review of each changed screen. The changes are deliberate: Search with People, Notes and Ask; Settings with the same 12 sections on every device; extra reader controls; the Notebook header; and the loading, error and home layouts.
- The three Library screens keep their December 9 scores and still fail the check. Under the catalog harness the Library grid gets its first page and composes it (12 books, Ready), but the lazy grid draws no tiles before capture. The real Library shows its books on the phone, tablet, TV and web. This is a harness fault to fix, not a reason to lower the baseline.
- No pixel scores were recorded this run.

**Test runs:** server 141 passed, 0 failed; UI 26 passed, 0 failed; client 5 passed, 0 failed. The Android APK and the web distribution build. Kotlin/Native iOS targets don't build on Linux, so the iOS app was not compiled for these changes.

**Not yet verified:**
- TalkBack with the footnote card and sentence mode.
- The web footnote card in a browser.
- iOS on a simulator or device.
- Cast or AirPlay from the reader. It needs a new dependency (Google Cast SDK) and waits on the owner's decision.

## December 11: Chapter debrief, quote cards and accessibility (F-17, F-18, F-21)

**Chapter debrief (F-17).** `GET /api/v2/books/{id}/debrief?chapter=N` builds the end of a chapter from the reader's own scope (`AskScope`), the same text index X-Ray uses. It lists who and where was first met in that chapter, the passage where most of them are together, and up to two of the reader's own notes there. Nothing is written by a model. A chapter past the reader's confirmed reading has no debrief. `DebriefTest` covers both: a name planted past the reader's place never appears, and an unread chapter returns nothing. When the reader reads on from one chapter into the next, the phone, tablet and web reader offer "That was Chapter N." with Look back and Keep reading for 15 seconds, only when the debrief has something in it. The debrief screen has moment cards with Save (to the notebook), Ask and Read it, then Quiz me (Ask, spoiler-scoped) or Keep reading. Keep reading returns to the reader at the saved place rather than the passage it was first opened at.

**Quote cards (F-18).** Share on a highlight opens Share quote: a 4:5 card with the quote, title, author, chapter and a small WordPerch mark, in Cover (the cover's colour and thumbnail), Night or Paper. Share image draws the card on the device and hands a PNG to the share sheet, with the quote as text beside it. Share text sends the words alone. The existing check runs before the sheet opens: a passage past the reader's confirmed reading can't be shared. No image is stored on the server. On Android a read-only `QuotePictures` provider lends the one cached picture to the chosen app. The web shares the file where the browser can share files and downloads it otherwise. TV has no share sheet and shows no Share image.

**Accessibility (F-21).** Settings › Accessibility now has every row the spec lists: text size, bold text, reading font, line spacing, increase contrast, Reduce transparency (glass bars, menus and scrims drawn solid), Focus ring (Standard, or Bold: a thicker ring on every device, TV included), reduce motion, words at a time, Top speed for Focus (the pace pickers, the Focus pace pill and the TV remote's up and down stop there), Words follow the voice (off: Listen doesn't mark each word) and Screen reader detail (Full reads out the highlighted words, not just "Highlighted"). The Accessibility preview sentence is now original text.

**Verified** on the sample server (18791) with the phone emulator: reading from Chapter 1 into Chapter 2 offered the debrief; it listed Edda's first appearance and the reader's highlight; Save added the note; Keep reading went back to Chapter 2. Share quote rendered Cover, Night and Paper, and Share image reached Android's share sheet with the Paper card as its picture. Reduce transparency turned the tab bar solid. Server 133 tests and UI 19 tests pass.

**Not yet verified:** the web share and download path and the debrief offer on the web reader in a browser; the TV reader has no debrief offer yet; Bold focus ring and Full screen reader detail were not checked with TalkBack or a remote.

## December 11: Note history, conflicting edits and suggested changes (F-14)

**Built**
- **Revisions.** Migration V47. Every change to a highlight or note is a numbered revision, with the words, passage, chapter and what made it (made, edited, restored, merged, tag added, filed). The note's first state is kept the first time it changes. Sending the same words again makes no revision.
- **Edits from two devices.** An edit carries the revision it was made from. If another device changed the note since, the server refuses it (409 `note_changed`), and the reader shows the note as it is now beside the words typed on this device, with Use mine and Keep theirs. Both versions stay in the history.
- **Note history.** The History button is on a note in the Notebook, on the phone (expanded entry) and on the tablet (detail). It lists every version, newest first, with Restore this version. Restoring writes a new revision; the passage comes back too while the note is on the same edition. A note merged in after that version becomes its own note again.
- **Suggested changes.** "N suggested changes" on the Notebook opens a list attributed to WordPerch ("Nothing changes until you accept"). The suggestions are worked out from the reader's own notes, without AI:
  - **Merge**: two notes on the same passage, or on passages with nothing but spaces or punctuation between them. Shown as both notes before and the one note after.
  - **Add a tag**: a tag on two or more notes, for a note whose words or passage mention it without the tag.
  - **File under a chapter**: a note whose chapter isn't the one its passage is in, or that has none.
  
  Each has Accept and Skip; Accept all takes them together. The later note of a merge is kept whole with the merge revision, and a device that sends that note again gets the note it became. A skipped suggestion stays away until one of its notes changes, and one whose note changed since is reported as no longer applying.
- Routes: `GET /api/v2/notes/suggestions[?book=]`, `POST /api/v2/notes/suggestions/accept` (operation id and suggestion ids), `POST /api/v2/notes/suggestions/{id}/skip`, `GET /api/v2/notes/{id}/revisions`, `POST /api/v2/notes/{id}/restore`, and `PATCH /api/v2/notes/{id}` with `expectedRevision`.

**Verified**
- `NoteSuggestionsTest` (4 tests):
  - Edits become revisions and the same words make none. A stale revision is refused, and restore writes a new revision.
  - Merge, tag and file are found with the right before and after. Skip holds.
  - Accept all makes exactly one revision per note. Replaying the operation returns the first result and adds no revisions. The merged note's id resolves to the note it became, and restoring before the merge brings it back.
  - A suggestion whose note changed comes back as stale.
  
  Server: 130 tests pass. UI: 19 pass.
- On the sample server with the phone emulator, using 5 notes added to Chapter 3 and one note's chapter cleared:
  - The Notebook showed "4 suggested changes": the merge, the filing, and two tags. Skip on one tag held. Accept all 3 left each changed note at revision 2, and the merged note left the list.
  - In the history, Restore this version brought the merged note back.
  - After the note was changed through the API as another device would, saving an edit on the phone showed "This note changed on another device" with both versions. Use mine saved it as revision 3, and revision 2 stayed in the history.

**Deviations**
- Edits kept on a device while it was offline are sent later without a revision, so the last one to arrive wins; the earlier words stay in the note's history.
- The TV Notebook shows no suggestions or history (it is for reading notes with the remote).
- Keep theirs / Use mine / Keep both for vault files changed outside WordPerch is not built for reader notes: their Markdown is a one-way download, not a synced vault. Study notes have their own vault sync and conflict handling (WP-08).

**Export choices (F-14)**
- The Notebook's Export button and Settings, Choose what to export open one screen. It offers:
  - **Format**: everything in one ZIP; Markdown files (one per note, with `wordperch_id`, `wordperch_revision`, book, chapter, tags and dates in frontmatter, under `<folder>/<book>/`, plus a page per book linking them); or the WordPerch archive (`wordperch.json` alone).
  - **Folder**: the folder the Markdown files go in.
  - **What goes in**: notes, reading, Ask history.
  - **Books**: only the open book, or every book.

  The choices travel with the one-use export link (`POST /api/v2/me/export-link` with an optional `ExportOptions` body). Export everything still exports everything in one tap.
- Verified: `exportChoicesPickFormatFolderContentsAndBook`. One book without Ask holds exactly README, notes, reading and wordperch.json, with only that book. Markdown notes carry id, revision, chapter and tags in the chosen folder. JSON alone imports, and an unknown format is refused. 131 server tests pass.
- On the sample server, each choice was downloaded through the same link the apps use: the Markdown ZIP under `Vault Books/The Lantern Keeper/…`, `wordperch-the-lantern-keeper.json`, and a one-book ZIP without ask.json. The phone shows the screen.
- Not verified: on the emulator, Download can't hand the link to the browser. The app opens only `https` links, and the sample server is plain `http`. A `/` in the folder name becomes a space, so the Markdown is always one folder deep.

## December 11: Notes when a book's file is replaced (F-14, Edition changed)

**Built**
- Notes are kept per book, but their offsets belong to the edition they were made on. Before this, a note on a book whose file Kavita replaced would highlight whatever text now sat at its old offsets.
- **Carry-over.** Migration V46 adds `reader_note.placement`. Each time a book is prepared, the reader's notes on older editions move to the new one if their passage is in it word for word: the occurrence nearest the old place in the same section, or elsewhere only when it occurs once. Their chapter is worked out again. Every other note keeps its old place, is marked `review`, and highlights nothing. Nothing is moved on a guess.
- **Place your notes.** The reader opening such a book sees "This book's file changed, and N notes lost their place," with Review and Later. The review screen shows, for each note, the passage before and the closest spot in the new file side by side (stacked on a phone): the longest opening of the old passage, at least 24 characters, found in the new text, ending on a whole word. Use this spot, Pick another spot (the book opens there; press and hold the paragraph the note belongs to) and Leave it unplaced. Placing a note makes its quote the new passage and keeps the reader's words. Routes: `GET /api/v2/books/{id}/notes/review`, `POST /api/v2/notes/{id}/place`, `POST /api/v2/notes/{id}/leave`.

**Verified**
- `NoteCarryOverTest` (2 tests): an unchanged passage moves to its new offset, and a reworded one and a removed one wait. The reworded one gets a spot that starts at its opening and ends on a whole word; the removed one gets none. Use this spot keeps the reader's words; a note left unplaced stays left when the book is prepared again; another reader can't place or leave someone's note, and a spot outside the text is refused. Server: 125 tests pass.
- On the sample server, with two of the sample reader's notes put back on a pretend older edition: opening the book on the phone moved the unchanged one (its quote is the text at its new offset) and showed the banner for the other. Review showed both passages. Pick another spot opened the book at the suggestion, and a long press put the note on that paragraph ("Every note has its place").

**Deviations**
- No real Kavita file swap was run; the older edition was simulated in the sample database.
- Bookmarks and the saved place carry over by the 60 characters of old text that followed them, found word for word in the new file (`NoteCarryOverTest`, 3 tests in all; 126 server tests pass). The place moves only into an edition that has none yet, and keeps the device that saved it. A bookmark whose text is gone stays on its old edition. The confirmed reading range (what spoiler rules count as read) does not carry over: after a file is replaced, X-Ray's Count up to my place restores it. This part has unit tests only, no device run.
- The cut-off suggestion seen on the phone ("…a reason." Edd") was fixed on the server and covered by the test, but not re-checked on the phone.

## December 11: The phone as the TV's remote, exact handoff, and spoken notes on TV (F-12, F-13)

**Built**
- **What the TV shows, for the phone.** Migration V44 adds `display_now` (one row per TV: book, chapter, place, mode, playing) and `display_remote_command`. While a book is open the TV reports every 2 seconds (10 seconds on Home) with `PUT /api/v2/display/now`, and takes the phone's requests in the reply. `GET /api/v2/devices/{id}/now` gives the phone the TV's state and the passage on screen; `POST /api/v2/devices/{id}/commands` sends pause, play, next or previous. A request lapses after 30 seconds, comes once, and is refused (409 `display_not_reading`) when the TV is on Home or has gone quiet for 20 seconds. Unpairing the TV removes both.
- **Remote screen** (phone, tablet, web): the TV's name and what it is doing, the cover and chapter, "On the TV now" with the passage, Previous/Next page in Pages and Pause/Play in Focus and Listen, Ask about this, Save a note pinned to the TV's passage, and Read on this phone. Home shows "Reading on <TV>" with Remote while a TV reads; Settings, Devices has "Remote for <TV>" for each TV.
- **Focus on TV reads on into the next chapter**, as Listen does, instead of stopping at the chapter's end.
- **Exact handoff.** A saved place records which device saved it (`reading_checkpoint.saved_by`, shown as `savedBy`). The phone, tablet and web reader now keep and restore their place to the paragraph (Scroll) or the page's first line (Pages). Before, they saved only the start of a text block of up to 8,192 characters, so a place could come back pages early. While a book is open, the reader checks every 20 seconds whether another device has read past what is on screen, and offers "<TV> is further on, in Chapter N" with Go there and Stay here.
- **Spoken notes on TV.** Select, then Speak a note (Note when the TV has no speech input). The TV asks the system's speech prompt, shows the words under the paragraph the note is pinned to, and offers Save note, Say it again and Finish on my phone. The note's id is chosen when the panel opens, so a save retried after a lost reply is still one note. Finish on my phone keeps a draft (migration V45, `note_draft`) that shows in the phone's Inbox as "Finish your note from <TV>". It opens a Finish your note screen with the passage, the words and Save note, Read there and Let it go. Saving uses the draft's id, so it becomes that one note and the draft leaves the Inbox. Drafts are removed by "Delete my data" and by forgetting the book. Routes: `POST /api/v2/display/books/{id}/notes`, `POST /api/v2/display/books/{id}/note-drafts`, `GET /api/v2/note-drafts`, `DELETE /api/v2/note-drafts/{id}`.

**Verified** (sample server on port 18791, Android TV emulator 1080p, phone emulator; the reading TV and its server were not touched)
- Server: 123 tests pass, including `DisplayRemoteTest` (3) and `NoteDraftTest` (2: one draft however often it is sent, invisible to another reader, ended by saving its note, a late resend makes no new draft, let go and forget-a-book remove it). UI: 19 desktop tests pass; desktop, wasm and Android builds succeed.
- From the phone side, Next turned the TV's page (offset 0 to 550); Pause and Play reached the TV and came back as playing false and true, with the TV's Paused pill on screen. A note saved from the remote said "Saved to your notebook, at the TV's place."
- Focus kept playing from Chapter 5 into Chapter 6.
- Handoff in both layouts: the phone opened at the TV's paragraph, offered "<TV> is further on, in Chapter 6" only once the TV had read past what the phone showed, and Go there landed on that paragraph (Scroll) or page (Pages). Reopening did not move the place back.
- TV spoken note: words saved as a note pinned to the first paragraph of prose; Finish on my phone produced the Inbox item, the phone screen showed passage and words, and Save note made one note with the draft's id and cleared the draft. On the emulator's Google speech prompt, which hears nothing without a microphone, the panel offered Say it again and Finish on my phone.

**Deviations**
- The emulator has no microphone. The words for the saved-note runs came from a development-only stand-in (`--es wp.heard`, debug builds only) in place of the speech prompt. Spoken notes still need a run on the BRAVIA with its remote's microphone.
- No audio leaves the TV: the system recognizer turns speech into words on the device, so the server's pending-audio rules (`dictation_intake`) are not involved. The A3 receipt rules apply to the note and the draft through their stable ids.
- The TV's name is the device name the system reports ("sdk_google_atv64_x86_64" on the emulator); a real set shows its own name.
- The remote polls; there is no push channel from the server. Play on (AirPlay, Chromecast) and a web "Read on" menu are not built.
- Web: the Finish your note and Remote screens build for the browser (`#/finish-note/<id>`, `#/remote/<id>`) but were checked only on Android.

## December 11: Inbox replies that wait for a chapter, the TV Inbox panel, and finish events (F-06, F-05)

**Built**
- **Stored Inbox items.** Migration V43 adds `reader_inbox_item`: one per reader and source, with an optional book and spoiler chapter. The Inbox shows them next to the items it works out (new books, X-Ray guides, feedback states). They are removed by "Delete my data" and by forgetting a book.
- **The admin replies to feedback.** The Feedback page has a Reply box. For a report about a book, the admin can say how far into the book the answer talks about ("Up to chapter"). `POST /api/v2/admin/feedback/{id}/reply` keeps the reply on the feedback, shows "You replied, held until Chapter N" to the admin, and posts one Inbox item for that reader. A reply sent again replaces the earlier one.
- **The spoiler boundary.** Until the reader's confirmed reading reaches the chapter, the item says only "A reply waits for Chapter N" with a lock; nothing of the reply is sent to the app. Confirmed reading is what counts, never the saved place. When the place is past the chapter but WordPerch hasn't seen that reading, the item says so and points to Count up to my place in X-Ray. They follow the "Replies from your admin" notification setting, in the Inbox and as alerts.
- **The TV Inbox is a panel over the screen** under the bell, as designed, not a separate page. Select opens a book; Back closes it and the remote returns to the bell.
- **Finish events.** Marking a book finished appends a `reader_finish_event` (backfilled from existing finished marks). Unmarking, Start over and marking it again keep the earlier ones, so F-31 can count re-reads.
- **Tab in a note field** now moves to the next control instead of typing a tab, everywhere WpField has several lines.

**Verified**
- Server tests: 118 pass, including `aReplyAboutLaterChaptersWaitsUntilTheReaderGetsThere` (held, then the place-ahead hint, then opened) and `eachFinishIsKeptThroughUnmarkingAndStartingOver`.
- On the sample server (18791), web, headless Chromium: the admin sent a reply held until Chapter 4 through the Reply box. The reader's Inbox showed it locked with the place-ahead hint. After `read-to-place` it opened with the full text, and the Chapter 9 reply stayed locked. Screenshots `scratchpad/jobs/f2-reply.png`, `f4-inbox.png`.
- Android TV emulator (1080p, paired to the sample server): the bell opens the panel with the locked reply. Back closes it, and Select on the bell opens it again. Screenshot `scratchpad/jobs/tv-inbox.png`.

**Deviations**
- The TV panel shows the newest five, with "See all" opening the full Inbox. The design board shows four; five fit at 1080p without scrolling.
- Finish events are recorded but not shown yet; Your reading and Year in review are F-31, in the 2.1 tier.
- One headless run lost a few typed characters in the Reply box and the repeat run did not. It was not reproduced by hand.

## December 10 (night): export that can be put back, and import (F-21, chapter 07)

Built:

- **The export ZIP gains two files:**
  - `wordperch.json` is a versioned archive (`wordperch-reader-archive`, version 1) of notes, highlights, bookmarks, places, finished and up-next marks, and ratings. Each item carries its anchor: the book, the hash of the exact book file, the file inside the EPUB, and the start and end offsets. Notes also carry their tags.
  - `goodreads.csv` uses the columns Goodreads' importer reads. Finished books go on "read", a book with a place on "currently-reading", and up next on "to-read". Loved is 5 stars, liked 4, not for me 2.
- **`notes.md` gives each note's id and place** in a comment, so a note can be matched to its passage by hand.
- **Import:** Settings › Notes and export (and Your data) › "Import a WordPerch export" takes `wordperch.json` or the whole ZIP (`POST /api/v2/me/import`, up to 32 MB).
  - Nothing already on the server changes. A note with the same id, a bookmark at the same place, a place in a book already started, and a mark or rating already set are all left as they are.
  - When the book's file is the same one, every item lands exactly where it was.
  - When Kavita has a different file, a note is found again by its quoted words, first in the same chapter file and then anywhere in the book. A place keeps its chapter, from the chapter's start.
  - Notes that can't be found, and books this reader can't open here, are named in the summary rather than guessed at.
- **The web app can pick a file** (a new `Platform.pickFile`). Android and iOS say to import from the web app.
- **Longer Settings notices** stay up in proportion to their length.

Verified:

- **Server test:**
  - An export restored onto the same file lands every item once.
  - Restoring it again changes nothing.
  - Onto a file with a new preface, the note lands on the moved passage.
  - A book the reader can't open is named.
  - A malformed or foreign file is refused.
  - All 116 server tests pass.
- **Web, sample server (headless Chromium):**
  - The export ZIP held all six files, with four notes, one place and three marks in `wordperch.json`, and a Goodreads CSV with author names.
  - After a note was deleted, Import with the ZIP put it back.
  - The summary read "Put back 2 notes. 8 already here, left as they were."

Deviations:

- **Confirmed reading isn't imported.** It is evidence that the reader read the text here, and a file could claim anything. A reader moving servers uses "Count up to my place" instead.
- **Android and iOS have no file picker for import yet.** They point to the web app.
- **The Markdown vault (an Obsidian folder kept in sync) isn't built.** Export and import cover moving notes; live two-way file sync is still open from chapter 07.

## December 10 (night): notes that never get lost, @ people and # tags (F-13)

Built:

- **A note is never silently lost.** If the server can't be reached, the note, its new words or its removal is kept on the device and shown in the book at once. The reader is told "Saved on this device. It goes to your server once it's back." If the server turns a note down, the reader is told and the sheet stays open. Before this, a failed save did nothing.
- **The device's queue** keeps waiting notes across restarts and sends them in order once the server answers: at sign-in, at app start and every 30 seconds while a book is open. A note made and removed while offline is never sent. If the server refuses one, the reader is told.
- **A note is kept once even if sent twice.** The device picks each note's id, and the server treats a repeat of the same id as the same note.
- **The Notebook** says how many notes are waiting on this device, and counts notes in its header line.
- **`@` and `#` while writing a note.** `@` offers the people the reader has met, from X-Ray, which reaches only as far as what was read, so nobody from further on is offered. `#` offers the tags already used in the book. The Notebook gets a chip per tag to filter by.
- **Web fix:** in the browser, a dropped connection is thrown as a Kotlin `Error`, which every `catch (Exception)` in the shared screens missed. One such miss crashed the reader's effects. All of them now catch any failure.

Verified:

- **Tests:** server, a repeated id keeps one note and another reader's id is refused. UI, the queue's order, merging, survival across a restart, dropping a refused note, the `@`/`#` rules and tag parsing.
- **Web, sample server (headless Chromium):** typing "Waiting for @Ed" offered "@Edda". The browser went offline, then "Save note" kept the note on the device. 15 seconds after it reconnected, the server had "Waiting for @Edda at the quay #harbour" and the device queue was empty. The Notebook showed a "#harbour 1" chip that filtered to that note.

Deviations:

- **Not built from F-13:**
  - the web formatting bar;
  - the tablet's Pencil and Voice modes;
  - full-screen compose on the phone (the note sheet is a bottom sheet);
  - quick capture by holding the mic;
  - TV spoken notes.
- **Tags live in the note's text** as `#word` rather than in their own field, so export and other devices see them as written.

## December 10 (night): only what was read unlocks spoilers, and the admin's jobs

Built:

- **Spoiler scope follows reading, not the saved place (F-07, shared rule 1, chapter 02).**
  - Ask, X-Ray, Define, "In this book so far", recaps and Who's who now reach only as far as text the reader read without a gap from the start of the book.
  - Before this, they followed the furthest saved place in WordPerch or Kavita. A jump from Contents or the scrubber, followed by a little scrolling, widened them.
  - Every reader reports what is on screen: phone, tablet and web in scroll and Pages modes, and the TV. The server's existing reading-evidence protocol accepts it only as fast as anyone reads, so a scrub or a flick through pages counts for nothing.
  - The reports are sent before and after each save of the place, so normal reading keeps pace.
  - A paired TV reports through new `/api/v2/display/editions/{e}/read-ranges` routes. Its own session stands for the reader's.
- **Catch-up for readers already mid-book.** Someone who read the start in Kavita, WordPerch 1 or before 2.0 sees "X-Ray covers what you've read in WordPerch" in X-Ray, on phone, web and TV. "Count up to my place" counts everything before their own saved place as read, and nothing past it (`POST /api/v2/books/{id}/read-to-place`).
- **Search in the book** searches only what was read. Offline, it searches up to the reader's place.
- **Share a quote** works only for a passage the reader has read (F-18 acceptance).
- **Start over** keeps what the reader has read, so X-Ray and answers still cover it (F-05 acceptance). It used to delete it.
- **The admin's AI and X-Ray page:**
  - A Jobs table across every reader shows the book, who asked, progress, when it started, and Cancel or Retry (`/api/v2/admin/metadata/jobs`).
  - "Prepare books" picks books across every page of the library and runs their recaps now, every night or every week.
  - "Your schedules" can be paused or deleted.
  - A reader's own batches are listed at `GET /api/v2/metadata/batches`.

Verified:

- **Server tests:**
  - A seek grants nothing.
  - Reading on across devices (phone, then TV) closes a gap.
  - Short front matter before the first read section may be skipped; a long prologue may not.
  - Start over keeps what was read.
  - Count-to-place stops at the place.
  - Admin retry touches only the failed book.
  - All 114 server tests pass at that point.
- **UI tests:** the tracker's batching, retry, restart and save handshake; what a list or page has on screen; and the search and share limits.
- **Web, sample server (headless Chromium):**
  - Chapter 6, read at a page every 12 seconds, recorded 2,547 characters.
  - X-Ray offered the catch-up. After it, X-Ray went from nothing to "up to Chapter 6".
  - The admin chose two books and prepared them. Their jobs ran on the local model. Cancel and Retry worked (attempt 2), and the jobs list refused a request without the owner session (403).
- **Android phone, sample server:** six page turns, 12 seconds apart, covered all of Chapter 1 and 2,459 characters of Chapter 2 with no gap.

Deviations:

- **Front matter may be skipped.** A section of 300 words or fewer before the first section the reader read any of counts as passed. "Start reading" skips the dedication and copyright pages, and requiring them would keep X-Ray empty.
- **"Count up to my place" is the reader's own statement.** It is limited to their saved place. Chapter 02 lists what must never confirm reading (a seek, a chapter choice, a coarse upstream marker). This is none of those, but it should be reviewed against the one-operation grant in chapter 07.
- **Kavita progress no longer widens scope.** A reader who reads only in Kavita's own reader needs the catch-up.
- **Admin page gaps.** The prototype's model card (model, provider, speed), "Pause all jobs" and "Rules for every reader" aren't built: the server has no API for them.

## December 10 (late): alerts while WordPerch is closed

Built:

- **Your server sends the alerts.** Every minute it works out each reader's Inbox, using only books that reader may see. It then sends each device what is new since its last delivery, following that device's chosen kinds and quiet hours. More than three items become one "N new things in your Inbox" alert.
  - Devices are stored per reader in `push_device` (migration V41) and tied to the session that registered them. A device is removed when that session ends, when the push service says it's gone (404 or 410), after 20 failures in a row, or after 60 days without use.
  - Endpoints must be public HTTPS addresses. Private, loopback, link-local and metadata addresses are refused.
  - API: `GET /api/v2/me/push/config`, `PUT`/`DELETE /api/v2/me/push/{device}`, `POST /api/v2/me/push/{device}/test`. They're in the OpenAPI contract.
- **Reader sessions** last 30 days from last use; each use renews them, at most once a day. Owner sessions are unchanged at 8 hours.
- **Web:** Web Push (RFC 8291 encryption, RFC 8292 VAPID signing) through a service worker (`sw.js`). Tapping an alert opens the Inbox. The VAPID key is made on first use and stored encrypted with the installation key.
- **Android:** UnifiedPush through a distributor app such as ntfy. Messages are encrypted the same way as Web Push and decrypted on the phone. Without a distributor, a background check runs about every 15 minutes (JobScheduler, any network, survives restarts). Tapping an alert opens the Inbox.
- **iPhone and iPad:** background refresh (`BGAppRefreshTask`, `com.wordperch.app.inbox`) plus background fetch. An optional relay (`wordperch relay`) sends content-free silent APNs wake-ups when the owner provides an Apple key.
- **Settings → Notifications** says how alerts reach this device while WordPerch is closed. When pushes are on, it offers "Send a test alert". Switch rows are now one switch each to VoiceOver and TalkBack, with an on/off state.
- **Setup docs:** `deploy/README.md`, "Alerts while WordPerch is closed".
- **Routing, as in the prototype's Notifications page.** Choices that follow the reader's account (`notify.*` preferences):
  - Each kind of news goes to Every screen, Phones only, Inbox only or Off.
  - Quiet hours apply by each device's own clock.
  - "Hold alerts while I'm reading": the server holds pushes for 10 minutes after the reader last saved their place on any device, and the device being read on holds its own alerts.
  - A reading reminder at 7, 8, 9 or 10 PM.
  - Each device keeps one switch, "Alerts on this phone". It registers with its form (phone, tablet or computer; migration V42), and the server sends it only the kinds routed to that form.
- **Reading reminder:** phones and tablets schedule it themselves, with no server or network when it fires. Android uses AlarmManager windows, rescheduled after a restart or clock change. iOS uses its own notification scheduler. Each of the next 7 days gets its own reminder, so a day the reader already read is skipped, and a reminder that has already shown never repeats. The reminder names the book last opened.

Verified:

- Server: full test suite passes, including RFC 8291 test vectors, VAPID signature checks, device cleanup, quiet hours and the relay.
- **Web, Firefox (installed build, headed, under Xvfb) through Mozilla's real push service:** the test alert arrived. With the page closed, an admin reply arrived about 33 s after the admin marked the idea done.
- **Android phone emulator:** with WordPerch's process killed, a forced run of the background job showed "Your admin dealt with your idea". Tapping it opened the Inbox with the item at the top.
- **iPhone simulator:** the UI test signs in, turns on admin replies through Settings, allows alerts and sees the background line, then leaves WordPerch. A simulated background wake (`simctl push`) ran the check: "reached your server", then the alert "Your admin dealt with your idea" showed on the Home screen.

Deviations:

- Chromium from nixpkgs can't use Google's push network: its subscription is refused with 410. Before that, the server's delivery to Google's push service was accepted with 201. Chrome itself is untested.
- The APNs relay can't be verified end to end without the owner's Apple developer key. Its request format and signing are covered by tests; `simctl push` stands in for APNs on the simulator.
- UnifiedPush with a real distributor isn't verified on a device yet: it needs a distributor app (ntfy) installed on the emulator.
- The prototype's "Lock screen previews" and "Hide replies past my chapter" aren't built. WordPerch's alerts carry no spoilers. Reading-together replies don't exist yet.
- Browsers can't schedule alerts while closed, so the reading reminder reaches phones and tablets only, as Settings says.
- iOS and Android decide when background checks run. Alerts on those devices can be late, especially for apps that are rarely opened.

## December 10 (night): the rest of the 2.0 reading features

Built:

- **Define and Translate.** Holding a word in the reader opens a sheet with three tabs:
  - **Define:** the meaning in that sentence, written by your server's AI from the word and its sentence only.
  - **Translate:** the word and its sentence.
  - **In this book:** where the word comes up in what you've read so far.

  The sheet also has Ask, Save word and Highlight. Route: `POST /api/v2/books/{id}/word`.
- **X-Ray.** X-Ray shows This page, This chapter or Book so far. A person or place has its own page with:
  - the chapters it appears in;
  - who it appears with;
  - its moments;
  - a short description from the pages you've read.

  The TV has the same routes under `/display`.
- **Reading lists and Up next.**
  - Kavita reading lists are listed and opened, and books can be added and removed.
  - Writes go to Kavita, which answers with a plain string; that answer is now accepted.
  - Up next has its own page with move up, move down and remove. The order is the same on every device.
- **Search.** When nothing matches, search offers the nearest spelling among the titles, authors and series you can see. Phone, tablet and web show it in the empty state with a "Search “…”" button; the TV shows it as a chip.
- **Home** lists every book of a series that has several books, once the catalog is ready.
- **Notifications per device.**
  - Settings → Notifications keeps "What reaches your Inbox" and adds "Alerts on this device": one switch per kind, and quiet hours.
  - Turning the first switch on asks for permission: Android notifications, iOS UNUserNotificationCenter, or the web Notification API.
  - The TV says it doesn't alert.
- **Saved books.** "Save to this device" in the book menu keeps a book's text and markup on the device, and Settings lists the books saved here. A saved book opens without a connection, and your place is kept locally until the server is back.
- **Release notes.** Settings → About lists what changed in 2.0 and 1.0.
- **Rich typography.** A chapter's markup is a separate list of marks over its unchanged text (`GET /api/v2/editions/{e}/markup`). It covers:
  - headings, emphasis and bold;
  - footnotes, which open in a sheet;
  - pictures, which come from the book's own manifest images (`GET /api/v2/editions/{e}/image`);
  - a large first letter.

  Reading positions and anchors are unchanged.
- **Pages mode.** Display → Layout → Pages lays each chapter out by line:
  - A screen at least 980 dp wide shows two pages side by side.
  - Swipes, the arrow keys, Page Up and Page Down, and taps in the margins turn pages.
  - A tap anywhere else, including the blank space between paragraphs, shows or hides the controls.
- **Ask's built views.** "Who are the characters so far?", "Make me a glossary", "How often does X appear?", "Chapter by chapter", "My notes" and "Quiz me" return parts built from the pages read so far, with no model involved:
  - a sortable table;
  - a glossary with tabs;
  - a chart;
  - a chapter slider;
  - your notes;
  - a quiz that shows the right answer once you pick.

  Phone, tablet and web can pin, duplicate and remove a part. Pinned parts make a workspace on the book's Ask page on that device: three across on a wide screen, two on a tablet, one on a phone. An unknown kind falls back to text.
- The API contract (`contracts/v2/setup.openapi.json`) now lists the word, X-Ray, lists, Up next, markup and image routes, the search suggestion and the Ask parts.

Verified:

- **Tests:**
  - Server: 98 tests pass, including `SearchSpellingTest`, `MarkupTest` and `AskPartsTest`.
  - Screens: `DeviceAlertsTest` passes.
- **Web (Compose, Chromium):**
  - reading list and Up next;
  - "Did you mean";
  - the Ask table;
  - Define;
  - the Notifications and About settings.
- **Android tablet, on the sample server:**
  - Home, Up next and Summer reading;
  - every Ask view;
  - Define, which now says "noun: period of time from sunrise to noon" after the prompt fix;
  - X-Ray and the Display sheet;
  - two-page spreads, with page turns and the controls toggle.
- **Android phone, on the sample server:**
  - Home, Up next, the list and "Did you mean";
  - the Ask table, quiz and notes;
  - Ask's starting chips, Define, X-Ray and Display;
  - the Notifications switches and Help.
- **Android TV, on your server:**
  - Home and Up next;
  - the "Did you mean" chip;
  - "This TV doesn't alert";
  - Release notes.
- **Web, more checks:**
  - Answering the quiz shows "Right" and the score.
  - A pinned part stays pinned after a reload.
  - Five pinned parts lay out three across.
- **iOS, on the sample server:**
  - The UI test passes on the iPhone and iPad simulators.
  - Captured on both: Home, Up next, Summer reading, "Did you mean", the Ask table, the quiz and your notes, Define, Display, X-Ray, the Notifications switches and Help.
  - The iOS alert delegate had to be a class held in a property: a Kotlin `object` can't subclass `NSObject`.
- **Comparisons with the prototype:** Ask, X-Ray, Display, Notifications and Help were rebuilt in the local comparison report.

Deviations:

- Alerts while the app is closed were added later. See "December 10 (late): alerts while WordPerch is closed".
- Family tree, map and plan built views aren't made: the server has no relationship or place data. Those questions get a written answer.
- The prototype's Ask workspace puts the conversation in a panel beside the parts, which can dock left, right or float. Here the conversation stays in the Ask page, and the parts live in the answer and in the pinned workspace.
- (Superseded on December 10: per-kind routing, account-wide quiet hours and the reading reminder were added. See "December 10 (late)".)
- The large first letter is a raised capital, not a dropped one.
- On the web, saved books use the browser's local storage, which has limited room. Saved books keep markup but not pictures.
- Literata and Atkinson Hyperlegible need a font download, which hasn't been approved.

## December 10 (later): bookmarks, Share, Welcome, Customize Home, and a bug sweep

- **Bookmarks** (F-07). The reader's top bar has a bookmark button that marks the paragraph at the top of the screen, or takes the mark away. Contents now has Chapters and Bookmarks tabs, and marks the chapter you are in with a gold "You're here". On TV, the controls have a Bookmarks panel that can mark the page and lists every bookmark.
  - Bookmarks are kept on your server (`V40__reader_bookmarks.sql`, `ReaderBookmarkStore`), so they are shared between phone, tablet, web and TV. Routes: `GET`/`POST /api/v2/books/{id}/bookmarks`, `DELETE /api/v2/bookmarks/{id}`, and the same under `/api/v2/display/` for a paired TV. All are in `contracts/v2/setup.openapi.json`.
  - Marking the same place twice keeps one bookmark, and a book holds at most 500. Forgetting a book, or deleting your profile, removes its bookmarks.
- **Time left in the book.** Alongside the chapter's time left, the reader's controls show the whole book's time left on tablet, web and TV, for example "12 min left in the book".
- **Share a quote.** The highlight sheet has Share. It opens the Android share sheet, or the iOS activity sheet. On the web it uses the browser's share sheet, or copies the quote and says so. The text is the quote, then the title and chapter.
- **Welcome** (F-19). First launch on a phone, tablet or browser asks for the theme, text size and how you like to read: Read, Listen or A few words at a time. Home's main button then opens your book that way ("Start listening" goes straight into Listen). All three are in Settings → Reading.
- **Customize Home.** Settings → Reading → Home turns Catch up, Also reading, Up next and Recently added on or off, and orders them. Choosing a row puts it first, and Reset restores the usual order. The choice is kept per device, and Home follows it on every device, TV included. Settings keeps its 12 sections (F-19), so this lives under Reading.
- **Search.** Searches that found something are kept on the device and shown, newest first, when Search opens, with Clear. When nothing matches, Search offers to ask about the words in the book you are reading, up to where you are.
- **Notebook.** On phone, tablet and web, the notebook head has Export (your notes, reading and Ask history in one ZIP) and, when it shows a book, Add a note. Add a note opens the book where you are, with the note sheet on that paragraph. On TV, the notebook is now a list beside the focused entry in full. The blurred backdrop is gone from it.
- **Fixes found while checking:**
  - Home named a Kavita series of several books by the series name ("The Lantern Books"). It now uses the book's own title ("The Lantern Keeper").
  - The server took notes and bookmarks for a section the book doesn't have. It now refuses them (`invalid_note`, `invalid_bookmark`).
  - TV reader controls ran off the screen once Bookmarks was added. The row now scrolls with focus, so About the book is reachable.
  - Series filter chips hid "Finished" past the edge of the list on tablet and web. They now wrap.
  - Reader sheets no longer cover the time-left line when they have only a few rows.
  - After changing server, the sign-in wall could show the previous server's covers. The wall and its covers are now kept per server.
  - Welcome greets you with a capital letter. It now stands alone, with no navigation bar over its Start button.
  - On the web, opening any address with a `#/` part (an invitation link, a bookmark) skipped Welcome for good. Only a developer tour skips it now, and only for that run.
  - On a phone, the highlight sheet's Save button was pushed off the edge by Remove and Share. They now sit on a row of their own.
  - Settings' segmented choices ("Larger", "A few words at a time") were cut off in a phone-width column. A segmented control now tightens its padding before it cuts a label.
  - On TV, the reader's Contents and Bookmarks panels stood the full height of the screen with three rows in them. They now hang from the top at the height of what they hold.
  - The iOS share sheet didn't compile (a missing UIKit import). Found on the Mac build, fixed.
- **Sample server.** The sample library has two series of two books ("The Lantern Books", "The Orchard Cycle"), so Series, the book page's series row and Finished's next book have something to show.

Verified:

- Server tests pass: 31 classes, 82 tests, including the new `ReaderBookmarksTest`.
- The Compose web build was captured in headless Chromium on the sample server: Welcome, Home, Series, the book, the reader with a highlight and a bookmark, Contents with Bookmarks, the notebook with Export, Settings, and recent searches.
- Android phone, on your server: Home, the reader with the new Contents, and the full screen set.
- Android tablet, on the sample server: Welcome → choose Listen → Home says "Start listening" → Listen opens, then the full screen set, Ask and Finished included.
- Android TV emulator, on your server: Home, the notebook detail pane, the controls row scrolling to About the book, and the Bookmarks panel.
- iOS: the UI test (connect, sign in, Welcome, Home, Library, a book, the reader, Settings) passes on the iPhone and iPad simulators against the sample server. Welcome, Home, Series, Search, the reader, Contents with Bookmarks, the highlight sheet with Share, the notebook with Export, and Settings → Reading were captured on both.
- Android phone and TV: the full screen set was captured again on your server after the fixes (Ask and Finished are left out there, so the run writes nothing to your account).

Deviations and open items:

- **Welcome is not on TV.** A TV is set up by pairing, and its reader has its own Display panel.
- Everything in this list has since been built; see December 10 (night).

## December 10: Finished, Sleep timer, Before you begin, search in book, and the Compose web app

- **Book finished.** Reaching the end of a book (the end card on phone and tablet, turning past the last page on TV, or "I finished it" on the web) opens a Finished screen. It marks the book finished and shows:
  - its cover, the reading time and chapter count, and how many notes the reader made;
  - their last note, or the last passage they marked;
  - a private rating, Loved it, Liked it or Not for me (tap again to clear; `V39__reader_book_rating.sql`, carried in the book marks);
  - the next unread book in the series with a Start button, or Back to Home, and Your notes.
- **Sleep timer.** Listen's moon opens a sheet on every device: Off, End of chapter (with its minutes), 15 minutes, 30 minutes or 1 hour, and "Stops in N min" while it runs.
- **Before you begin.** A book the reader hasn't started shows how long it takes at their own pace, how many chapters it has and how long the longest one is, and that X-Ray stays spoiler-safe. On a phone this is a card under the title; on a tablet and TV it is a single row, so Start reading stays in view.
- **Home.** With nothing in progress, the hero is the first Up next book, and no row below repeats the hero.
- **Search in book.** The reader's top bar has a search button, and Ctrl+F (Cmd+F) opens it on the web. It finds words anywhere in the book, shows each match inside its own paragraph, and jumps there.
- **Help and what's new.** Settings → About is now "Help and what's new": what's new in 2.0, Getting started, and Gestures (phone and tablet), Keyboard shortcuts (web) or Your remote (TV), plus feedback to the server's admin.
- **Invitations.** Sign-in has "I have an invitation code". The admin's invite panel shows the code and a link (`/reader/?invite=…`) that fills it in; the link's code is taken out of the address once read.
- **The Compose web app** (`apps/web-kmp`), served at `/reader/`. It is the same Compose UI as the phone, tablet and TV apps. A red-team review compared it with the prototype and with Astryx. These items are fixed:
  - Escape closes an open sheet or panel before leaving the screen, on the web and with Back on Android and TV.
  - Deep links work: `#/inbox`, `#/settings/<section>`, `#/search?q=`.
  - Hashed `.wasm` files are cached for good (`immutable`), and the page and loader are checked on every visit. A repeat visit moves 151 KB instead of 5.9 MB.
  - Between 600 and 840 px wide, the tablet and web navigation moves to the start; below 720 px the bell gives way to the account button.
  - Ask and the note sheet take the keyboard as they open on the web.
  - Enter submits a one-line field with the latest form state (it could act on the form as it was before the last keystroke).
  - Web Settings has a Server admin link for the owner.

Verified:

- Server tests pass, including `WebAppServingTest` with its cache headers.
- Finished, the Sleep sheet, Before you begin, the Inbox and the book menu were captured on the Android phone, tablet and TV emulators, and on a Sony BRAVIA.
- The Astryx web Finished, Up next, Inbox and book menu were checked on the sample server.
- The Compose web build's deep links, Escape handling, narrow widths, warm reload, text selection and search in book (button and Ctrl+F, then Escape stays in the book) were checked in headless Chromium.
- First run on a brand-new server (the Docker image with the Compose app mounted): claim with Enter, connect Kavita, open Server admin, invite a reader, open the invitation link in a fresh browser, sign in, Home.
- Every admin page and action was run on the sample server (feedback states, invite, covers setting, plugin on/off, install and deny, AI access).

Deviations and open items (documented, not faked):

- **The Compose build is now the only web app.** At the owner's direction, the React/Astryx web app was retired, and `/reader/` serves the Compose build (`/app/` redirects there). To get there:
  - Reader text can be selected with the mouse and copied.
  - Fields and the bell have names for screen readers.
  - A server error shows "Can't reach your server" instead of the sign-in page.
  - Back names where it goes.
  - The reader's bar is opaque.
  - There is a favicon.
  - First-run setup and server admin were rebuilt in Compose.
  - Search in book replaces the browser's find, which can't see text drawn on a canvas.

  The React app is removed from the tree (`apps/web`, `server.html`, its Vite server mode and npm scripts, and its two tests). Its last state, with the whole working tree, is kept in the local git ref `refs/backup/astryx-web`. The V1 glasses app in `src/` is unchanged.

  The Docker image builds the web app with Gradle (one build stage for the server and web), and CI builds it in the JVM job.

  What a canvas still can't do, accepted:
  - Links can't be opened in a new tab.
  - The accessibility tree is coarser than a DOM page.
- **Not carried over from the React app.** Scheduling a one-time study question (the server API still exists). Server admin has no Uploads, Activity, backups or updates pages, reader roles or library limits, and invitations can't create accounts or choose libraries; the server has no API for them. Denying a plugin removes it, because the server has no deny endpoint.
- **Sleep timer.** There is no fade-out, shake to extend, or bedtime look. "Stops in" is a countdown, not a clock time, because the shared code has no date library.
- **Finished stats.** These have no day counts or dates, because WordPerch does not keep per-session timestamps.
- **Real library, one Kavita observation.** On your server, Kavita now reports a book you had read (Sandkings) as 0 pages read, so WordPerch shows Chapter 1. WordPerch never writes progress to Kavita, so the change came from Kavita's side.
- **Not built.** Audiobooks, comics, kids profiles, reading together and uploads from the reader. The prototype shows them, but they need server capabilities that don't exist yet, so they are not shown.

## December 9 (night): Settings, Inbox, book menu and your data

- **Settings, rebuilt on every device.** Twelve sections matching the prototype: Reading, Voice and Ask, Notes and export, X-Ray and spoilers, Devices (This TV on TV), Notifications, Accessibility, Library and server, Privacy, Connected accounts, Account and About. Phone, tablet and TV share one Compose screen (`Settings.kt`); the web has the same sections in Astryx. Bold text and Reduce motion are real settings in the apps. Focus reading can show 1 to 3 words at a time, with or without the pause at punctuation.
- **Your data.** New reader endpoints under `/api/v2/me` (and `/api/v2/display/me` for the TV):
  - preferences;
  - reading data;
  - an AI log of what Ask and X-Ray read;
  - export to a ZIP (notes.md, reading.csv, ask.json) through a one-use, five-minute link;
  - forget one book;
  - clear Ask history (kept 7, 30, 90 or 365 days, or never);
  - delete the profile.

  Migrations: `V36__reader_account.sql`, `V37__reader_inbox.sql`.
- **Feedback to your server's admin.** Readers send an idea, a problem, or a problem with a book (from the book menu). The admin reads them on a new Feedback page in server admin and marks them read or done.
- **Inbox.** Shows new books (grouped by day), X-Ray guides ready for books the reader has started, and answers from the admin. A bell with a white dot sits beside the account button on phone Home, the tablet and TV nav, and the web header. Opening the Inbox marks it read. Each kind can be turned off in Settings, Notifications.
- **Book menu.** On every device: Add to Up next, Mark as finished, Hide from Home, and Report a problem with this book. The web also has Start over. The marks are the reader's own and follow them across devices (`V38__reader_book_marks.sql`; `GET/PUT /api/v2/me/books/{id}/marks`; `POST /api/v2/me/books/{id}/start-over`).
  - Home gains an Up next row.
  - Finished and hidden books leave Home.
  - Marking a book finished takes it off Up next.
- **Newer place wins on Home and the book page.** When a book was read more recently in Kavita's own reader than in WordPerch, Home and the book page now show Kavita's place, as opening the book already did.

Verified:

- Server tests: 80 passed, including `ReaderAccountTest` (7).
- End-to-end API checks on the sample server: preferences (422 on a bad value), export link (401 on reuse), feedback, marks, Up next, hide, finish, start over, 404 for an unknown book, Inbox.
- Settings, Inbox and the book menu were captured on the Android phone, tablet and TV emulators. On TV the menu opens with the white focus on its first row.
- Web Settings, Inbox, the book menu and the report dialog were checked in the browser pane.
- Web checks: `astryx doctor` 28 pass, vitest 153 pass.

Deviations (documented, not faked):

- (Superseded on December 10: push alerts and quiet hours were added. See "December 10 (late)".)
- No Hardcover or Goodreads connection. Connected accounts lists only your server's Kavita.
- Web accessibility follows the browser and system settings rather than its own switches.
- Start over is on the web menu and the apps' own button; the apps' menu doesn't repeat it.

## December 9 (later): Ask, Listen, the mic and Notebook everywhere

- **Ask (spoiler-safe questions).** `POST /api/v2/books/{id}/ask` (`readerAsk`) and the TV route `displayAsk` are in the contract. The answer is limited to the furthest place the reader has reached, in either Kavita or WordPerch, and says so ("Asking about Sandkings, up to Chapter 21"). It returns `bookTitle`, linked moments (labels cut to whole words) and an optional note to save. The local model waits up to 45 seconds for a free slot instead of falling back at once. Ask is available on the web (`#/ask/{id}?q=`), phone, tablet, iOS and TV.
- **Mic and Notebook.** Every nav bar has Notebook, and the mic always shows. Where the device can't listen, the mic opens the typed question instead. The web mic uses the browser's speech recognition where it exists.
- **Listen (read aloud).**
  - On phone and tablet it is a sheet in the reader with a floating bar (cover on tablet) holding speed, back and ahead a sentence, play/pause and a sleep timer. On TV the sentence is shown large with pills below. On the web it is a Listen mode in the reader.
  - The current paragraph is lit, and the word being spoken is in the reading-position gold.
  - It starts at the reader's place. It saves the place as it goes and moves on to the next chapter at the end.
  - Voices come from the device: Android TextToSpeech, iOS AVSpeechSynthesizer, or the browser's speechSynthesis. The Voice sheet lists them, with a sample and the speed.
  - The book page has a Listen button on every device.
- **Catalog sync race fixed.** Two Kavita syncs for the same reader could overlap. The first then deleted what the second had just written, which emptied the catalog: Home lost its Kavita books and Ask lost the reader's place. `Catalog.refresh` now claims the job atomically, and `sync` holds a per-reader lock. `CatalogTest.twoSyncsAtOnceLeaveTheCatalogWhole` fails on the old code and passes now. The real library resynced to 4,881 series.
- **Book pages show Kavita's place.** A book read only in Kavita's own reader showed "Start reading" at 0%, even though the reader opened it at Chapter 21. `GET /api/v2/books/{id}` now returns the reader's progress and status. `GET /api/v2/books/{id}/detail` falls back to Kavita's place for the percentage, chapter and time left when WordPerch has none, as Home already did. Verified on Sandkings on the web ("Resume Chapter 21") and the phone ("56% read, about 26 min left").

Verified:

- Listen spoke with the moving gold word on the Android phone emulator, the TV emulator, the Sony BRAVIA, and the iPhone and iPad simulators (AVSpeechSynthesizer). On the BRAVIA it picked up at the reader's real place, Chapter 21.
- The web Listen layout and the "no voice" message were checked in the browser pane.
- Ask was checked on web, phone and tablet.

Not verified:

- Web speech audio: this machine's browser has no system voices.
- The `IosSpeaker` compiles on the Mac, and `WordPerchUITests` passes on the iPhone and iPad simulators.

Deviations (documented, not faked):

- No voices on your server and no audiobook narrators. The Voice sheet says so.
- No lock-screen or Now Playing media controls.
- No fade-out when the sleep timer ends.
- Elapsed and remaining time are estimated at 170 words a minute times the speed.

Supersedes the earlier "The web has no mic or Listen" deviation below.

## December 9: notes and highlights, Search, Focus, X-Ray, Settings and the TV reader

- **Notes and highlights (server).** V34 adds `reader_note`: each note belongs to one reader and one book and records its section href, its start and end offsets in the section text, the quoted words, an optional body and the chapter. `GET`/`POST /api/v2/books/{id}/notes` and `PATCH`/`DELETE /api/v2/notes/{note}` are in the contract (`readerBookNotes`, `readerAddNote`, `readerChangeNote`, `readerDeleteNote`); the generated web client and the shared Kotlin client follow it. Home, Notebook and book details include the reader's own notes alongside study notes; `HomeNote` gains `kind`, `quote`, `bookId` and `href` (`section#offset`). `ReaderNotesTest` covers ownership, order, change, delete and validation.
- **Notes in the readers.** Phone and tablet: press and hold a paragraph to highlight it or add a note; highlighted words are washed in place. Web: select text for a Highlight / Add note toolbar; marks show on the page, and notes carry a dotted underline. A note made on one device shows on the others at the same words.
- **Notebook.** Groups by book, filters by kind (highlights, notes, study notes) with counts, shows each quote, and "Read this passage" opens the reader at those words, on every device.
- **Search.** Top result, Series, Authors, Books and "In your notes", with chip filters and counts, on phone, tablet, TV and web. Series and authors open their shelves.
- **Focus (one word at a time).** Phone, tablet and iOS: the prototype layout (word with its pivot letter in the reading-position gold, the sentence below, back and ahead ten words, pace). Web: the speed reader restyled to the same layout. TV: Select pauses, left and right skip ten words, up and down set the pace.
- **X-Ray.** A spoiler-safe panel on every device showing the book's guide up to the reader's chapter. The real library has no guides built yet, so it shows the empty state ("No X-Ray yet").
- **Settings.** Reading (app theme, text size, page colour, typeface, line spacing, margins, alignment, Focus pace), Accessibility (high contrast, larger text), and "Home Library" for your server. The TV shows the same reading options, since its reader now uses them.
- **TV reader.** Select opens the controls bar (book progress, chapter, time left; Contents, One word at a time, X-Ray, Display, About the book). Display changes theme, text size, font, line spacing, margins and alignment with left and right. Back closes a panel before it leaves the book. Chapter numbers come from book details, so the TV, web and apps agree (the TV used to count a zero-length cover as Chapter 1).
- **Web reader.** Contents and X-Ray popovers; the header says "Chapter n of m" instead of "Part n".
- **Notebook on tablets.** The list and the open entry share the width, so a portrait iPad no longer squeezes the entry to a sliver.

Not built, by design choice for now: the prototype's note tags, @-mentions of characters, Pencil handwriting, voice notes on TV, and "Ask about this note".

Checks: `:services:server:test` (all pass), `:apps:android:assembleDebug`, web `tsc`, `vitest` (151 tests) and `astryx doctor --built dist-server`; iOS `WordPerchUITests` on the iPhone and iPad simulators. Captured on the Android phone, tablet and TV emulators, the Sony BRAVIA (remote key events over adb), web at 1440×900 and the iOS simulators.

## December 9: prototype comparison and the first fix batch

Every environment was captured against its prototype board: the Android TV emulator and a Sony BRAVIA, web at 1440×900, the Android tablet and phone emulators on a real Kavita library, and the iPad and iPhone simulators on the sample library. The capture tools and the graded report stay local because they show a private library (`docs/tv-redesign/pen/local-library/compare/`, git-ignored). The review found 17 of the 38 reader screens and 13 of the 19 admin boards not built, and most built screens missing the features inside them.

The first fix batch, re-captured on all four Android devices and the web:

- **Titles.** The Kavita adapter drops a leading year (`(1936) Keep the Aspidistra Flying`) from series, search and single-book titles, and from file titles.
- **Order.** The shelf asks Kavita for newest first (`sortOptions` sort field 2, descending), the prototype's "Recently added".
- **Home.** Home adds every book the reader has a position in (up to 12, from `reading_checkpoint`), so the featured book no longer depends on where it falls in the library's order. Library's Reading filter counts the featured book too; it read 0 with one book in progress.
- **Entries holding several books.** Kavita can keep several books under one series (Dune and its five sequels), and preparing one used to fail with `edition_selection_required`. `Kavita.files` lists the files in reading order (numbered volumes, then specials) with their own titles. `prepare` and the TV `open` route take an optional `file`, defaulting to the reader's last choice (V32 `reading_file_choice`) or the first file. Book details carry `files` and `file` (also in the contract). The phone, tablet, TV and web Book screens show the books as a picker. Edition summaries prefer the chosen edition.
- **Chapters before first open.** Book details prepare a book nobody has opened yet, so chapters, length and the book's own author show at once (Dune: Frank Herbert, 65 chapters, about 14 hours; Kavita lists Brian Herbert first).
- **EPUB hrefs.** Hrefs with unescaped brackets or spaces are escaped as readers do, and every `invalid_epub` rejection logs which check failed (structure only).
- **Smaller fixes.** Long TV hero titles step down and wrap to two lines. The phone reader's text fades under its top bar. The web Book page counts only numbered chapters.

Checks: `:services:server:test` (52 tests, 1 skipped), `EpubTest` (with a bracketed-href case), `KavitaCatalogTest` (request bodies, year prefixes, file order), web `tsc` and `vitest` (151 tests), and `astryx doctor --built dist-server`.

## December 9: the web app, server admin and the built-in cover wall

The web app at `/reader/` is rebuilt in Astryx on the design kit's tokens (`src/themes/wordperch/wordperchTheme.ts`: Night and Paper, Inter for controls, Newsreader for book text, gold only for the reading position). It uses hash routes:

- Reader: sign-in over a wall of covers, Home, Library, Series, Authors, Search, Book, a paged two-column reader (Read and Focus), Notebook and Settings (theme, text size, TVs, account).
- Server admin, for the owner (`#/admin`): Overview (live counts, CPU, memory and disk, and what needs a look), Libraries, Readers and devices, AI and X-Ray, Plugins and Settings ("Show covers behind sign-in").
- Setup (`#/setup`): claim the server, connect Kavita, and owner recovery.

New server endpoints, now in the contract: `GET /api/v2/showcase` and `/showcase/{slot}` (the sign-in wall, up to 24 covers stored under hashed slots that never name a book), and the owner-only `GET /api/v2/admin/overview`, `GET /api/v2/admin/readers` and `GET|PUT /api/v2/admin/settings` (migration V31 adds `server_setting`).

The sign-in wall is built into personal builds, so it shows at once with no request to the server. `tools/dev/wall.py` fills the git-ignored `ui/kit/src/commonMain/composeResources/files/wall/` from your server. The Compose apps and the web bundle both pick it up. Every cover is decoded before the wall fades in once. Builds without that folder (CI, store builds) fall back to the server's wall, also shown all at once.

Verified on December 9:

- Web, in the browser at 1440×900 against your Kavita (4,881 books). Sign-in, Home, Library, Authors, Book, the reader (resumes at the saved place), admin Overview, Readers and devices, and Settings were checked. The sample server was checked for every reader and admin page.
- Phone emulator: the bundled wall fades in once.
- iOS 26.5 simulators (iPhone 17 and iPad Pro 11-inch), `ReaderFlowTests`: passed on both against the sample server.
- Tests: `gradle check`, the parity check (36 screens), `tsc`, vitest (151) and `astryx doctor --built dist-server` (28 pass, 0 fail).

Deviations:

- The prototype's admin Uploads, Requests, Activity, and Update and restore pages are left out: the server has no data or actions behind them yet.
- The web has no mic or Listen: there is no web dictation or text-to-speech that keeps audio on your server.
- Web sign-in has no "approve from a signed-in device": approval exists only for TVs.
- Library filters (Reading, Not started, Finished) are left out: the shelf API doesn't filter by progress.
- Downloads, shared reading and study prompts stay in the previous reading tools, reached from Settings.
- `astryx doctor --built apps/web/app` warns about 34 inline styles: the cover wash, the wall, the paged columns and a few layout pins. All of them use tokens and rem.

## December 9: your Kavita, Series and Authors, and the nav bars

The development server now runs against a real Kavita, and the apps were checked with a library of 4,881 books.

- **Real library:** `WORDPERCH_DEV_KAVITA=<url> tools/dev/stack.py` starts only the server against an existing Kavita. The owner connects it from `/reader/` with their own key, so the key never goes into the stack's files. Covers came from Kavita on the Android TV emulator, the Sony BRAVIA (Android TV, adb over Wi-Fi) and the web reader.
- **Authors and Series:** `GET /api/v2/authors` lists Kavita's writers, and `GET /api/v2/series` lists its collections. `GET /api/v2/books?author=` or `?series=` narrows the shelf with Kavita's own filter. A paired TV uses `/api/v2/display/books`, `/authors` and `/series`. The shelf fills a missing author from Kavita's series metadata, cached for six hours. `KavitaCatalogTest` checks the filter bodies and the writer and collection calls. A writer name with no letters, such as an ISBN typed into the writer field, is left out.
- **Nav bars:** Phone has four tabs at the left (Home, Library, Search, Notebook), as in the prototype. Tablet and TV have search, Home, Series, Authors and Library, with the account at the right.
- **Voice search:** Where Android has a speech recognizer, a microphone sits at the right of the phone tab bar and at the end of the tablet and TV top nav. What the reader says becomes the search. The microphone does not show where no recognizer exists.
- **TV library:** The TV library pages the whole catalogue (`4,881` on the All chip), not only the home's first page. Display cursors are bound to the paired device, because a display has no reader session.
- **Sample covers:** When ImageMagick is on the PATH, the sample stack's covers show their title and author, so a screenshot proves the app drew the server's image rather than its own placeholder.

Deviations, kept as gaps rather than built as stand-ins:

- Series are Kavita collections. Kavita's series are what WordPerch calls books.
- On tablet and TV the notebook opens from the home's notes card and the book page, not from the top nav, as in the prototype.
- Voice search is Android only. iOS has no microphone button yet.

## December 9: screens rebuilt against the prototype

The native screens were compared with the prototype boards. Each one was rebuilt until its score stopped rising for reasons other than missing features. The method and per-screen scores are in [prototype parity](09-design-kit.md#prototype-parity). CI now fails a change that loses text, position or type accuracy against `design/kit/parity.json`.

- **Sign-in:** Readers sign in with their Kavita username and password. The server trades them for the account's API key once, at sign-in, and keeps neither (`KavitaLoginTest`). The API key remains an option.
- **TV pairing:** The TV shows a QR code drawn on the device. `zbarimg` decodes it to the server's `/reader/?pair=` link.
- **TV search:** Search is a letter grid the remote moves over, with suggestions from the library.
- **TV text fields:** No caret shows until the reader chooses to type.
- **Settings:** Settings are grouped into categories, including paired TVs with unpairing (`GET`/`DELETE /api/v2/devices`).
- **Notebook:** The notebook groups notes into questions, quotes and notes.
- **Book and library:** The book page shows the author, the summary, genres and the reader's place (`BookDetail.about`, `ShelfBook.author`/`progressPercent`, `Shelf.total`).
- **Loading and errors:** Loading shows the home's shape. An unreachable server shows its address with Try again and Change server.

## December 9: native apps and plugin administration

The native Compose apps ([design](10-system-design.md#the-native-apps)) ran against the real server: stock Kavita with original sample books, the packaged WordPerch server and the approved Open Library plugin, started by `tools/dev/stack.py`. Devices reached the server's loopback origin through `adb reverse`. Debug build `com.wordperch.app` 2.0.0 (200) on Android and iOS.

| Device | Flow | Result |
| --- | --- | --- |
| Android phone emulator (API 36, 1080×2400) | Connect, sign in with the reader key, home, library, book, reader | Passed. Opened at the TV's saved chapter after the resume fix below. |
| Android tablet emulator (API 36, 2560×1600) | Connect, sign in, home, library grid | Passed. |
| Android TV emulator (API 36, 1080p) | Connect, pair with the phone (Settings → Connect a TV), home, reader paging with the remote | Passed. The position saved to the reader's account (`c2.xhtml`, revision 2). |
| Sony BRAVIA 4K VH2 (Android 12, physical) | Connect with the remote, pair with the phone, home shows 20% read, Continue | Passed. Resumed mid-chapter 2 where the emulator TV stopped. |
| iPhone 17 simulator (iOS 26.5, Xcode 26.6) | XCUITest `ReaderFlowTests`: connect, sign in, home, library, book, reader, settings | Passed (32 s). The reader opened at the TV's saved chapter. Server reached through an SSH tunnel to the Mac. |
| iPad Pro 11-inch simulator (iOS 26.5) | The same test | Passed (37 s): pill navigation, four-column library, side-by-side book layout. |
| Web, Chromium (built-in browser) | Owner page, Plugins section | Listed plugins, turned Open Library off and on, approved an uploaded plugin. |

Plugin hot loading through the product, one server process throughout: the greeter test plugin was uploaded, approved on the web page, and its home view appeared on the phone. It was then upgraded to v2, which drops the view and answers its endpoint in Spanish, and uninstalled (HTTP 404). Open Library unloaded and reloaded from the web page.

Defects found on devices and fixed:

- **TV focus.** D-pad Down could not leave the navigation, because the screen's scrolling column starts under it. The screen is now one focus group the navigation enters. TV home now gives initial focus to Continue.
- **TV text fields.** A text field opened the keyboard as soon as focus reached it. The keyboard took the select key's release as a press of its own key, and typed a stray letter on the physical TV. TV fields now focus like buttons and open the keyboard on select.
- **Resume position.** The phone reader opened at the top. Unloaded blocks were too short to fill the screen, so the list clamped back. Placeholders now hold space for their text, and the reader scrolls to the saved block once it loads.
- **Fonts on Android.** The kit fonts were not packaged until Android resources were enabled for KMP modules.
- **Release build.** KMP modules compiled against SDK 37.0. Compose 1.13 needs 37.1, as the app already used.

Open: the phone and tablet book screen shows neither the author nor a Continue label, because `GET /api/v2/books/{id}` returns neither. The TV's display detail has both. The iOS UI test needs a running server, so CI builds the iOS app but runs the test only on demand.

Checks: server 37 tests (1 skipped), plugin host 9, client 5, Open Library 2, web 147, `astryx doctor` 29 pass / 0 warn / 0 fail on `apps/web`, generated tokens and icons current, debug and release APKs and the desktop catalog render (25 sheets) built. CI now runs the generator checks, both APKs, the catalog render and the iOS simulator build.

## WP-00 evidence and pin decisions

| Check | Command | Result |
| --- | --- | --- |
| TypeScript baseline | `npm ci --no-audit --no-fund && npm run check` | 138 existing tests and Vite build at `37bcd50`. The fixture characterization adds one test. Linux amd64 used Node 24.21.0, npm 11.19.0 and the npm lockfile. |
| Built Astryx UI | `npx --no-install astryx doctor --built dist` | 28 passed, 0 warnings, 0 failures. This was a built-output check. Vite reports its existing chunk-size warning. |
| Python and synthetic inputs | `python3 -m unittest discover -s server` and `python3 -m unittest discover -s tests/integration` | 44 baseline tests and three fixture tests on Python 3.14.8. Baseline gateway tests use a synthetic upstream. |
| Gradle and Android TV | `./gradlew check` and `./gradlew -p android-tv :app:assembleDebug` | Checksummed Gradle 8.14.4 and OpenJDK 17.0.20.1+1. Fresh baseline built 38 tasks. The wrapper reproduced the same build on the same SDK with the host-provided `aapt2` override. Root `check` acquires JVM tests as modules land. |
| Standalone iOS and direct Gateway | `npm run build:ios`, `sh ios/Gateway/SDK/prepare-mentra.sh` and both [unsigned Xcode simulator commands](04-clients-devices.md#test-inventory-and-exit-criteria) | Both passed from a clean Git archive on macOS 26.4, Xcode 26.6 (17F113), iOS simulator runtime 26.5, Node 24.14.1 and npm 11.11.0. No physical actions or pairing exercised. |
| GitHub CI | [Workflow](../../.github/workflows/ci.yml) | Disabled at the repository level. The previous setup covered pushes to `main` and `v2.0` and pull requests. Ubuntu 24.04, macOS 26, Node 24.21.0 with its bundled npm, Python 3.14.8, Temurin 17.0.20+101 (the upstream SemVer for 17.0.20.1+1), Xcode 26.6 and pinned action revisions. |

The [first hosted run](https://github.com/StevenBuglione/wordperch/actions/runs/47921603973) passed Linux and iOS. It failed Android during JDK version selection. The [corrected baseline run](https://github.com/StevenBuglione/wordperch/actions/runs/47922108648) passed all jobs. The subsequent [KMP run](https://github.com/StevenBuglione/wordperch/actions/runs/47922561279) hit Maven Central HTTP 429 while resolving the Kotlin BOM. The local JVM and browser checks passed. The [Kotlin server run](https://github.com/StevenBuglione/wordperch/actions/runs/47923888634) passed Linux, Android and iOS.

The wrapper distribution and the checked-in wrapper JAR were verified against Gradle's published SHA-256 values. V2 JVM modules follow the approved layout under `shared/core` and `services/server`. The existing Android build retains its Android Kotlin 2.1.21 and SDK 36 pins. The first Kotlin modules will introduce the version catalog. [Gradle wrapper verification](https://docs.gradle.org/current/userguide/gradle_wrapper.html) · [GitHub macOS runner image](https://github.com/actions/runner-images/blob/main/images/macos/macos-26-arm64-Readme.md)

Baseline tooling and fixture changes are in the `WP-00` commit. For the exact Git revision run `git log -1 --format=%H -- fixtures/v2/generate.py`. Native simulator results are from before those changes. The local v1 apps remain the compatibility reference. [Historical V1 release evidence](../contributing/release.md)

## Next implementation and qualification checks

Extend archived principal recovery beyond pre-issued bookmark codes and the verified spoiler policy to other consumers. Qualify a signed APK with release HTTPS and physical hardware. Continue the official harness tests with synthetic passages and isolated profiles. Use `./ops/verify kavita-contract --wordperch --same-origin-replacement` for stock Kavita replacement. For continuous web and TV playback use `./ops/verify kavita-contract --wordperch`. Tailscale Serve denied an additional disposable route on the available host. The second-client Serve and independent sidecar enrollment checks need an authorized host. [Remaining adoption probes](WP-01-ADOPTION.md)

The hosted [rate-limit run](https://github.com/StevenBuglione/wordperch/actions/runs/47929171063) failed in the Android job during Gradle Kotlin plugin resolution. The local JVM check and succeeding hosted [subpath](https://github.com/StevenBuglione/wordperch/actions/runs/47929617271) and [invitation](https://github.com/StevenBuglione/wordperch/actions/runs/47930136894) runs passed. The hosted workflow covers compatibility builds and JVM tests. The disposable stock Kavita and Chromium cases are run separately. Hosted Linux, Android and iOS passed through the [server restart fixture commit](https://github.com/StevenBuglione/wordperch/actions/runs/47931926754).

Latest local verification for the current browser/server slice used the rebuilt development image, both loopback Compose modes, stock Kavita with Chromium, KMP parity, JVM tests, the generated API contract, and V1 ZIP inventory. The latest client baseline checks count 139 TypeScript tests, 44 Python gateway tests and three fixture tests. The current application build still reports a Vite chunk-size warning. [Hosted compatibility builds](https://github.com/StevenBuglione/wordperch/actions?query=branch%3Av2.0)


The December 7 branch regression reverified same-origin replacement and exact bookmark recovery using two stock Kavita instances, authenticated browser reading evidence, and scoped TV position updates. The development image passed clean external-library and managed-library Compose smoke tests. The first ordered-display commit had a TypeScript ref initialization error in hosted Linux and iOS. The immediate local-provider commit corrected it, and Linux, Android and iOS passed together. [Hosted run](https://github.com/StevenBuglione/wordperch/actions/runs/47942326457)

The [qualification preflight commit](https://github.com/StevenBuglione/wordperch/actions/runs/47943563244) passed hosted Linux, Android and iOS. An earlier job failed to resolve the Kotlin plugin. Local JVM verification passed.

The final local branch regression passed the stock same-origin replacement, upstream subpath, private CA, generated Kotlin/JS anchor suite, and both loopback Compose modes. The [metadata build on GitHub](https://github.com/StevenBuglione/wordperch/actions/runs/47944611959) passed Linux and iOS on its first attempt. Hosted Android initially failed before compilation while resolving the pinned Kotlin plugin. The local APK build passed. The hosted job was retried.

## December 11: Offline reading sent back, and the API contract (C3, release items)

**Offline (C3).**
- A saved book keeps the place read on the device. A place saved while the server can't be reached is marked unsent (`SavedBook.placeUnsent`).
- When the server answers again (at sign-in or app start, on Try again, every 30 seconds while a book is open, or from Settings › Library and server › Send now), the device sends its waiting notes, then its unsent places.
- A place is sent when nobody moved the book since, or when it is further in the book than the server's place. Otherwise the further place wins and the saved copy opens there (`placeToSend`, covered by `SavedPlacesTest`).
- A device opened without the server finds out who the reader is before sending.
- Offline Home now:
  - counts the notes waiting to go to the server
  - reloads by itself when the server comes back, so one Try again is enough
  - on a phone, keeps a Settings button
- Settings shows "Waiting to go to your server" with how many notes and reading places are waiting.
- The browser's service worker (`sw.js`) now keeps a copy of the app's own files: never the API, never a book. A browser therefore opens WordPerch and the books saved in it while the server can't be reached. Files named by their content are served from the copy; everything else comes from the server when it answers.
- Skeletons already waited 300 ms (`afterAMoment`).

**Verified:**
- **Phone emulator against the sample server:**
  1. Saved The Lantern Keeper, cut the connection and relaunched. Offline Home listed the book.
  2. Read from Chapter 5 into Chapter 6 and saved a note, with the server unreachable.
  3. Reconnected with one Try again. The server had the Chapter 6 place (revision 2, saved by this device) and exactly one copy of the note.
  4. A second run counted "1 note waiting" offline, then delivered it once.
  5. Settings › Send now, after an offline start, delivered the place (revision 3) and cleared the row.
- **Headless Chromium against the sample server:**
  - Saved the book.
  - Went offline and reloaded. The app opened from the worker's copy and listed the saved book.
  - Opened it at Chapter 6.

**Not verified:** a browser that has never been online since this build. The worker's copy is made on the first visit after it.

**API contract.**
- `contracts/v2/setup.openapi.json` now lists every route the server answers, including the plugin routes, and nothing it doesn't.
- About 54 schemas were added and 16 corrected to match the server's types.
- `ContractCoverageTest` keeps both true. It enumerates Ktor's routes with a plugin host loaded and compares them with the contract both ways. It also checks each schema's properties, and which of them are required, against the server class of the same name.

**Test runs:** server 135 passed, 0 failed; UI 22 passed, 0 failed.
