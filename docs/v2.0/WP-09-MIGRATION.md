# Import an existing WordPerch 1.x archive

Back up the [target installation](WP-10-OPERATIONS.md) first. Use a copy of each source ZIP. Build the Kotlin CLI with `./gradlew :services:server:installDist`. Its executable is `services/server/build/install/wordperch/bin/wordperch`.

## Reviewed bookmarks

Use an operator-approved copy of a V1 NAS snapshot. Run `wordperch legacy dry-run <snapshot.zip>` to inventory the archive and find a record with `reanchor_review_required`. Prepare the same EPUB edition in the target v2 reader. The target edition fingerprint must match the V1 record. Compare the original reader position with the canonical section and record an exact excerpt starting at the intended UTF-16 offset.

The operator selects one v2 reader, the prepared edition, the resource, the exact excerpt and the expected current bookmark revision. Use `0` when the reader has no bookmark for the edition. The review JSON has `archiveSha256`, `record`, `reader`, `edition`, `href`, `offset`, `quote` and `expectedRevision` fields. Keep this file private because it contains an excerpt.

Run `wordperch legacy apply-bookmark <snapshot.zip> <review.json>` with the **target** installation's state directory. A matching quote creates one bookmark and one receipt. A rerun of the same review returns the original receipt. Changed mappings, stale bookmarks, different archives, invalid UTF-16 anchors and coarse positions are rejected. The command leaves the source ZIP intact. It records a bookmark only. Confirmed reading, other legacy data and runtime cutover have their own migration paths.

`./ops/verify legacy-inventory` uses the installed server CLI against generated V1 NAS archives. It checks the target reader receives the exact bookmark, replay creates no duplicates, a substituted reader fails and the V1 archive hash remains stable.

## Reviewed structured notes

For a known structured note ID from a V1 staged export, provide a review JSON containing `archiveSha256`, `note`, `reader`, `edition`, `href` and `offset`. Run `wordperch legacy apply-note <snapshot.zip> <review.json>` against the target installation. Prepare the original edition and select the exact UTF-16 position of the V1 quote. The import checks the EPUB fingerprint, quote and revision chain, then adds a private note with its heading, reflections, source and editable history. Full original revision payloads are retained in the receipt, including structured blocks. Identical replay returns the same note ID. A different mapping for the same archive and note is refused.

The installed CLI test verified two revisions with the original structured data, duplicate and substituted-review rejection, and a stable archive hash. A JVM test verified editing and restoring a nonempty first revision in the normal note history.

## Markdown notes, boards, recordings and reconciliation

Run `wordperch legacy apply-assets <snapshot.zip> <review.json>` (where `review.json` provides `archiveSha256` and `reader`) to migrate Markdown-only vault notes (`Vault/Wordperch Notes/*.md`), saved TV boards (`tv_boards` with SHA-256 verified binary assets in `legacy-boards/`), and queued dictation recordings (`dictations` with SHA-256 verified PCM blobs in `legacy-recordings/`). Duplicate Markdown files sharing the same `wordperch_id` are quarantined as `conflict_quarantined` rather than silently overwriting the imported copy. Reruns are strictly idempotent and reject a substituted reader.

Run `wordperch legacy reconcile <snapshot.zip>` against the target state directory to compare every counted V1 input (`bookmarks`, `structured_notes`, `markdown_notes`, `boards`, `recordings`, and ephemeral `display_drafts`) to its disposition (`imported`, `quarantined`, `pendingReview`, `expired`, `unaccounted`).

For device-local pending IndexedDB exports (`web.json`, `iphone.json`), run `wordperch legacy apply-outbox <device-export.json> <review.json>` (where `review.json` provides `origin`, `reader` and `payloadSha256`) to store verified per-origin pending checkpoints, note drafts and pending recording references idempotently under `legacy_client_outbox`. `./ops/verify migration` (and `./ops/verify legacy-inventory`) verifies sparse and populated snapshots, conflict quarantine, zero-unaccounted reconciliation, per-origin device outbox import, and online backup/restore of all migrated records.

## Rehearse a cutover

With Docker available, run `python3 -I tests/integration/migration_cutover_rehearsal.py` after building the server and web distribution. It uses disposable Kavita and WordPerch instances. The test applies reviewed imports, reconciles records, restores a backup into a new state directory, then checks bookmark and note history through the reader API and boards through the paired display API. It verifies that another reader has no access.
