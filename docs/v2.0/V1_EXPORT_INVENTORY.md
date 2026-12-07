# V1 export inventory

The input may come from the same owner on several devices. Ask the operator to map each source explicitly. Capture a database snapshot through SQLite's backup API and copy the vault while editing is quiesced. Preserve the source and take fixture counts before conversion. The [v1 backup code](../../server/nas_backup.py) places the database at `library.sqlite3` and Markdown under `Vault/` in a ZIP. It doesn't contain the EPUBs or prepared-edition folder.

| Source | Preserve | Reconcile on import |
| --- | --- | --- |
| SQLite `books`, `progress`, and `reader_preferences` | Record original ID, full SHA when present, partial fingerprint, v1 index/UTF-16 offset, time, WPM and settings. | Exact match needs verified source bytes. Retain rough or ambiguous bookmarks and original fields for review. |
| SQLite `widget_reading`, `widget_covers` | Visits, last use, source edition and revision. | Preserve visit/history data and rebuild derived images for the verified edition. |
| Markdown `Wordperch Notes` and `note_receipts` | Raw Markdown bytes, relative paths, stable IDs, edit checksums and operation receipts. | Same ID with divergent contents goes to review. Keep renamed and externally edited originals. |
| SQLite `structured_notes`, `structured_note_revisions`, `structured_note_receipts` | Head, actual revisions and parent IDs, original and suggested text, quote, operation IDs. | Verify that each head, predecessor and receipt points to a known record. Preserve unresolved revisions. |
| SQLite `dictations` | Metadata, queued PCM where present, status and linked receipt. | Keep pending recordings private. Import cannot dispatch them or erase the only copy. |
| SQLite `reading_conversations` | Existing stored turns as owner-private records. | Preserve provenance and apply configured history/retention choices during activation. |
| SQLite `tv_boards`, `tv_live`; prepared TV edition directory | Saved boards and BLOBs, recoverable draft/save/undo records, manifest and verified referenced assets. | Expire sessions and receiver tokens. Keep usable drafts, count incomplete packs and quarantine derived content until validated. |
| SQLite diagnostics and unrecognized tables | Count and label source names without printing personal fields. | Exclude telemetry from active content. Retain unrecognized user data in the original archive with a review disposition. |
| Browser, Even WebView, Capacitor, Perch and TV web storage | Export each origin separately. Read `pace-reader-library/books`, `flowread/files`, `wordperch-notebook/notes`, the `flowread.outbox.v*` and headset checkpoints, `wordperch.pending-epub.v*`, active book, appearance, speed, reading evidence and other reader preferences. | Resumable per-record receipts with the source origin and original edition/alias evidence. Exclude stored credentials, ephemeral relay state and diagnostic queues from portable user exports. |
| Android native preferences | TV reading outbox, position and word size. | Preserve per-device scope. Re-pair, rebuild focus history where safe and separately report pending writes. |
| User-owned EPUBs, calibre or remote OPDS | Original bytes or an explicitly authorized upstream reference. | Device-only imports remain device-only by default. Require user review when assigning remote legacy IDs to a new Kavita edition. |

Inspect the actual schema before dry-run, since v1 adds some tables lazily. WP-09 adds the export commands and reconciliation workflow. The current [synthetic variants](../../fixtures/v2/README.md) exercise that input shape. V1 server code, client store names and deployment boundaries are indexed in the [contributor handbook](../contributing/architecture.md).

## Inspect an existing snapshot

Run the local server distribution's inventory command against a copied V1 ZIP. It prints JSON to stdout and leaves the input archive and WordPerch state untouched.

```sh
./gradlew :services:server:installDist
services/server/build/install/wordperch/bin/wordperch legacy inventory /path/to/v1-snapshot.zip
./ops/verify legacy-inventory
```

The report captures the archive's SHA-256, per-table row counts and each accepted file's type, byte count and SHA-256. It omits vault filenames and contents. The command verifies the V1 manifest, size limits, per-entry CRC and SQLite integrity. It stages one database in a temporary directory and opens it read-only with the schema marked untrusted. The inventory accepts V1 ZIP exports up to 512 MiB both compressed and expanded, with up to 10,000 vault files. Large snapshots, copied database/vault pairs and per-device exports still need their own tested input flow.

Apache Commons Compress 1.28.0 (Apache-2.0) provides the ZIP reader and Unix file-type metadata. The JDK ZIP API lacks the necessary public link metadata. Accept only stored and deflated files in the V1 layout. Reject symbolic links, repeated entries, paths outside that layout and oversized members before any import. Upgrade with the same fixture, malformed archive cases and the restore drill. [Release](https://github.com/apache/commons-compress/tree/rel/commons-compress-1.28.0) · [ZIP API](https://commons.apache.org/proper/commons-compress/zip) · [Apache security reports](https://commons.apache.org/proper/commons-compress/security.html)

The installed command passed repeatable inventory using ZIP files produced by the actual V1 snapshot code for early and populated fixtures. It also refused a traversal entry, a symlink, a bad CRC and a database without the V1 schema. The read-only `legacy dry-run /path/to/v1-snapshot.zip` command adds one disposition per V1 bookmark. It distinguishes coarse positions, missing source fingerprints, digest conflicts, malformed input and exact candidates that require edition reanchoring. It keeps the old offsets in the report for review, creates no v2 data and grants no reading coverage. Both stock synthetic V1 formats returned stable reports. Identity mapping, exact reanchoring against verified source bytes, per-record review for other content and an applied import are still open.
