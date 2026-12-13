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

## Verify and install a qualification bundle

Current development installs build from source. GitHub Actions is disabled. The [historical artifact verifier](../../ops/verify-v2-artifact) is pinned to the former qualification workflow and branch. Use it only with a matching previously signed archive, full source commit and attestation. A local build has no such attestation.

## Upgrade and isolated rollback drill

`./ops/check-v2-update 2.0.0` reports pinned mode without network access. Add `--notify` to look up newer stable GitHub releases in the same major version with both the install archive and its attestation for this architecture. The output is availability metadata for an operator. Verify the downloaded archive and exact source commit before installing.

For opt-in automated update application, `./ops/apply-v2-update` stays in `pinned` mode unless `--apply` is explicitly supplied. When enabled, it enforces same-major monotonic version ordering, CPU architecture and manifest commit matching, exact SHA-256 digest matching, and Sigstore attestation verification (`ops/verify-v2-artifact`) before taking an online pre-upgrade backup snapshot. If activation or post-migration health checks fail, it automatically restores the verified pre-upgrade snapshot, rolls back to the prior version, and re-verifies health while leaving external BYO dependencies untouched. `tests/integration/test_update_apply.py` verifies pinned mode, downgrade/wrong-arch/wrong-signer/tampered-bytes rejection, compatible upgrades, upstream-only security candidates, and automatic rollback after a broken post-migration failure. [GitHub Releases API](https://docs.github.com/en/rest/releases/releases#list-releases)

`./ops/verify upgrade-restore <previous-image> <candidate-image>` runs a disposable old-image install, takes an online snapshot, migrates the live volume, and verifies the owner session and a new recovery. It restores the earlier snapshot into a separate volume, starts the old image, verifies that newer sessions cannot access it and reopens the newer installation to check that its accepted changes remain intact. The first drill passed from SQLite schema 16 to 20. It used two local amd64 images and distinct fixture volumes. Automatic rollback, post-write reconciliation, disk failures and a second operator host still need separate drills.

With a restored or freshly built local image, `WORDPERCH_TEST_MANAGED_RESTORE=1 ./ops/verify install --library managed --ingress private-https` also rehearses stock Kavita configuration recovery. It stops the disposable upstream, snapshots its config, restores the archive to a new volume, reuses the pinned image and keeps the original config separate. Two fresh Chromium sessions opened their distinct libraries and resumed the WordPerch bookmarks using their original Kavita keys. The local archive-to-health drill took 5.9 seconds with a small synthetic library and an image already present. Recover original media separately.
