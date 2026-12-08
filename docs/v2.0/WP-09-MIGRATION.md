# Reviewed V1 bookmark migration

Use an operator-approved copy of a V1 NAS snapshot. Run `wordperch legacy dry-run <snapshot.zip>` to inventory the archive and find a record with `reanchor_review_required`. Prepare the same EPUB edition in the target v2 reader. The target edition fingerprint must match the V1 record. Compare the original reader position with the canonical section and record an exact excerpt starting at the intended UTF-16 offset.

The operator selects one v2 reader, the prepared edition, the resource, the exact excerpt and the expected current bookmark revision. Use `0` when the reader has no bookmark for the edition. The review JSON has `archiveSha256`, `record`, `reader`, `edition`, `href`, `offset`, `quote` and `expectedRevision` fields. Keep this file private because it contains an excerpt.

Run `wordperch legacy apply-bookmark <snapshot.zip> <review.json>` with the **target** installation's state directory. A matching quote creates one bookmark and one receipt. A rerun of the same review returns the original receipt. Changed mappings, stale bookmarks, different archives, invalid UTF-16 anchors and coarse positions are rejected. The command leaves the source ZIP intact. It records a bookmark only. Confirmed reading, other legacy data and runtime cutover have their own migration paths.

`./ops/verify legacy-inventory` uses the installed server CLI against generated V1 NAS archives. It checks the target reader receives the exact bookmark, replay creates no duplicates, a substituted reader fails and the V1 archive hash remains stable.

## Reviewed structured notes

For a known structured note ID from a V1 staged export, provide a review JSON containing `archiveSha256`, `note`, `reader`, `edition`, `href` and `offset`. Run `wordperch legacy apply-note <snapshot.zip> <review.json>` against the target installation. Prepare the original edition and select the exact UTF-16 position of the V1 quote. The import checks the EPUB fingerprint, quote and revision chain, then adds a private note with its heading, reflections, source and editable history. Full original revision payloads are retained in the receipt, including structured blocks. Identical replay returns the same note ID. A different mapping for the same archive and note is refused.

The installed CLI test verified two revisions with the original structured data, duplicate and substituted-review rejection, and a stable archive hash. A JVM test verified editing and restoring a nonempty first revision in the normal note history. Markdown-only notes, conflicting histories, boards, recordings and cross-archive reconciliation still require separate migration paths.
