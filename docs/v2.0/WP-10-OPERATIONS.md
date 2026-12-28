# Back up and restore WordPerch

Run the installed WordPerch CLI with the same state and asset environment as the live service. Choose a writable parent and a new snapshot directory.

```sh
wordperch backup create /backups/wordperch-2026-12-07
wordperch backup verify /backups/wordperch-2026-12-07
wordperch backup restore /backups/wordperch-2026-12-07 /recovery/state
```

Create copies a consistent SQLite snapshot using the online backup API. The manifest records schema, byte size, SHA-256 digest and capture time. Verify checks the digest, schema and SQLite integrity and foreign keys. Restore requires a new destination, verifies again before publication and invalidates old browser and display sessions. Pending study jobs require review before resubmission. The source server and its newer writes remain available. Use the normal owner recovery command against the restored state.

Run `python3 tests/integration/database_backup.py` after building the server ([Rust development](../contributing/rust.md)). The installed CLI retained a write before the backup boundary, excluded a later write and refused a corrupted or existing destination. A restore drops sign-ins, so the restored installation needs a fresh owner session while the original session still works on the source.

For a snapshot with the original EPUBs already imported by WordPerch (original PDFs are stored and covered the same way, see [PDF reading](platform/pdf-reading.md)), use `wordperch backup create-with-originals /backups/wordperch-with-books`. Verification and restore use the same commands shown above. The snapshot lists the exact original digests referenced by the captured database. It rejects missing or damaged EPUBs and skips unreferenced cache files. For this format, point both `WORDPERCH_STATE_DIR` and `WORDPERCH_ASSETS_DIR` at the restored directory, or copy its verified `originals/` folder into the restored assets volume before startup. Restore the encryption key from separate operator-managed storage.

The installed CLI test verified matched database and EPUB bytes, ignored an unreferenced file, and refused an altered or missing original without publishing a destination. Use the SQLite-only format if original books can be recovered from Kavita separately.

The server also makes this backup with originals by itself every night, and the owner can start one with **Back up now**. They go to `WORDPERCH_BACKUP_DIR`, which defaults to `<state>/backups`. See [server jobs](SERVER_JOBS.md) for when it runs and what it keeps. That folder is on the same disk as the library unless you move it, so keep a copy somewhere else too.

## Restore from the app

On a phone, the owner opens **Jobs → Backups**, picks a backup and chooses **Restore this backup**. Only a signed-in owner can do this. An API key can't.

1. The server backs up what it has now. If that fails, nothing else happens.
2. It checks the chosen backup and prepares a complete copy of the state beside the live one. Readers carry on meanwhile. What they change after step 1 isn't in the backup made in step 1.
3. It restarts in place, swaps the prepared copy in and starts from it.
4. If any step fails, or the restored database can't start, the previous data goes back and the page says so in plain words. A power cut between steps ends the same way: the next start finishes the swap or undoes it.

Unlike `wordperch backup restore`, this keeps everyone signed in, paired TVs paired and alerts arriving. Signed-in devices keep their names, and a device someone signed out stays signed out. The account linked for administration and the devices it trusts stay as they are today, so trust removed since the backup doesn't come back. A device still waiting for approval asks again. A reader who isn't in the backup is signed out, and so is any owner session their device opened. The owner's sign-in stays today's if the backup has no owner. Everything else returns to the backup. The job queue starts empty.

**Access that was taken away stays away.** The server compares today's database with the backup and keeps the stricter of the two:

- An API key, agent token or reading-app password that was revoked stays revoked, and so does one that was deleted with its reader's profile.
- A passkey that was removed stays removed, whether its reader removed it or it went when they used their recovery code.
- An agent token that may only read in either one may only read afterwards. Its reader can let it make changes again.
- A reader keeps the smaller set of libraries, downloads, uploads, metadata edits, AI use and request limits. A reading app and an API key reach only what their reader may, so they narrow with it. A key's own scopes and libraries never change after it's made.
- Group rules for single sign-on are today's, each narrowed by the backup's rule for the same group. If the server has no group rules today, the backup's return.
- Who may listen to music, who may watch films and who may edit shared book details is exactly as it is today. These lists don't record when somebody was taken off, so the narrower of the two couldn't be undone. An admin who was taken off the films isn't let in again by a backup from before the films.
- A book that its library has refused someone since doesn't open for them offline.
- A shared book that its reader has made private since stays private to them, also after going back to an older version. If the backup had it joined with another book, it's taken apart again. A book that is private in the backup is private again.
- What a reader closed since stays closed: a collection they no longer share or have deleted isn't shared, and a book they keep from AI, or a title they keep off the TV, stays that way.
- A consent they withdrew stays withdrawn: to an AI service, to a reading voice, to talking with an assistant and to spending with their own key. So does one whose terms have changed since. The lower spending limit counts. An admin's agreement to ask an outside source follows the same rule.
- AI settings that limit what may be used, and "Keep notes" when it's off, stay as strict as the stricter side.
- An automation that was paused, deleted or pointed elsewhere since comes back paused, and one that sends less today sends no more afterwards. A plugin a reader turned off stays off.
- A helper that was paused or deleted since comes back paused, one taken off the TV stays off it, and one that may send fewer messages today sends no more afterwards. Helpers an admin turned off, for one reader or for everybody, stay off.
- A link between two books that a reader removed from their Notebook stays removed, and WordPerch doesn't make it again. If it was made after the backup, that is still remembered as long as both pages are in the backup.
- A book that was given back or recalled isn't lent again, and a loan ends on the earlier of the two days.
- What an admin closed for others since stays closed: covers on the sign-in page, lending, readers' own AI accounts, the account that runs ChatGPT for the server, trying plugins that nobody has reviewed, an outside source and a library that is turned off.
- Single sign-on that was removed stays removed. If it uses another provider today, today's stays. With the same provider, only groups that both sides let in may sign in. Where they have none in common, today's readers' groups count and nobody becomes an admin through a group. An outside account that was unlinked from a reader stays unlinked, and so does an email that was taken away.

Every other setting of the server follows the backup, such as its name and how much space books kept offline may use. The plugins return as the backup had them, also one that was turned off since.

A book, unlike a collection, that was deleted since comes back the way it was shared in the backup.

After a restore is undone, what was shared or allowed after the backup may need sharing or allowing again, because the server can't tell whether a person closed it or the restore did. The page says so before the owner confirms.

All of this is about people both have. On a new, empty server the backup's own access returns.

The server remembers keys, passkeys and read-only tokens that the restored backup never had, so restoring another backup later doesn't revive them either. Undoing a restore brings back reader permissions and group rules as they were before it. A profile deleted or a passkey removed by a build older than this one left no record, so those return. If the server can't read part of what was taken away, it keeps the rest, the restore goes on, and the finished page says so. If it can't read today's sign-ins, it restores nothing and keeps what it had.

**Passwords go back.** They return to the backup with their recovery codes. The page names the people whose password is different, and those with a passkey that stays removed, before the owner confirms and again when the restore is done. Someone without a passkey signs in with the password from the backup or its recovery code. The owner stays signed in, and `wordperch admin recover` still works on the server itself. If a password was changed because someone else knew it, it needs changing again.

**A copy kept elsewhere** comes back the same way. The server fetches it and checks it first, then follows the steps above. See [backup copies in S3 storage](platform/backup-storage.md#setting-it-up-copying-and-restoring).

Use the command line when the live database is too damaged for the server to start or back up.

## What the server tells its owner

The server looks after itself every five minutes and lists what needs the owner under **Needs you**:

| Alert | Raised when |
| --- | --- |
| The last backup didn't finish | The newest backup failed and none has worked since |
| No backup for three days | Nightly backups are on and none has worked for three days |
| Backups aren't being copied | The [storage](platform/backup-storage.md) refused the key or is full, or copying has failed for a day |
| A backup copy is gone | A copy the server had checked is no longer in the storage. It clears after a week. |
| The server is nearly full | The disk with the state is at least 90% full. It clears under 88%. |
| A library isn't answering | Three checks in a row failed over at least 15 minutes |
| A plugin is waiting | A plugin or its update needs the owner's approval |
| A newer WordPerch is available | The daily check found a newer version |

Each new alert also goes once to the inbox of the reading account linked for administration, and to its devices with notifications on. Without a linked account, alerts show only under **Needs you**.

An alert goes away when its cause does. **Not now** hides one for three days.

Once a day the server asks GitHub's public list of WordPerch releases whether a newer version exists. The request carries nothing about the installation, only the generic name `wordperch`. GitHub sees the internet address it comes from, as with any request. `WORDPERCH_UPDATE_CHECK=off` stops it, and `WORDPERCH_UPDATE_URL` points it at a mirror with the same format. The server never updates itself. **Your server → Updates** says that a newer version is out and that the person who installed the server updates it. The exact steps for this kind of install are in **Advanced → Server details**, and only while there is a newer version.

Back up the encryption key separately. Keep the original Kavita media and configuration, additional assets and recovery credentials available. A WordPerch snapshot alone cannot rebuild those services. See the [development install](../../deploy/README.md) for volume and transport details.

## Recover on a second host

A whole recovery needs six separate pieces. Each backup format leaves out something the others carry:

| Piece | Contains | Omits |
| --- | --- | --- |
| `wordperch backup create` | A consistent SQLite copy and a manifest with schema, size, SHA-256 digest and capture time | Book files, also those of books people added to WordPerch themselves, the encryption key, plugins, cached assets such as covers, server settings, the server and reader build, and everything in Kavita |
| `wordperch backup create-with-originals` | The same copy plus every original EPUB the database references, each checked against its digest | The encryption key, unreferenced cache files, plugins, server settings, the build and Kavita |
| Household `backup` snapshots | The database, all of `assets/` and `plugins/`, the matching key and the build number | The numbered build itself (it stays in `releases/`), `server.env`, `tv-address`, `iphone.json`, signing keys and Kavita. They sit on the same disk and `household restore` restores in place only. |
| The installation key | The Tink keyset that seals each reader's stored Kavita key, the Web Push signing key and catalog cursors | Everything else |
| Kavita's config volume, taken while Kavita is stopped | `kavita.db` with accounts, auth keys, libraries, grants, progress and the install ID, plus `appsettings.json` with its token key and port, covers and logs | The book files and the program |
| Kavita's media and program | The library folders at their original absolute paths, and the pinned image or its `/kavita` program files | Kavita's state |

`wordperch backup restore` always drops owner, reader and display sessions, the names of signed-in devices, the account linked for administration and its trusted devices, pending pairings, voice bookmark turns, shared-reading receipts and local provider grants. It also pauses metadata schedules and holds queued study and metadata jobs for review. The owner runs `wordperch admin recover`, then links their reading account again. Readers sign in again with their Kavita keys and need no new invitation. Displays pair again. It has no live database to compare with, so **a key or app password revoked after the backup works again**. Revoke it again.

It also says which plugins the backup used. They come back from the server's own shelf at the next start, without internet. If this server doesn't have one of them, the restore still finishes and names what to install under **Plugins**, where it's listed first with its settings kept. See [After a restore](platform/plugin-marketplace.md#after-a-restore). The address and keys of S3 storage are never in a backup, so nothing is copied until you set it up again. **Backups** says so and offers it.

[`tests/integration/offhost_restore.py`](../../tests/integration/offhost_restore.py) rehearses all of this with synthetic content:

```sh
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
tools/dev/flutter-reader
python3 -I tests/integration/offhost_restore.py rehearse --host NAME
```

`NAME` is a machine in the private inventory that `tools/dev/remote` reads. The command holds that machine's lock. The source side runs the pinned Kavita in Docker with two separate fixture libraries, and the built server with an owner, two invited readers and a third Kavita account that was never invited. Each reader has a position, a note and a bookmark, and one reader has a paired display. The script takes a verified `create-with-originals` snapshot and then writes one more bookmark after the snapshot. It stops Kavita and archives its config volume, media and program files, and copies the key and build separately. Everything goes with rsync over SSH into a new private directory on the target. The target needs Python 3.12 and no root, Docker or internet. A Rust build from a Nix shell links against the Nix store, so the target needs the same store paths. To rehearse with what people install instead, unpack a release and name its folder with `--release`. The script's own help says how. Kavita and WordPerch bind to loopback only. The script prints a JSON report and removes the directory afterwards.

On the target it checks:
- every file of the recovery set against its digest;
- SQLite integrity, foreign keys and every original's digest;
- Kavita's install ID, series and chapter files, each reader's library grant and each reader's download;
- that old sessions and the old display are refused;
- the same reader IDs on sign-in, each reader seeing only their own library and no access to the other reader's books;
- that the uninvited account is still refused;
- positions, notes, bookmarks and served EPUB bytes equal to the source, with the bookmark written after the snapshot absent;
- a new display pairing that sees the reader's bookmarks, and new writes being accepted.

It then damages copies of the set to show how an incomplete backup fails.

### Rehearsal of December 27, 2026

The whole recovery again, with the Rust server as people install it: the release bundle of build 295 (`6cff06eb7`), unpacked and unchanged.

| | Source | Target |
| --- | --- | --- |
| Host | NixOS 26.11, kernel 6.18, x86_64, 24 cores | Ubuntu 24.04.4, kernel 6.8, x86_64, 16 cores, 31 GB |
| WordPerch | 0.1.0, build 295, schema 160 | The same bundle, schema 160 after restore |
| Kavita | 0.9.1.4, pinned image `sha256:31181a32…` in Docker 29.9 | 0.9.1.4, the same image's program files run without Docker |

The recovery set was 11 files and 769 MB, and took 7.9 seconds to copy on the local network. From the copied set to the last check, recovery took 8.4 seconds: Kavita was ready after 5.1 s and WordPerch after 7.9 s. Every check above passed, and the target directory was removed afterwards. The damaged and incomplete sets were refused as in December's first rehearsal below, with the same messages.

What happened without the right key:

- **The key is missing.** The server starts and readers can sign in, but asking for their place in a book answers `reader_unavailable`, and connecting Kavita again is refused the same way. Their places are still in the database.
- **A different key.** Readers can sign in, and their places are still in the database. Until they connect Kavita again, their books answer `sign_in_required`. After that their places are back.
- **The right key comes back later.** A reader who changed nothing in between gets in at once. One who connected Kavita again under the other key has to do it once more, and then has their place too.

The same rehearsal with build 292 found that nobody could connect Kavita again under a different key. That is fixed in build 295.

### Rehearsal of December 13, 2026

This one ran the retired Kotlin server.

| | Source | Target |
| --- | --- | --- |
| Host | NixOS 26.11, kernel 6.18, x86_64, 24 cores | Ubuntu 24.04.3, kernel 6.8, x86_64, 4 cores, 7.6 GB |
| WordPerch | 0.1.0 at `834ac5d`, schema 51 | The same build, schema 51 after restore |
| Kavita | 0.9.1.4, pinned image `sha256:31181a32…` in Docker 29.9 | 0.9.1.4, the same image's program files run without Docker |

The recovery set was 11 files and 468 MB, and the transfer took 6.8 seconds on the local network. On the target, recovery took 71.4 seconds from the copied set to every check passing:
- 1.2 s to check the set's digests;
- 5.0 s to restore Kavita's files;
- 36.5 s until Kavita was ready, including its startup migrations;
- 48.8 s until Kavita was verified;
- 54.0 s until the snapshot was verified and restored into a new state directory;
- 63.1 s until WordPerch was ready;
- 71.4 s until readers, notes, bookmarks, positions and the display were verified.

Every check above passed. The target directory was removed afterwards.

How an incomplete backup failed:

| Missing or damaged | Result |
| --- | --- |
| An original EPUB is missing | `backup verify` and `backup restore` exit 1 with "A referenced original EPUB is missing", and no destination is created |
| An original EPUB is altered | Both exit 1 with "does not match its edition digest", and no destination is created |
| The database is truncated | Both exit 1 with "does not match its checksum manifest", and no destination is created |
| The manifest is missing | Both exit 1 with "must contain a regular database and manifest", and no destination is created |
| The Kavita media archive is missing | The recovery-set check refuses it before anything is restored |
| The installation key is missing | The server starts but reports no library, and readers get `reader_unavailable`. Its log says the key is missing, and it doesn't make a new one because the database holds sealed data. Only the household launcher refuses to start without a key, so check that the key is present before you start. |
| A different key | Readers sign in with their WordPerch accounts and connect Kavita again, which seals their key anew. Their restored positions are intact. From the code, not tested here: the Web Push signing key cannot be unsealed, and background work for a reader fails until that reader connects Kavita. Restore the matching key. |

**Limits.** The target account had no Docker access, so Kavita ran from the pinned image's program files with its restored config. Only the port and a loopback-only bind changed in `appsettings.json`. The source container mounted the media at the path the target would use, as a Docker recovery mounts it where it was before. Moving the media instead, by changing a library's folder and scanning, kept series IDs in a separate check, but Kavita added a new chapter for the new path and kept the old one. Keep Kavita's media path when you recover. The rehearsal used the portable `create-with-originals` format, not a household snapshot, and synthetic books and accounts only. Browser and device clients were checked through the same HTTP API they use, not with a browser.

## Upgrade and rehearse rollback

WordPerch builds from source. Keep the current image and a verified backup before upgrading. Build the candidate from the intended Git commit using the [deployment guide](../../deploy/README.md). Run the rollback drill on disposable volumes first. If you need to roll back a live installation, follow [Roll back and keep later writes](#roll-back-and-keep-later-writes).

`./tools/verify upgrade-restore <previous-image> <candidate-image>` runs a disposable old-image install, takes an online snapshot, migrates the live volume, and verifies the owner session and a new recovery. It restores the earlier snapshot into a separate volume, starts the old image, verifies that newer sessions cannot access it and reopens the newer installation to check that its accepted changes remain intact. The first drill passed from SQLite schema 16 to 20. It used two local amd64 images and distinct fixture volumes. Interrupted upgrades, a full disk and replaying later writes are covered below. A second host is covered in [Recover on a second host](#recover-on-a-second-host).

With a restored or freshly built local image, `WORDPERCH_TEST_MANAGED_RESTORE=1 ./tools/verify install --library managed --ingress private-https` also rehearses stock Kavita configuration recovery. It stops the disposable upstream, snapshots its config, restores the archive to a new volume, reuses the pinned image and keeps the original config separate. Two fresh Chromium sessions opened their distinct libraries and resumed the WordPerch bookmarks using their original Kavita keys. The local archive-to-health drill took 5.9 seconds with a small synthetic library and an image already present. Recover original media separately.

### What an upgrade keeps

[continuity.rs](../../crates/store/tests/continuity.rs) runs with `tools/dev/cargo nextest run -p wordperch-store`. It starts a synthetic two-reader library at schema 1 and applies every migration one at a time, through the newest. Each piece of reader data is written on the first schema that could hold it. Some are changed again after later upgrades. After every step it reads back the readers, books and editions, reading places with their save time and device, confirmed coverage, notes, highlights and note revisions, study notes, book marks, ratings, bookmarks, finished books, offline drafts, study state, flashcard reviews, and vault keys, entries and audit. Each must match what was there before that migration. The server then opens the result without further changes.

The same library is backed up and restored at the newest schema with `backup create`, `verify` and `restore`. Everything above reads back the same. A restore always drops sign-ins, display pairings and other sessions, as well as flashcard grades still queued. It gives each review row a new ID, so a device cannot replay a grade it made against the old server. Review dates and streaks stay.

**An older build refuses a newer database.** A build stops at startup if the database has a migration it does not know: "This database is at schema 55, made by a newer WordPerch. This build reads schema 54 at most. Nothing was changed." `backup restore` refuses a newer snapshot the same way, and leaves no destination folder. The test checks that every table is unchanged after the refusal, and that the newer build still opens the database. To go back to an earlier build, restore a backup from before the upgrade with that build, as `tools/release/household restore` does. Keep the newer state for reconciliation.

The walk also checks the rest of what a household keeps: the installation and its audit, the library connection, invitations, permissions and sign-in identities, preferences, questions asked, feedback and replies, the inbox, push devices, note suggestions, chapter completions, Intelligence preferences, metadata edits, schedules and runs, plugins and their storage, server settings, vault sync records, imported legacy notes, boards, recordings and receipts, work aliases and link decisions, and reading app passwords and downloads. `every_table_is_checked_or_says_why_not` fails when a migration adds a table that is neither checked nor listed with a reason. The reasons are sessions, receipts for retried requests, text and search indexes rebuilt from books and notes, live TV state, work in flight and the library catalog copy.

**Limits.** A database that a newer build has upgraded cannot be used by the older build. To keep writes made since the backup through a rollback, see [Roll back and keep later writes](#roll-back-and-keep-later-writes). Saves from two devices after a reconnect were checked in [#9](https://github.com/StevenBuglione/wordperch/issues/9). Recovery on a second host is under [Recover on a second host](#recover-on-a-second-host).

### When an upgrade is interrupted

Before it applies a migration, the server copies its database to `wordperch.before-upgrade.sqlite3` in the state folder. It removes the copy once the upgrade finishes. Readers can write only after the upgrade, so the copy holds every write. If a start finds the copy, the previous upgrade stopped partway: power was lost, the process was killed or the disk filled. The server puts the copy back and runs the upgrade again. Keep free space for one more copy of the database during an upgrade.

[interrupted.rs](../../crates/store/tests/interrupted.rs) kills the server at the end of every migration, after the migration's work and before its commit. V8, V33 and V55 commit their own work, so it also kills them after their first statement and just before they commit. A normal start must then finish at the newest schema, with no failed migration, no copy left and the reader's data unchanged. Without the copy, a kill after V33 or V55 had committed, but before the runner recorded it, would leave a database that no start could upgrade.

If an upgrade fails with an error rather than an interruption, the copy stays and the database keeps its earlier schema. The earlier build can still start on it. The household updater stops before it switches builds if the disk lacks room for three copies of the data: a trial snapshot, its rehearsal copy and the snapshot taken while the service is stopped. A restore checks for room for two copies first. A disk that fills during a copy leaves the live data in place and publishes no snapshot. If the build was already switched, the service restarts on the earlier build.

### Rehearsal with two versions

On December 26 and 27, 2026, updates were tried there and back on throwaway virtual machines, for [#80](https://github.com/StevenBuglione/wordperch/issues/80). `server_manager.py --mixed-only` repeats it with any two bundles. It was run from build 273 to a build of the 285 round, from the released build 286 to an early build of the 288 round, from build 287 to a later build of that round (0e68d905e), from the released build 288 (ec5520066) to the 289 round (aeba49570), in a shorter run from 288 to the 290 round, and from the released build 290 (faeb7f0af) to the released build 291 (7c62f132d), all on Debian 12. No data was lost in any of them.

| What was tried | What happened |
| --- | --- |
| An old app on the updated server, already open and opened again | It worked, and sent what somebody wrote while the server was away. |
| A new app on the server that had gone back | It worked, already open and opened again. |
| The computer lost its network for 30 seconds during the update | The update finished. |
| Going back from the 285 round to 273 | All 17 things written since came back. Nothing was left out. |
| Going back from the 288 round to 286 | All 24 things that 286 has a place for came back: a reading place, the open copy of a book, Notebook pages, an inbox message, a film's place and marks, and dates on the home page. The answer named the helper, its history and its reader's settings as left out. They stay in the kept file. |
| Going back from the 288 round to 287 | 28 of the 30 things written since came back, among them a helper with its history and settings. The answer named what 287 has no place for: an AI account that may still be open at its provider, what a helper put in a collection, and what the helper waits for. They stay in the kept file. |
| Going back from the 289 round to 288 | 35 of the 37 things written since came back, among them a finished book and the notes on two books. The answer named the other two: a link between lines on two books, and one the reader had removed. 288 has no place for them. They stay in the kept file. |
| Updating to 289 again after that | The two links weren't there by themselves. `wordperch backup import-writes` with the kept file brought both back, and the removed one stayed removed. |
| The same from 288 to a build of the 290 round (78e4e4fe9), back, and to it again | The second update brought them back by itself, and its answer said "2 things the version before had no place for are back: notes on two books that belong together." The removed link stayed removed. It was the second of the two things, although nobody sees it again, so later builds count only what can be seen. Adding the kept file after that changed nothing. |
| From 289 (af78cf2d7) to 290 (faeb7f0af), back, and to it again | No data was lost, but three things went wrong on 289 after going back. The Helpers page failed as a whole, because 289 didn't know what a diary does. A book first opened in 290 didn't open. The details somebody had chosen from a source 289 didn't have were left out, and the next update didn't return them. 291 fixes all three. |
| From 290 to 291 (aca1ce8d6), back, and to it again | The diary, a paused helper, a finished book and the places in a book and a recording were whole. An EPUB, a PDF and a recording first opened in 291 opened in 290 with the same text and sound, and search found them. The answer named four things: a project, its chat, the start of a new reading and the chosen details. All four came back by themselves with the second update. |
| From 289 to 291, back, and to it again | The same. The chapter names of the EPUB, the PDF and the recording and the EPUB's cover were compared too. The answer also named the diary, which 289 can't read, and the Helpers page showed the other helper. The second update returned the diary with what it had done, and it was on. |
| The whole run from 290 to 291 (7c62f132d), with both apps, no network and a full disk | It passed in all parts. The update finished without a network. The 290 app went on with the 291 server, and the 291 app with the 290 server after going back, each already open and opened again. All 49 changes that 290 has a place for came back, and the second update brought the other four. The 291 app hides projects on 290, which doesn't have them. |
| Adding the same writes again | Nothing changed. |
| From build 291 (aca1ce8d6) to 292 (d37564455), back, and to 292 again, two versions with the same database | Two readers' places, the notes, the highlights and every sign-in stayed through all three moves. Nobody had to sign in again. A phone that left a server that was away and came back was listed once on 292, and still once after going back. 291 doesn't know this yet: a phone that did the same there was listed twice, and stayed so on 292 until the extra row was signed out. A phone listed anew this way loses the name its reader had given it. A script made the calls the apps make, without an app or a browser. |
| From build 294 (20d521ac4) to the 295 round (6cff06eb7), back, and to it again, with two new database changes | Both readers' places, the notes, the highlights, every sign-in and the stored provider keys stayed. All seven things written on 295 came along to 294. A message written on 295 showed on 294 in its English words, and in Spanish again after the second update. A phone that left and came back kept its name on 295. With another key file and then the right one again, the earlier keys opened. Two things changed with the way back: a provider key linked on 295 was again what it was before the update, and a phone's notifications came in English, because 294 speaks nothing else. They stayed so after the second update until the phone's app registered again, which it does whenever it starts. A made-up push service in the machine read what it was sent. `server_manager.py --trip-only` repeats this row. |
| Too little room for the update | It was refused at once, and nothing changed. |
| The disk filled during the update | The server ended ready on the old or the new version, with everything in place. Filled while unpacking, rehearsing or stopping, it stayed on the old one. In later steps either happened, and not always the same in each run. |

While the disk was full, the server didn't answer in some steps. It answered again once there was room.

**The web reader's saved files** followed an update and the way back. `flutter_shell_update.py` uses two copies of 291's reader, the second with one visible change. After the first start, after the update and after going back, the browser showed the right copy and had saved only its files. The next start took the program from there without downloading it. The reader stayed signed in, and a setting kept in the browser was still there. It passed on December 27, 2026, in Chromium 156 and WebKit 27.2.

**A page turned less than two seconds before the app is killed can be lost.** The app saves a place about a second and a half after the last turn. When the server is silent, for example because its computer sleeps, the app waits three seconds more and then keeps the place on the phone. The book closes at once from then on, and the place is sent when the server answers.

**What this doesn't show.** The apps were the web readers from the bundles, at a phone's size in Chromium. They share their Dart code with the phone apps, but no phone took part. No plugin there had films, so the film and its marks were put into the database by hand. So were the open AI account, the links between two books, what the helper waits for and what it put in a collection. The chosen details came from a made-up source, which the server clears away at its next look-up. In the shorter trips to aca1ce8d6 no app took part. Only Debian was tried this way. The next part has the television.

### Rehearsal with a television

On December 27, 2026, a paired television and its server were updated separately, with builds 290 and 291. `server_manager.py --television OLD.apk NEW.apk` repeats it. The television was an Android TV emulator with the household app, and the server ran on a throwaway Debian 12 machine. Both apps were signed with one key made for the run. In each state the television showed Home without a new code, opened a book, and turned a page there and back.

| What was tried | What happened |
| --- | --- |
| The server moved to 291, the television stayed on 290 | It went on without a restart, and after one. |
| An app with another signature | The television refused it and kept its own. |
| The television moved to 291 | It kept its identity and its pairing. |
| The older app over the newer one | The television refused it. |
| The server went back to 290, the television stayed on 291 | It went on without a restart, and after one. |
| The server moved to 291 again | Still the same pairing. |

**The household's own television** was updated the same morning with the regular signed update. It still ran 287 while the server ran 291 for about 50 minutes and then 292 for five. It then went from 287 to 292 in place and kept its app identity and first installation date. Two minutes later it opened on Home, signed in, without asking for anything. It was asleep before the update, so nobody used 287 with the newer server by hand. Tailscale was switched off on it, so the first start said "Tailscale isn't connected". Opening the Tailscale app connected it.

### Rehearsal of the household updater

On December 27, 2026, `tools/release/household` updated a server on a throwaway Debian 12 machine that WordPerch's manager runs, from build 287 to builds made from an early 288. `server_manager.py --household-only` repeats it. After every step the server had the same identity, note, reading place and signed-in devices.

| What was tried | What happened |
| --- | --- |
| `update --dry-run` | It said what it would build. It changed nothing, asked no Mac and left the server running. With uncommitted changes in the checkout it refused. |
| The build failed | The server kept running and the phone kept its app. |
| The phone was away | The server was updated, and the log said to retry only the phone. The same command then updated only the phone, without restarting the server. |
| The phone accepted an app and still ran the old one | The updater didn't call it done. |
| Nobody waited for the update | It finished in the background, and `follow` said so. |
| The new version stopped by itself after starting | The server went back to the earlier build. The phone got nothing. |
| The updater was killed while the manager made its backup | The manager finished the update by itself. The same command then finished the phone. |
| The power was cut while the versions were switched | The server came back on the new version. The same command then finished the phone. |
| The iPhone's signing had run out | The update stopped before the server and the phone. After a renewal the same command went on. |

The last one found a fault, now fixed: an app signed with a profile that had since run out was refused each time under the same build number, even after a renewal. It's now set aside and signed again. Since then `status` and a dry run say so in the last 14 days before the signing runs out. That was tried with a stand-in for the Mac only.

**What this doesn't show.** The Mac, Apple's tools and the phone were stand-ins, so no app was signed or installed. The bundles were ready beforehand, so nothing was built in the machine. The record that the manager took this server over was written by hand. Ordinary updates do reach the real iPhone: build 290 was installed on it directly on December 27. An iPhone that is away, an interruption and a failed check were tried with the stand-ins only. The television has [its own part](#rehearsal-with-a-television).

**A broken update.** The complete run of `server_manager.py` from 286 to the early build of the 288 round passed on Debian 12 as well. The updater was killed, and the power cut, at each of nine steps of an update. Each time the update was finished or undone. Versions that couldn't start went back by themselves, and what was written on a version with a newer database was kept when going back.

### Roll back and keep later writes

An installation made with the [`wordperch` command](../../deploy/server-manager.md) does all of this by itself: a version that doesn't become ready goes back, and `wordperch rollback` brings later writes along, including the Notebook and chats. [Going back](platform/server-manager.md#going-back) lists what it leaves out. The steps below are for the household and for installs without it.

Prefer a forward fix: build and promote a higher build number. Readers keep everything they wrote, and there is nothing to reconcile. Roll back to a snapshot only when the newer build cannot be fixed in time. If the candidate fails readiness after the switch, the updater does not switch back by itself. The `before-<build>` snapshot taken while the service was stopped holds the data from just before the switch.

1. **Stop new writes.** Stop the service, or pause reading.
2. **Export what readers wrote since the snapshot.** Run this with the server's environment, while the newer data is still live:

   ```
   wordperch backup export-since <snapshot> <writes.json>
   ```

   `<snapshot>` is a `backup create` folder, a household snapshot under `backups/` or a database file. The command reads both databases read-only and migrates neither, so the newer or the earlier build can run it. It refuses a snapshot from another installation and an existing output file. It writes `writes.json` owner-only. The file lists places, confirmed coverage, notes and highlights with their revisions, offline drafts, bookmarks, book marks, ratings, finished books, study notes, study state and flashcard reviews that are new or changed since the snapshot. It also lists those that readers removed. It contains readers' notes, so keep it private and delete it once the import is verified.
3. **Restore the snapshot with its own build.** On the household, use `./tools/release/household restore <snapshot>`. Elsewhere, use `backup restore` into a new state folder with the earlier image. The newer data stays under `retained-*` or in its old folder. If you skipped step 2, run it now with `WORDPERCH_STATE_DIR` pointing at that retained `state` folder.
4. **Replay the writes.** With the restored build, run:

   ```
   wordperch backup import-writes <writes.json>
   ```

   Its summary counts what it applied, what it kept because the restored server had a newer value, what it removed and what it skipped. For each thing a reader changed on both servers, the version saved later wins. A place compares save time then revision, a note compares its update time then revision, and study state and flashcard reviews compare their revision. A removal applies only where the row is still exactly as it was in the snapshot. Rows for a reader, book or edition the restored server does not know are skipped and named. Connect or rescan the library, then run the import again. It is safe to repeat. It refuses a file from another installation.
5. **Check before readers resume.** Confirm readiness, then check each reader's places, notes and bookmarks. Readers sign in again, and TVs pair again. Re-link vault entries changed since the snapshot, and redo preferences, inbox replies, notebook pages and Intelligence history from that time, because the file does not carry them.

`import-writes` needs a build that has the command. Builds made before December 14, 2026 do not. To roll back to one of those, restore with it and run the import with a newer build that knows the restored schema.

[writes_since.rs](../../crates/store/tests/writes_since.rs) writes after a snapshot, roll back and edit again on the restored server, then import. The test checks:

- newer edits, removals and later places are carried;
- a note edited again after the rollback keeps that edit;
- a note on a book that arrived after the snapshot is skipped and reported;
- a second import changes nothing;
- the commands refuse other installations;
- household snapshots and bare database files work like `backup create` folders.

The household tests rehearse a forward fix that keeps a write made after the previous promotion. They also show that a candidate failing readiness after the switch stays selected and leaves a verified `before-<build>` snapshot. A restore from that snapshot brings back the earlier build and data, and keeps the candidate's write in `retained-*`.
