# A stable household installation

Use one Kotlin server for the browser, iPhone and Android TV. Keep your server address, installation key, library connection and Kavita account the same across releases. Web and phone clients use the private HTTPS origin. The BRAVIA uses the local port already forwarded by the paired host. All three share the server's positions and notes. Let offline changes finish syncing before updating.

The Playground has separate data and a separate port. A Git push never changes the reading installation. GitHub Actions runs only [Release Please](../../docs/contributing/releases.md). A release tag records the source version. Continue increasing the private device build number on every update, even after the switch to `0.x` beta versions.

## Publish a tested build to the household

On the configured Linux host, use a clean checkout at the intended `origin/main` commit. Run the following from the repository root. Pick a build number higher than both the server and TV versions. The example assumes build 201 is live.

```sh
./tools/release/household status
./tools/release/household ship 202
```

The [release command](../../tools/release/household) fetches main, builds from tracked files in an isolated directory, runs Gradle checks, checks installed backup and restore commands, and opens the production reader against disposable Kavita in Chromium. It needs the [developer toolchain](../../docs/contributing/README.md), Python 3.11+, Docker, Playwright, Chromium and the host's Android signing identity. Use the same workstation and SDK for every TV release.

The candidate must successfully upgrade a copy of the database, verify original EPUBs and retain existing reader records. Promotion briefly stops the server, takes another verified snapshot, switches the active build and checks readiness. The TV step checks the paired model, package, signing certificate and build number, then updates in place. The browser receives new files on reload. Reopen the iPhone Home Screen app after syncing. Native iOS follows the separate signing process below.

To pause between steps, use `build 202`, `rehearse 202`, `promote 202` and `push-tv` individually. Promotion always performs its own rehearsal. If the TV is unavailable, leave the working server in place and rerun `./tools/release/household push-tv` when the TV is awake. Do not uninstall the app to resolve a certificate mismatch. Preserve the original signing key privately. The non-debuggable household APK uses the original workstation's development signing identity solely for this private upgrade path. The normal release variant remains HTTPS-only and needs separate distribution signing.

## Storage and recovery

The user services run from `~/wordperch-stable`, outside the repository. Keep this folder private (mode 0700). The stable launcher refuses to start with an absent database or key.

| Path | Purpose |
| --- | --- |
| `data/` | SQLite state, app encryption key, imported books, supporting assets and plugins |
| `releases/<number>/`, `current` | Server, web files, TV installer and checksums for each immutable build, plus the active link |
| `backups/` | Verified daily, manual and pre-upgrade snapshots, including the matching key. Protect these like the live library. |
| `server.env`, `tv-address` | Private host configuration and previously paired TV address. Keep outside Git. |

```sh
systemctl --user status wordperch-stable wordperch-tv wordperch-backup.timer
journalctl --user -u wordperch-stable -n 40
./tools/release/household backup
```

The timer runs shortly after 04:15 local time and catches up after downtime. It keeps the latest 14 daily copies. Manual and upgrade snapshots are retained separately. Monitor disk space. Keep encrypted copies of the stable folder, signing key, and Kavita's own configuration and media on independent storage. Local snapshots cover WordPerch server data. They cannot recover lost host storage, unsynced device changes, or files held only in Kavita.

For a regression, prefer a forward fix with a higher build number. To restore a specific point in time, pause reading, inspect the snapshot name under `backups/` and run `./tools/release/household restore SNAPSHOT_NAME`. The command validates checksums, preserves the newer data in a separate directory and snapshot, and restores the matching server and web build. Newer writes require reconciliation. It never silently downgrades an Android package. After a rollback, verify accounts, displays and bookmarks before resuming.

If a damaged live database prevents the pre-restore backup, use `./tools/release/household restore SNAPSHOT_NAME --damaged`. This still verifies the chosen backup and release. It preserves the damaged data directory intact under `retained-damaged-*` for recovery. It skips the new snapshot of the damaged state.

## Host setup

These [user units](wordperch-stable.service) manage an existing, claimed installation. For an initial installation see the [setup guide](../README.md). Use the same owner, encrypted database, key, originals, plugins and existing release as the recovery baseline. Never point this service at a Playground directory. The release tool expects an initialized `current` link to a numbered release.

Install `start`, `link-tv` and `tools/release/household` as owner-only executables in the stable folder. Install the service and timer files in `~/.config/systemd/user/`. The host must provide a Java 17 runtime at `jdk/lib/openjdk`, the pinned Android SDK at `android-sdk/libexec/android-sdk`, and Python on the user service PATH. If present, `python/bin/python3` under the stable folder supplies Playwright for release builds. Keep those dependencies independent of the checkout. Use a private shell file `server.env` to export `WORDPERCH_PUBLIC_ORIGIN` and the existing library policy. Keep the book server bound to loopback. Point private Tailscale Serve at port 18790 using the same HTTPS hostname and port each time. If the existing HTTPS endpoint already targets 18796, install and enable [wordperch-private.socket](wordperch-private.socket) with its matching service on NixOS instead. That loopback-only socket forwards requests to 18790 without rewriting their Origin. Keep public Funnel disabled. Store the already authorized TV address in `tv-address` and keep debugging access restricted to the trusted network.

```sh
systemctl --user daemon-reload
systemctl --user enable --now wordperch-stable.service wordperch-tv.service wordperch-backup.timer
```

The host must stay powered on and reachable. User lingering enables startup before desktop login and affects other enabled user services too. Check with `loginctl show-user "$USER" -p Linger`.

## Native iPhone

Sign in to the Mac desktop with the account that owns the signing identity. The SSH command runs a one-time build in that user's login session so Xcode can use the usual keychain. Approve any signing prompt on the Mac. Never put a keychain password in a build script. A successful local development signature does not confirm App Store Connect access.

On a Mac with Xcode, XcodeGen, JDK 17 and an existing signing identity and profile, use a checkout at the intended commit. Run `./tools/release/ios-archive 202 TEAM_ID` on the Mac, or `./tools/release/ios-archive 202 TEAM_ID user@mac` from the Linux checkout to send just the tracked build sources over SSH. The [archive script](../../tools/release/ios-archive) builds the tracked source locally, checks the signature, bundle ID and build number, and writes a local archive under `~/WordPerchReleases/`. It does not register IDs, upload to Apple or invite testers.

For a separately authorized TestFlight release, verify active program membership, the app record and signing for `com.wordperch.app`. Upload the verified archive through Xcode Organizer to App Store Connect for internal testing. Check processing and compliance, then assign only the intended internal group. Install through TestFlight and enable automatic updates there. [Apple limits each TestFlight build to 90 days](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/). Plan a replacement before expiry. The [Home Screen web app](https://support.apple.com/guide/iphone/open-as-web-app-iphea86e5236/27/ios/27) remains available at the same private address independently.
