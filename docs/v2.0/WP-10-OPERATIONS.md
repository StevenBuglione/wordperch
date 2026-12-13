# Back up and restore WordPerch

Run the installed WordPerch CLI with the same state and asset environment as the live service. Choose a writable parent and a new snapshot directory.

```sh
wordperch backup create /backups/wordperch-2026-12-07
wordperch backup verify /backups/wordperch-2026-12-07
wordperch backup restore /backups/wordperch-2026-12-07 /recovery/state
```

Create copies a consistent SQLite snapshot using the online backup API. The manifest records schema, byte size, SHA-256 digest and capture time. Verify checks the digest, schema and SQLite integrity and foreign keys. Restore requires a new destination, verifies again before publication and invalidates old browser and display sessions. Pending study jobs require review before resubmission. The source server and its newer writes remain available. Use the normal owner recovery command against the restored state.

Run `python3 tests/integration/database_backup.py` after building `:services:server:installDist`. The installed CLI retained a write before the backup boundary, excluded a later write and refused a corrupted or existing destination. The JVM fixture verified the restored installation needs a fresh owner session while the original session still works on the source.

For a snapshot with the original EPUBs already imported by WordPerch, use `wordperch backup create-with-originals /backups/wordperch-with-books`. Verification and restore use the same commands shown above. The snapshot lists the exact original digests referenced by the captured database. It rejects missing or damaged EPUBs and skips unreferenced cache files. For this format, point both `WORDPERCH_STATE_DIR` and `WORDPERCH_ASSETS_DIR` at the restored directory, or copy its verified `originals/` folder into the restored assets volume before startup. Restore the encryption key from separate operator-managed storage.

The installed CLI test verified matched database and EPUB bytes, ignored an unreferenced file, and refused an altered or missing original without publishing a destination. Use the SQLite-only format if original books can be recovered from Kavita separately.

Back up the encryption key separately. Keep the original Kavita media and configuration, additional assets and recovery credentials available. A WordPerch snapshot alone cannot rebuild those services. See the [development install](../../deploy/README.md) for volume and transport details.

## Upgrade and rehearse rollback

WordPerch builds from source. Keep the current image and a verified backup before upgrading. Build the candidate from the intended Git commit using the [deployment guide](../../deploy/README.md). Run the rollback drill on disposable volumes first. If you need to roll back a live installation, use the earlier image with a separate restore of its matching backup. Keep the newer state for reconciliation of any writes since the snapshot.

`./tools/verify upgrade-restore <previous-image> <candidate-image>` runs a disposable old-image install, takes an online snapshot, migrates the live volume, and verifies the owner session and a new recovery. It restores the earlier snapshot into a separate volume, starts the old image, verifies that newer sessions cannot access it and reopens the newer installation to check that its accepted changes remain intact. The first drill passed from SQLite schema 16 to 20. It used two local amd64 images and distinct fixture volumes. Automatic rollback, post-write reconciliation, disk failures and a second operator host still need separate drills.

With a restored or freshly built local image, `WORDPERCH_TEST_MANAGED_RESTORE=1 ./tools/verify install --library managed --ingress private-https` also rehearses stock Kavita configuration recovery. It stops the disposable upstream, snapshots its config, restores the archive to a new volume, reuses the pinned image and keeps the original config separate. Two fresh Chromium sessions opened their distinct libraries and resumed the WordPerch bookmarks using their original Kavita keys. The local archive-to-health drill took 5.9 seconds with a small synthetic library and an image already present. Recover original media separately.
