# A stable household installation

Use one WordPerch server for the browser, iPhone and Android TV. It is the Rust server, built with Nix, and it serves the Flutter web reader. Keep your server address, installation key, library connection and Kavita account the same across releases. Web and phone clients use the private HTTPS origin. The BRAVIA uses the local port already forwarded by the paired host. All three share the server's positions and notes. Let offline changes finish syncing before updating.

The Playground has separate data and a separate port. A Git push never changes the reading installation. GitHub Actions runs only [Release Please](../../docs/contributing/releases.md). A release tag records the source version. Continue increasing the private device build number on every update, even after the switch to `0.x` beta versions.

## Move the server to WordPerch's own manager

[`wordperch`](../server-manager.md) installs and updates a server without Nix. It can take this household over: the data is copied, the web address and every paired device stay the same, and one command goes back. [Taking over a server from before the manager](../../docs/v2.0/platform/server-takeover.md) explains each step.

```sh
./tools/release/household takeover --dry-run   # builds the first bundle and lists what would happen
./tools/release/household takeover
./tools/release/household takeover --go-back   # at any time afterwards
```

`household update` stays the one command for everything after it. It then builds a bundle and gives it to the manager instead of making a release in `~/wordperch-stable`. `status`, `push-iphone` and `push-tv` follow it. Steps that belong to the old server, such as `backup` and `promote`, are refused with what replaces them. Everything below about releases and snapshots describes the server before the switch and after going back.

## Update the server, browser and iPhone together

See [device support](../../docs/v2.0/DEVICE_SUPPORT.md) for what each device gets from an update, and the candidate record to keep.

If a check fails, the command exits with a short reason. A failed background service reports where to check its private log. Run `./tools/release/household status --iphone` before retrying. If only the phone is behind, use `./tools/release/household push-iphone` to finish that build.

Batch finished changes on the configured Linux host. Use a clean checkout of the tested `origin/main` commit. With the one-time setup below, run this command from the repository root.

```sh
./tools/release/household update --wait
```

Use `--wait` to start a transient systemd user service, wait for its exit and check the private log for completion. A real update then runs `status --iphone` automatically. A server-only update uses plain `status`. A failed worker, incomplete log or failed status check returns a nonzero exit code. To test the same path without a deployment or a device connection, use `./tools/release/household update --wait --dry-run`. Plain `update` runs in the current terminal.

To keep developing while a batch runs, start it with `./tools/release/household-detached`, adding `--tv` to install on the paired TV afterwards. It runs the same `update --wait` from a separate clone, so pushes to `main` during the batch don't stop it. See [parallel work](../../docs/contributing/parallel-work.md#household-releases-without-blocking-work). Use `./tools/release/household update --background` to return as soon as the service starts. Both service modes print a private log path and keep the worker running if you close the terminal. Use the host's existing startup-without-login configuration for a full logout. A reboot still requires checking status and resuming. The worker verifies the requested commit again after it acquires the maintenance lock. Keep the checkout on that revision until it finishes.

If you disconnect, run the exact `./tools/release/household follow <batch-id>` command printed at startup. It waits for the service to finish and checks the private log for that batch's ID, targets, build and completion message. A real update rechecks the selected build, the served browser files and the phone if included. A preview only shows the plan. The command never starts another deployment. A different active build, missing receipt or failed verification returns a nonzero exit code. The ID also appears in the private filename `update-<batch-id>.log`.

Starting a service confirms only that systemd accepted it. If verification fails, check the private log and use the recovery table below. The service exits after one batch and never schedules future deployments. To rehearse reconnection without updating, run `update --background --dry-run` and the printed `follow` command. Look for **Dry run complete.** Add `--server-only` to the update command to omit the phone.

A temporary checkout builds the exact Git revision. `nix build` makes the flake's `wordperch-server` with the release's build number, which the server reports at `/api/v2/release`. `tools/dev/flutter-reader` builds the web reader and `tools/dev/flutter-native tv-household` the TV package. The Android SDK path stays valid after cleanup. If `tools/dev/main-gate` last passed that exact commit (`~/.cache/wordperch/main-gate.log`), the build skips `tools/dev/rust-gate check` and `tools/dev/flutter-review check`, which the gate already ran, and builds only what the household installs. Any other commit gets both checks first. The packaged server and browser checks run either way, against the server just built.

On a Mac with limited memory, finish simulator runs before starting the signed iPhone archive. Running both together can slow the iPhone build substantially. Check the current batch with `status` or reconnect with `follow` if the terminal closes.

To see the plan first, run `./tools/release/household update --dry-run`. It fetches `origin/main`, checks the checkout, local configuration and active server, and reports whether it would build, reuse a staged package or keep the current version. It skips builds, signing, backups, restarts and device connections. Add `--server-only` to preview a browser and server update alone. A dry run cannot confirm the phone is reachable. Use `status --iphone` for that.

The app on the iPhone stops opening when its signing runs out. After every phone update and `status --iphone`, the tool asks the Mac for that day and keeps it in `iphone-signing.json`. In the last 14 days, every `status` and every dry run that includes the phone says so, without contacting the Mac. It says nothing before the first phone update or `status --iphone` made with a tool that knows this.

Before promotion and again on an iPhone retry, the updater rejects simulator archives, the Xcode debug library and the known ChatGPT preview Keychain identifier in the app executable. If one is detected, keep the current installation and build a clean Release archive without the preview flag.

The updater also checks the Flutter reader bundle: its sealed shell, service worker pins and brand files. It rejects the voice lab host and any mixed or incomplete bundle before staging a release or web patch, and checks the files again when reusing an existing package. If this fails, keep the current reader running and rebuild the regular reader with `tools/dev/flutter-reader`. Never edit the staged manifest to force an update.

On a host with a literal Tailscale HTTPS address in the private `server.env`, the updater checks the reader files through Tailscale Serve as well as on loopback. It compares the page, JavaScript, Wasm modules, service worker and manifest with the selected build before installing on iPhone and during `status`. It sends no account information and refuses redirects. A dry run stays local to the reader host for these checks. A matching response verifies the files delivered to a fresh client. An existing Safari tab can still need a reload.

The updater decompresses packaged gzip copies of the reader files and compares them with their originals before staging or reusing a build. For those files it also checks the private HTTPS response with gzip enabled, including the service worker. If the server returns an uncompressed response, the same bytes must still match. A damaged package needs a clean rebuild. Leave the active build and its checksums intact.

If the HTTPS check fails after a server update, the new server can already be serving readers. Leave the database in place. Check the private hostname, certificate, port and Serve target. Run `./tools/release/household status` again, then `./tools/release/household push-iphone` if the phone is behind. A browser-only patch switches back to its previous files on delivery failure.

Run `./tools/release/household status` from another terminal to check progress. While maintenance holds the lock, it returns immediately with the selected server build and, when available, the current step and elapsed time. Exit code 75 means the health check is pending. Once maintenance finishes, the same command verifies the running server and browser files. Plain `status` checks the server and web reader only. Use `status --iphone` to include the paired phone, or look for the separate iPhone version check in the update output.

The command serializes maintenance, chooses the next private build number and reuses a verified package on a retry. It verifies the signed iPhone archive on the Mac before switching the server. It checks the active server and browser files, then installs in place on the **one configured iPhone** and reads the installed version back. Rerunning the same commit skips an already active server and a matching installed version. Changes confined to documentation, integration tests, iOS UI tests and the household release scripts keep the active build. The TV, the Playground, GitHub releases and TestFlight are separate.

| Situation | Command |
| --- | --- |
| Check the active build, browser files and latest backup | `./tools/release/household status` |
| Print the running build and its commit for a script | `./tools/release/household release` |
| Also confirm the configured iPhone has the server's build and version | `./tools/release/household status --iphone` |
| Update just the server and browser | `./tools/release/household update --server-only` |
| Build an update ahead of time without installing anything | `./tools/release/household prepare origin/main` |
| Go back to the build the active one replaced, keeping the data. After a schema change it names the backup to restore instead | `./tools/release/household rollback` |
| The server is ready and the phone was locked or unreachable | Unlock or reconnect it, then run `./tools/release/household push-iphone` |
| The Mac disconnected during source transfer or compilation | Rerun `update` from the same commit. It preserves a partial source upload and resends from Git, or waits for an existing signing job. If the signing state is unclear, inspect the private `archive.log` on the Mac. |
| The iPhone install may have completed before a disconnect | Run `push-iphone`. It verifies the paired phone and skips a matching build even if the Mac no longer has the archive. |
| The phone already has a higher build or the identity changed | Stop and check the target and signing identity. Preserve the installed app. |
| `Expired iPhone provisioning profile` | Renew the profile in Xcode on the Mac, then run the same command again. It signs the app anew. Until then the server and the phone stay as they are. |
| `The iPhone app's signing runs out in … days` | Renew the profile in Xcode on the Mac before that day. The next new build puts a newly signed app on the phone. `push-iphone` alone doesn't, because the phone already has that build. |
| Apply the active build to a separately approved TV | `./tools/release/household push-tv` |

The optional iPhone status check asks the paired Mac to read the installed version. It never builds, signs or installs anything. It returns a failure for a mismatch, a missing app or a phone it cannot verify within a minute. The usual maintenance exit code 75 still takes priority. If the phone is ahead of the server, investigate the difference before attempting another update.

If the installed app lookup fails without a lock warning, the Mac waits two seconds and retries the lookup once. It never repeats an installation automatically. If the check still fails, reconnect or unlock the paired phone and repeat `status --iphone`. A failed check can mean the Mac lost contact after a successful installation. The Mac reports a short recovery message and keeps its command arguments and signing paths out of the release log. Only use `push-iphone` when the server is already current and the phone is behind.

### Prepare an update ahead of time

Once WordPerch's own manager runs the server, everything an update builds can be made before the update starts, for example while the main gate still checks the same commit. Preparing installs nothing: the running server, the iPhone and the TV stay as they are.

```sh
./tools/release/household prepare origin/main
```

- **What it makes.** The server bundle with the web reader in it, the plugins that belong to it, and the signed iPhone app on the Mac. Add `--server-only` to leave the Mac out.
- **It gives way.** The build runs at the lowest priority, and Nix gets half the processors and one build at a time.
- **An update uses it only for exactly the same commit.** The next `update` looks at the bundle's own manifest. For any other commit, a damaged bundle or a build number the server has passed, it builds as usual. `update --dry-run` says which it would do.
- **The checks still count.** Preparing doesn't run them. The update asks whether the main gate passed this commit since, and otherwise runs the missing checks before it installs anything.
- **One build at a time.** A second `prepare` is refused while something is being built. An `update` waits for a preparation that is running, and `status` keeps answering.

If the Mac doesn't answer, the server bundle is kept and the command ends with an error. Run the same command again for the iPhone app alone, or let the update sign it. The newest three bundles are kept in the household folder's `bundles/`, and always the one that runs.

### Browser checks

Before staging a new package the updater tests the packaged reader with the server just built, in Chromium and WebKit: first paint, graphics failure, recovery and retry, then note suggestions, a suggestion retry, a saved citation, evidence and the version the reader reports. The first failure stops the build. To include WebKit for iPhone, place the Playwright browser directory matching the release Python environment at `~/wordperch-stable/playwright-browsers`. A link to a pinned installation works. Other hosts can set `PLAYWRIGHT_BROWSERS_PATH` instead. The private directory takes precedence. A broken link or a failed check stops the build. The tests use a synthetic origin and a disposable server, and require no reading account. A WebKit pass still needs separate confirmation in Safari on iOS.

To repeat a check on built files, run it with the server and build number the release used, for example `WORDPERCH_RUST_SERVER=result/bin/wordperch WORDPERCH_BUILD_NUMBER=228 python3 -I tests/integration/flutter_citation.py`.

### Repair only the browser

Use `./tools/release/household patch-web` from a clean checkout of the tested `origin/main` for a browser defect between full batches. It accepts changes under `apps/flutter/lib/` and `apps/flutter/web_reader/` with accompanying tests, docs and release instructions. Changes to shared contracts, server behavior, native hosts or dependencies require a full update, and so does a build from before the Rust server. The browser checks run the server the active build carries. The command checks the browser distribution and switches the host's static files under the maintenance lock. It verifies delivery and returns to the prior tree if that check fails. Keep the terminal open until it finishes.

`status --iphone` checks the same signed iPhone build and shows the separate browser revision. The patch leaves the server process, database and installed apps alone. A later full update still includes any shared UI changes in the device builds. To undo the browser repair without reverting anyone's reading progress, run `./tools/release/household patch-web --rollback`. This selects the original browser files from the current numbered package. Keep the patch trees referenced by backups.

### One-time iPhone setup

Use the [local signing prerequisites](#native-iphone) and an existing installation of `com.wordperch.app`. The Linux host needs batch-mode SSH to the Mac. On the Mac, check the paired device with Xcode's Devices and Simulators window. Use its hardware identifier (UDID) and the development team that signed the installed app. These identifiers stay outside Git. Create `~/wordperch-stable/iphone.json` on the Linux host with mode 0600, substituting the local values.

```json
{"mac":"user@mac-alias","team":"TEAMIDENTIFIER","udid":"PAIRED_IPHONE_UDID"}
```

The [Mac helper](../../tools/release/ios-device.py) verifies the app signature, bundle, marketing version, build number, signing team, application identifier, profile expiration and device membership. The Mac requires Python 3 and a signed-in desktop session. A local update uses the installed signing profile and Xcode device tools. If a signing prompt appears, review it on the Mac. Keep signing keys in Keychain. A failed device check leaves the live server and its data intact.

### Manual stages and Android TV

For the existing TV-inclusive flow, choose a number higher than the active server and installed TV, then run `./tools/release/household ship NUMBER`. This flow updates the server and TV only. Use the staged commands when the devices need separate windows.

The [release command](../../tools/release/household) fetches main, builds from tracked files in an isolated directory, runs the Rust and Flutter checks, checks installed backup and restore commands, and opens the production reader against disposable Kavita in Chromium. It needs Nix, the [developer toolchain](../../docs/contributing/README.md), Python 3.11+, Docker, Playwright, Chromium and the host's Android signing identity. Use the same workstation and SDK for every TV release.

The candidate must open and upgrade a copy of the database with its own server, verify original EPUBs and retain the installation key and existing reader records. The rehearsal also rejects new AI preferences, private-book policies or local provider grants. The rehearsal then starts the new server on that copy, with the copy's key, in its own user and network namespace (`unshare`): it reaches nothing but its own loopback and listens on a free port, never the live one. Before that, the new server installs the release's plugins on the copy and answers `wordperch agents check` for every provider `ai.json` may list, without network and with no engine to find, so it builds and starts nothing. A server that doesn't answer, or doesn't know a provider, stops the rehearsal. Once the server is ready, the rehearsal stops it and checks what start-up left, so a start-up rewrite, such as moving readers' Kavita keys into the vault, meets the same upgrade guard before anything goes live. If the new server isn't ready within three minutes, or doesn't stop within a minute, the rehearsal fails, nothing is switched and its output stays in `rehearsal-NUMBER.log` in the stable folder. The host must allow unprivileged user namespaces; NixOS does by default. If these checks fail, review the migration while the current service keeps running. Once the rehearsal passes, promotion briefly stops the server, takes another verified snapshot, switches the active build, installs the release's plugins and checks readiness. If the new build isn't ready, the updater selects the previous build again with the data as it is and reports the snapshot taken before the switch. The browser receives new files on reload. A browser that last opened the earlier reader gets the Flutter reader on its next visit while online: the earlier service worker asks the server first for the page and scripts, and the Flutter reader then replaces that worker in the same scope. Offline, it shows the earlier reader it kept until it reaches the server again, so let offline changes sync before the switch. Push subscriptions belong to the scope and carry over. Reopen the iPhone Home Screen app after syncing. The normal batch also checks the native iPhone build. A separately authorized TV update checks the paired model, package, signing certificate and build number before updating in place.

To pause between steps, use `build NUMBER`, `rehearse NUMBER`, `promote NUMBER` and `push-tv` individually. Promotion always performs its own rehearsal. If the TV is unavailable, leave the working server in place and rerun `./tools/release/household push-tv` when the TV is awake. `push-tv` installs only the build a ready server is running, as `/api/v2/release` reports it. After a failed update or a restore it refuses and leaves the TV as it is. Check `household status`, then rerun it once the server and the selected build agree. Do not uninstall the app to resolve a certificate mismatch. Preserve the original signing key privately. The non-debuggable household APK uses the original workstation's development signing identity solely for this private upgrade path. The normal release variant remains HTTPS-only and needs separate distribution signing.

## Storage and recovery

If nobody can open Your server any more, run `./tools/release/household recover`. It prints a one-time code from the live install, using the install's own settings, and works before and after [the manager took the server over](../../docs/v2.0/platform/server-takeover.md). Enter the code in the app under **Settings › I run this server**.

The user services run from `~/wordperch-stable`, outside the repository. Keep this folder private (mode 0700). The stable launcher refuses to start with an absent database or key.

| Path | Purpose |
| --- | --- |
| `data/` | SQLite state, app encryption key, imported books, supporting assets and plugins |
| `releases/<number>/`, `current` | Server, web files, plugins, TV installer and checksums for each immutable build, plus the active link |
| `gcroots/server-<number>` | Keeps each release's server in the Nix store. A release's `rust` link and `release.json` name the same store path. |
| `start` | The launcher the service runs. It starts the active release's server with the settings below, or a release's own `start` when it carries one. |
| `backups/` | Verified daily, manual and pre-upgrade snapshots, including the matching key. Protect these like the live library. |
| `server.env`, `tv-address` | Private host configuration and previously paired TV address. Keep outside Git. |

```sh
systemctl --user status wordperch-stable wordperch-tv wordperch-backup.timer
journalctl --user -u wordperch-stable -n 40
./tools/release/household backup
```

Recovery snapshots made from a web-patched build also reference the exact verified browser repair. Keep its directory under `web-patches/` alongside the corresponding numbered release. A missing or altered repair stops recovery before switching the data directory.

The server also makes its own nightly backup in `data/`, on top of this timer's. Set `WORDPERCH_NIGHTLY_BACKUPS=off` in `server.env` to keep only the timer's.

The timer runs shortly after 04:15 local time and catches up after downtime. It keeps the latest 14 daily copies. Manual and upgrade snapshots are retained separately. Monitor disk space. Keep encrypted copies of the stable folder, signing key, and Kavita's own configuration and media on independent storage. Local snapshots cover WordPerch server data. They cannot recover lost host storage, unsynced device changes, or files held only in Kavita. To recover on another host, carry the pieces listed in [Recover on a second host](../../docs/v2.0/WP-10-OPERATIONS.md#recover-on-a-second-host), which also records a rehearsal.

For a regression, prefer a forward fix with a higher build number. To go back to the previous build and keep everyone's later changes, run `./tools/release/household rollback`. It selects the build the snapshot `before-<active build>-…` records, under the maintenance lock, takes a `before-rollback` snapshot, restarts and checks readiness, the build the server reports and the private HTTPS reader. If that build doesn't come up, it selects the active one again. When the active build changed the database's schema, the previous one can't read the data: `rollback` then changes nothing and names the snapshot to `restore`. Selecting the build is the whole change: each release starts the way it was made to, so `current` alone decides. The TV and iPhone keep their newer apps. To take an app back too, see [Go back on a phone or TV](../../docs/v2.0/DEVICE_SUPPORT.md#go-back-on-a-phone-or-tv). To restore a specific point in time, pause reading, inspect the snapshot name under `backups/` and run `./tools/release/household restore SNAPSHOT_NAME`. The command validates checksums, preserves the newer data in a separate directory and snapshot, and restores the matching server and web build. Newer writes can be carried over with `backup export-since` and `backup import-writes`; see [Roll back and keep later writes](../../docs/v2.0/WP-10-OPERATIONS.md#roll-back-and-keep-later-writes). It never silently downgrades an Android package. After a rollback, verify accounts, displays and bookmarks before resuming.

If a damaged live database prevents the pre-restore backup, use `./tools/release/household restore SNAPSHOT_NAME --damaged`. This still verifies the chosen backup and release. It preserves the damaged data directory intact under `retained-damaged-*` for recovery. It skips the new snapshot of the damaged state.

## Host setup

These [user units](wordperch-stable.service) manage an existing, claimed installation. For an initial installation see the [setup guide](../README.md). Use the same owner, encrypted database, key, originals, plugins and existing release as the recovery baseline. Never point this service at a Playground directory. The release tool expects an initialized `current` link to a numbered release.

Install `start`, `link-tv` and `tools/release/household` as owner-only executables in the stable folder. The updater installs a newer `start` itself, and keeps the one it replaces with each release made for that one, so switching back still starts it the same way. Leave the host folders an earlier release's own launcher uses in place while you might return to it. Install the service and timer files in `~/.config/systemd/user/`. The host must provide Nix with flakes, the pinned Android SDK at `android-sdk/libexec/android-sdk`, and Python on the user service PATH. The server needs no other runtime. If present, `python/bin/python3` under the stable folder supplies Playwright for release builds. Keep those dependencies independent of the checkout. Use a private shell file `server.env` to export `WORDPERCH_PUBLIC_ORIGIN` and the existing library policy. Keep the book server bound to loopback. Point private Tailscale Serve at port 18790 using the same HTTPS hostname and port each time. If the existing HTTPS endpoint already targets 18796, install and enable [wordperch-private.socket](wordperch-private.socket) with its matching service on NixOS instead. That loopback-only socket forwards requests to 18790 without rewriting their Origin. Keep public Funnel disabled. Store the already authorized TV address in `tv-address` and keep debugging access restricted to the trusted network.

```sh
systemctl --user daemon-reload
systemctl --user enable --now wordperch-stable.service wordperch-tv.service wordperch-backup.timer
```

The host must stay powered on and reachable. User lingering enables startup before desktop login and affects other enabled user services too. Check with `loginctl show-user "$USER" -p Linger`.

### Container engine for agent tasks

Agent programs such as Claude run only in containers that the server starts through the [agent runtime](../../docs/v2.0/platform/agent-runtime.md). Without an engine, agent tasks show "Needs Podman on your server" and tool-free tasks keep working. Podman is the only engine WordPerch uses for them. Docker can stay installed.

| System | Setup | What WordPerch does |
| --- | --- | --- |
| Linux | Install Podman 4.9 or newer from your distribution. Nothing else. | Starts its own private, rootless Podman service through the user's systemd and stops it with the server. |
| macOS | `podman machine init`, then `podman machine start`. Start it again after each restart. | Uses the machine's socket, at `$TMPDIR/podman/podman-machine-default-api.sock` (Podman 5) or under `~/.local/share/containers/podman/machine` (Podman 4). |

On Linux, the server must run in a systemd user session, as the packaged service does. Podman always runs as that user, never as root. To use a Podman that isn't on the server's `PATH`, set `WORDPERCH_PODMAN` to its absolute path. On macOS, Podman runs its containers in a Linux virtual machine that belongs to the signed-in user, and root inside that machine is not root on the Mac.

If you ran agent programs in Docker before, readers need to sign in to them again, and the owner's AI page says so. Podman sign-ins stay. See the [agent runtime record](../../docs/v2.0/platform/agent-runtime.md#the-podman-service). Windows isn't supported. Running the server inside WSL counts as Linux.

WordPerch checks its agent images once a day and updates one only while no one is using it. To update only when you ask, set `WORDPERCH_AGENT_UPDATES=manual`. The egress proxy that agent containers use is built into the server distribution. Downloading Anthropic's releases for Claude is not turned on yet. Claude's image is built from the program named in `ai.json` (see [AI providers](#ai-providers)), and nothing is downloaded.

### Plugins

Each release carries the repository's WebAssembly plugins (now Open Library) in `plugins/`. At the switch the new server installs each one on the live data with `wordperch plugins install`, while the service is stopped. The household grants no permissions: a newly installed plugin waits for the owner's approval in **Admin → Plugins**, and runs nothing until then. Open Library reads the library and sends titles and authors to openlibrary.org once approved. A package already in `data/plugins` is left as it is, so an approval stays. An upgrade that asks for nothing new keeps the approval too. An upgrade that asks for more isn't installed: the version before keeps working, the update says so, and **Plugins** offers the new one for review. A plugin the new server won't install doesn't stop the update: it is named at the end, with the server's words in the private `plugins-<build>.log`, for the owner to install from Admin. A plugin package from an earlier server stays in the folder for a rollback; the Rust server lists one it can't run as failed and never opens it.

### AI providers

The updater lists the AI providers readers may connect, and provisions what they need from a private `ai.json` beside `server.env`. Don't put AI settings in `server.env`. Choose the providers once, then update:

```bash
tools/release/household ai --providers claude,codex,openrouter \
    --claude-program /path/to/claude \
    --codex-archive /path/to/codex-x86_64-unknown-linux-musl.tar.gz \
    --opencode-archive /path/to/opencode-linux-x64.tar.gz \
    --openrouter-model MODEL --openrouter-endpoint ENDPOINT --openrouter-ceiling-usd CEILING
tools/release/household update --dry-run
```

- **Claude** runs each reader's own plan in the agent runtime. `--claude-program` names Anthropic's Claude program as already installed on the host. It must be one of the published Linux builds that the release accepts, unmodified, so nothing is downloaded. The updater copies it into `agents/claude/<sha256>/` by checksum, with the C library its image needs. That library comes from the local Nix store's glibc, or from the folder in `--claude-glibc`.
- **OpenRouter** runs readers' keys only through OpenCode (#157), and only on a free endpoint. Its model (a `:free` one), endpoint tag and price ceiling are the route a reader's free requests name. Each reader still accepts the free models' disclosure first, and may turn Free models only off for zero-retention models billed to their own key. The ceiling is the most one request may cost, in US dollars: more than 0 and at most 1. With free models only, `0.01` is enough. The `ai` command refuses a ceiling outside that range, and the dry run reports one already in `ai.json`. `--opencode-archive` names OpenCode's release archive, downloaded once by the owner. The `ai` command refuses any file whose SHA-256 differs from the release this source pins. The updater copies it into `agents/opencode/<sha256>/` by checksum, with the same C library as Claude's. The server builds and qualifies OpenCode's image from that copy. Without the archive, OpenRouter isn't listed. Readers add their own keys.
- **Codex** runs the server operator's own ChatGPT plan (#170). `--codex-archive` names OpenAI's release archive, downloaded once by the owner. The `ai` command refuses any file whose SHA-256 differs from the release this source pins. The updater copies it into `agents/codex/<sha256>/` by checksum, and the server builds Codex's image from that copy.

`update --dry-run` shows the providers that would be listed, and each program or archive it would copy: version, SHA-256 prefix and size. Nothing is copied. Each promotion then writes `agents/<build>.env` (owner-only), which `start` reads for that build only. A build from before the Rust server keeps the providers it started with until the next update. A restored older build never sees a provider it doesn't know. When `ai.json` changes and the build doesn't, the next update applies it with one restart.

Before listing anything, the candidate build checks the host with `wordperch agents check`, which uses no account. It starts a private Podman service for the check and stops it afterwards. It starts the egress proxy from the image bundled with the server, builds each agent image from the copied program with nothing pulled, and runs each program's qualification (its version, and a signed-out status in a throwaway volume, through the proxy). The images stay on the engine; the proxy and a temporary ledger go. Codex needs `WORDPERCH_CODEX_ARCHIVE`, and OpenRouter its model, endpoint, ceiling and `WORDPERCH_OPENCODE_ARCHIVE`, which the updater writes from `ai.json`. If the engine, the proxy or an image fails, the update prints `AI stays off:` with the reason and lists no provider. A provider that can't be offered is named with its reason. AI is never half on. A provider whose settings the server would refuse, such as a ceiling of 0, is named with its reason and left off. If such settings reach a server anyway, that server leaves only that provider off and logs `AI stays off for <provider>:` with the reason. It keeps serving readers everything else.

Listing a provider only makes its switch available. Each provider stays off until the owner turns it on in Admin (#155, #170, #207). Readers then sign in with their own accounts. To turn every provider off, run `tools/release/household ai --providers ""` and update.

## Native iPhone

Sign in to the Mac desktop with the account that owns the signing identity. The SSH command runs a one-time build in that user's login session so Xcode can use the usual keychain. Approve any signing prompt on the Mac. Never put a keychain password in a build script. A successful local development signature does not confirm App Store Connect access.

On a Mac with Xcode, Flutter and an existing signing identity and profile, use a checkout at the intended commit. Run `./tools/release/ios-archive 202 TEAM_ID` on the Mac, or `./tools/release/ios-archive 202 TEAM_ID user@mac` from the Linux checkout to send just the tracked build sources over SSH. The [archive script](../../tools/release/ios-archive) builds the tracked source locally, checks the signature, bundle ID and build number, and writes a local archive under `~/WordPerchReleases/`. It does not register IDs, upload to Apple or invite testers. Signed archives share `~/WordPerchReleases/reuse.noindex`, which holds downloaded packages and compiled Swift and Objective-C code and [nothing from a development build](../../docs/contributing/ios-builds.md#releases-stay-separate). An archive that fails makes the next one start clean. To see how much space old release folders use, run [`ios-folders`](../../docs/contributing/ios-builds.md#clear-old-folders-on-the-mac).

For a separately authorized TestFlight release, verify active program membership, the app record and signing for `com.wordperch.app`. Upload the verified archive through Xcode Organizer to App Store Connect for internal testing. Check processing and compliance, then assign only the intended internal group. Install through TestFlight and enable automatic updates there. [Apple limits each TestFlight build to 90 days](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/). Plan a replacement before expiry. The [Home Screen web app](https://support.apple.com/guide/iphone/open-as-web-app-iphea86e5236/27/ios/27) remains available at the same private address independently.


### Check a device update

| Target | Before and after the update |
| --- | --- |
| Server and Safari | Sync pending edits. Check the private HTTPS address, identity, a known note and a reading position. Reload the existing tab normally. Open a word, switch to Translate, rotate and dismiss. Preserve site storage. |
| Local iPhone | Record the build and a synced book position. Confirm the new version with Xcode, launch from the icon and check that the server, sign-in, reading position and note are retained. Verify a new bookmark appears in the web reader after sync. |
| Internal TestFlight | With separate approval, check team membership, bundle and App Store Connect record, provisioning, processing and tester access. Record the installed TestFlight build. Repeat the iPhone continuity checks and verify the next update before expiry. |
| Android phone and TV | Preserve the signing key, application ID and data. Check the installed version code, certificate and UID. Upgrade in place with a higher code. Verify the UID and APK hash, then reopen the paired library, resume a synced book and find a saved note. On TV check remote focus, Back and resume after standby. |

**Evidence and limits.** The household tool checks database integrity, original book hashes, retained records and served reader bytes. Android TV updates check the application ID, non-debuggable build, matching certificate, unchanged UID and installed APK hash. These checks cannot establish the contents of a device's unsynced storage. iPhone installation readback confirms the version only. First launch, offline edits, cross-device sync, physical Android phone updates and TestFlight distribution each require their own evidence. The [release tests](../../tests/integration/test_household.py) exercise interrupted updates, retries, wrong devices, stale versions and recovery with synthetic data.
