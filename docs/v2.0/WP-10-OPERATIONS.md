# WP-10 database backup and restore

Run the installed WordPerch CLI with the same state and asset environment as the live service. Choose a writable parent and a new snapshot directory.

```sh
wordperch backup create /backups/wordperch-2026-12-07
wordperch backup verify /backups/wordperch-2026-12-07
wordperch backup restore /backups/wordperch-2026-12-07 /recovery/state
```

Create copies a consistent SQLite snapshot using the online backup API. The manifest records schema, byte size, SHA-256 digest and capture time. Verify checks the digest, schema and SQLite integrity and foreign keys. Restore requires a new destination, verifies again before publication and invalidates old browser and display sessions. Pending study jobs require review before resubmission. The source server and its newer writes remain available. Use the normal owner recovery command against the restored state.

Run `python3 tests/integration/database_backup.py` after building `:services:server:installDist`. The installed CLI retained a write before the backup boundary, excluded a later write and refused a corrupted or existing destination. The JVM fixture verified the restored installation needs a fresh owner session while the original session still works on the source.

For a snapshot with the original EPUBs already imported by WordPerch, use `wordperch backup create-with-originals /backups/wordperch-with-books`. Verification and restore use the same commands shown above. The snapshot lists the exact original digests referenced by the captured database. It rejects missing or damaged EPUBs and skips unreferenced cache files. For this format, point both `WORDPERCH_STATE_DIR` and `WORDPERCH_ASSETS_DIR` at the restored directory, or copy its verified `originals/` folder into the restored assets volume before startup. Restore the encryption key from separate operator-managed storage.

The installed CLI test verified matched database and EPUB bytes, ignored an unreferenced file, and refused an altered or missing original without publishing a destination. Use the SQLite-only format if original books can be recovered from Kavita separately. Managed Kavita backup hooks, other durable assets, signing, retention, update automation and image rollback drills remain open. [SQLite online backup](https://sqlite.org/backup.html)

## Verify and install a qualification bundle

The **V2 qualification bundles** workflow produces one archived image and Compose bundle per Linux architecture. Download the matching `.tar.gz` and `.sigstore.json` from the GitHub Actions run. Use the full source commit listed on the run. Before extracting, verify the bundle with the repository’s signer policy.

```sh
gh attestation verify wordperch-v2-linux-amd64.tar.gz \
  --bundle wordperch-v2-linux-amd64.tar.gz.sigstore.json \
  --repo StevenBuglione/wordperch \
  --signer-workflow StevenBuglione/wordperch/.github/workflows/v2-qualification.yml \
  --source-ref refs/heads/v2.0 --source-digest <full-source-commit> --deny-self-hosted-runners
```

Extract the verified bundle into a new directory, run `docker load --input wordperch-image.tar`, then `docker compose up --no-build -d --wait`. Match the loaded image ID to `manifest.json`. Current bundles include `wordperch.spdx.json`, an SPDX 2.3 inventory from the archived container image. Its SHA-256 is listed in the signed archive's manifest, and the native CI reinstall checks the inventory hash and format. External Kavita uses the URL and Auth Key entered during owner setup. For managed Kavita, point `KAVITA_BOOKS` at your EPUBs and start the `kavita` profile before setup. The accompanying tailnet override still requires independent enrollment. The qualification bundles expire from GitHub Actions and are separate from the stable release channel. [GitHub CLI attestation verification](https://cli.github.com/manual/gh_attestation_verify) · [Syft archive scanning](https://github.com/anchore/syft)

For release qualification pass both bundle and attestation pairs to `./ops/verify release-matrix <evidence.json> <amd64-bundle> <amd64-attestation> <arm64-bundle> <arm64-attestation>`. The verifier binds each supplied bundle digest and signed manifest to its expected architecture and source commit. A download for one architecture can be checked by itself.

## Upgrade and isolated rollback drill

`./ops/check-v2-update 2.0.0` reports pinned mode without network access. Add `--notify` to look up newer stable GitHub releases in the same major version with both the install archive and its attestation for this architecture. The output is availability metadata for an operator. Verify the downloaded archive and exact source commit before installing.

For opt-in automated update application, `./ops/apply-v2-update` stays in `pinned` mode unless `--apply` is explicitly supplied. When enabled, it enforces same-major monotonic version ordering, CPU architecture and manifest commit matching, exact SHA-256 digest matching, and Sigstore attestation verification (`ops/verify-v2-artifact`) before taking an online pre-upgrade backup snapshot. If activation or post-migration health checks fail, it automatically restores the verified pre-upgrade snapshot, rolls back to the prior version, and re-verifies health while leaving external BYO dependencies untouched. `tests/integration/test_update_apply.py` verifies pinned mode, downgrade/wrong-arch/wrong-signer/tampered-bytes rejection, compatible upgrades, upstream-only security candidates, and automatic rollback after a broken post-migration failure. [GitHub Releases API](https://docs.github.com/en/rest/releases/releases#list-releases)

`./ops/verify upgrade-restore <previous-image> <candidate-image>` runs a disposable old-image install, takes an online snapshot, migrates the live volume, and verifies the owner session and a new recovery. It restores the earlier snapshot into a separate volume, starts the old image, verifies that newer sessions cannot access it and reopens the newer installation to check that its accepted changes remain intact. The first drill passed from SQLite schema 16 to 20. It used two local amd64 images and distinct fixture volumes. Automatic rollback, post-write reconciliation, disk failures and a second operator host still need separate drills.

With a restored or freshly built local image, `WORDPERCH_TEST_MANAGED_RESTORE=1 ./ops/verify install --library managed --ingress private-https` also rehearses stock Kavita configuration recovery. It stops the disposable upstream, snapshots its config, restores the archive to a new volume, reuses the pinned image and keeps the original config separate. Two fresh Chromium sessions opened their distinct libraries and resumed the WordPerch bookmarks using their original Kavita keys. The local archive-to-health drill took 5.9 seconds with a small synthetic library and an image already present. Recover original media separately.

A separate hosted job verified SQLite portability from amd64 to an independent arm64 runner. The destination loaded the attested arm64 install archive, restored the synthetic snapshot, verified its digest and recovered the existing owner. The GitHub logs carry the snapshot and image digests. [Cross-architecture restore run](https://github.com/StevenBuglione/wordperch/actions/runs/47982520349)

On an independent physical Linux `x86_64` host (`venus`, Docker `29.8.1`, Tailscale `1.104.1`) with no Git checkout, the Sigstore-verified `linux/amd64` qualification bundle from commit `5e078bc` (`sha256:9733491f6d05cc6d463792604a5b321afea4a08b40d692d39f17a37f8b051c23`, SPDX `sha256:23af8670…`) installed cold from archive to healthy container in **10 seconds**. Exposed on a tailnet-only Tailscale Serve route (`https://wordperch.your-tailnet.ts.net:8443`), an independent second tailnet client (`nixos`) verified `/health/ready`, `/api/v2/setup/status`, `/api/v2/capabilities`, completed owner claim over HTTPS, and confirmed the owner session survived a container restart. Restoring the cross-host synthetic schema v29 snapshot (`sha256:aa83dc7f…`, 614,400 bytes) on `venus` completed in **1 second** and issued a valid `admin recover` code. All disposable containers, volumes and the ephemeral `:8443` Serve route were removed cleanly afterward.

The JVM full-storage check uses SQLite's page ceiling to return `SQLITE_FULL` without filling the host disk. It verifies that the acknowledged record remains and that the failed transaction leaves no partial write. Raising the ceiling allows a new transaction. A host-level full-disk upgrade drill remains separate.
