# WordPerch contributor handbook

## WordPerch 2.0

The active code is on `main`. GitHub Actions is disabled for this repository. Run checks locally and include the results with your changes. See the [publishing instructions for coding agents](../../AGENTS.md#finish-and-publish-completed-work).

**The sole web application is [`apps/web-kmp`](../../apps/web-kmp).** It compiles the shared Compose Multiplatform UI to Kotlin/Wasm for the reader, setup, admin and Intelligence. The [Kotlin server](../../services/server) serves it at `/reader/`. Old `/app/` links redirect there. Android, Android TV, iPhone and iPad share these screens. See the [system design](../v2.0/10-system-design.md) and [implementation status](../v2.0/IMPLEMENTATION_STATUS.md).

Change shared UI in [screens](../../ui/screens) and [kit](../../ui/kit), and common API access in [the client](../../shared/client). Browser-specific integrations live in the Wasm source sets. Keep the existing web host for browser boot, accessibility and offline support. The root React/Astryx files, npm scripts and Capacitor wrappers are V1 references. Their builds and checks have no role in 2.0 release validation.

For the app icon, platform exports and verification, see the [WordPerch icon guide](../../design/brand/README.md). Keep launcher artwork out of shared screens.

For model access, the optional sample connector and recovery, see [Intelligence operations](../v2.0/intelligence/implementation.md).

Use the repository Gradle wrapper with JDK 17. The commands below use the NixOS workstation wrapper. Elsewhere substitute `./gradlew` and provide your local Android SDK. Gradle manages the browser toolchain.

```sh
tools/dev/gradlew :apps:web-kmp:verifyWebDistribution
tools/dev/gradlew :services:server:test --tests '*WebAppServingTest'
tools/dev/gradlew :shared:client:desktopTest :ui:kit:desktopTest :ui:screens:desktopTest
tools/dev/gradlew check                          # server, plugin runtime, plugins, client
tools/dev/gradlew :apps:android:assembleDebug    # one APK for phone, tablet and TV
tools/dev/gradlew :ui:catalog:render             # every screen for phone, tablet and TV, as PNGs
tools/dev/gradlew :services:server:installDist :plugins:open-library:jar
nix shell nixpkgs#jdk17 -c python3 -I tools/dev/stack.py   # Kavita, sample books, a reader, the server
WORDPERCH_DEV_KAVITA=http://kavita:5000 nix shell nixpkgs#jdk17 -c python3 -I tools/dev/stack.py   # your own Kavita
```

The verification task builds `apps/web-kmp/build/dist/wasmJs/productionExecutable` and checks its entry page, scripts, WebAssembly modules and compressed assets. On startup, the server rejects a legacy or incomplete web directory. This is the directory the development stack and [Docker image](../../deploy/Dockerfile) serve. Test the production build in a browser for routing, keyboard, accessibility and service-worker changes. For UI iteration use `tools/dev/playground.sh` or [the private Kavita preview](../tv-redesign/premium-reader.md#run-the-playground).

For a read-only container root, supply writable WordPerch data directories. The SQLite JDBC driver extracts and loads a native library at startup. A `noexec` mount at its temporary directory caused an opening-connection failure on Linux amd64. A private tmpfs for the container user at `/tmp` with `rw,exec,nosuid,nodev,mode=0700,uid=10001,gid=10001` passed the isolated startup check. This setting applies only to that dedicated container mount.

With `WORDPERCH_DEV_KAVITA`, the stack starts only the server and writes the owner claim code to `.dev-stack/claim.code`. Claim the server at `/reader/` and paste your Kavita key there yourself: the stack never reads it. A second stack can run beside the first with `WORDPERCH_DEV_PORT` and `WORDPERCH_DEV_STATE` (for example `18791` and `.dev-stack-sample`).

To build your library's sign-in wall into your own builds, run `nix-shell -p imagemagick --run "python3 -I tools/dev/wall.py http://127.0.0.1:18790"`. The covers land in a git-ignored folder and never reach git or CI builds. The web app is at `/reader/`: reader pages at `#/`, server admin at `#/admin` and setup at `#/setup`. It is the Compose UI compiled to WebAssembly; rebuild it with `tools/dev/gradlew :apps:web-kmp:verifyWebDistribution`, and a reload picks it up without restarting the server.

The stack serves `http://127.0.0.1:18790` and keeps its test reader key in the git-ignored `.dev-stack/`. The server trusts only that loopback origin, so connect devices through `adb reverse tcp:18790 tcp:18790`, or for iOS simulators through `ssh -R 18790:127.0.0.1:18790` to the Mac. On macOS, run `xcodegen` in `apps/ios` and build the `WordPerch` scheme. `WordPerchUITests` drives the whole reader flow when given `TEST_RUNNER_WP_SERVER` and `TEST_RUNNER_WP_KEY`. Plugins are managed from the owner's page at `/reader/` and load without a restart.

## Legacy V1 reference

See the [original setup instructions](v1-reader.md) for the Even G2 and R1, standalone iPhone reader and Python gateway. This section describes the V1 implementation inspected at `f9b92ae` on December 7, 2026.

| If you need to… | Start here |
| --- | --- |
| Run the app, find a control, or reproduce a workflow | [Surface guides](surfaces.md) |
| Test import, download and resume with a disposable EPUB and gateway | [Local reproduction](local-reproduction.md) |
| Find the code that owns a feature or understand how data moves | [Architecture and design](architecture.md) |
| Configure a gateway, AI provider, TV edition, or backup | [Gateway and data operations](gateway.md) |
| Investigate an actual failure | [Debugging runbook](debugging.md) |
| Pick tests, verify hardware, package a build, or hand off a change | [Verification and releases](release.md) |

## Surface ownership

| Surface | What runs | Who owns the state |
| --- | --- | --- |
| Browser and iPhone Home Screen reader | Vite reader, hosted as a PWA for Home Screen installs | Reader state in TypeScript, local EPUBs in IndexedDB, optional shared progress in the gateway |
| Standalone iPhone app | Capacitor wrapper and native audio plug-in | Same reader in its own WebView storage. iOS owns the background audio receiver and audio route. |
| Wordperch in Even Realities | Same reader plus official Even Hub SDK adapter | Even owns hardware connection and WebView lifecycle. Wordperch owns app UI, gestures and reading state. |
| Perch Gateway | Separate SwiftUI app with the bundled reader and an optional Even Hub companion | Perch owns its app launcher, direct Bluetooth session, device events and streaming audio. The bundled reader owns the book and position. |
| Android TV | Kotlin/Compose host with the shared TV HTML, CSS and JavaScript | Kotlin owns network, bookmarks and the word loop. Shared JS owns visible layout, D-pad focus, search and Jeff Live rendering. |
| Private library gateway | Python HTTP service, SQLite, optional Obsidian vault and providers | The gateway owns remote reading checkpoints, saved notes, generated boards, conversations and authenticated sync. |

The gateway and the iPhone app called **Perch Gateway** are different processes. In issue reports use **library gateway** for the Python service and **Perch Gateway** for the SwiftUI app. **Even Wordperch** means the package installed through Even Realities.

## V1 baseline and gaps

| Area | Available | Open or limited |
| --- | --- | --- |
| Reader and library | Local EPUB, Kavita and calibre OPDS, downloaded offline reading, chapter navigation, configurable end-of-chapter pause, exact same-edition checkpoints | Kindle sync is section-level through compatible KOReader sync. Web and native storage are independent. TV reading needs a prepared edition. |
| G2 display | Centered word, focus letter and adjustable size at up to 400 WPM, automatic system font above 400, paused chapter and book estimates, library and widget | Firmware acknowledgments, SDK acceptance, and a visible word are different signals. Locked-phone sustained pace must be measured separately for Even and Perch. |
| Notes | Legacy Markdown sync, offline recordings, structured committed notes, ZIP export, TV draft/save/Undo | New structured notes lack reviewed inbound Obsidian edits. Idea metadata and groupings exist. Full project filing, cross-note linking and conflict review are unfinished. |
| Assistant | Named agent, opt-in wake, command and choice handling, grounded discussions, batch quiz, conversation history, TV display and Jeff Live | The full G2 → iPhone/AirPods → Sony walkthrough on the current beta is still open. Selected-event follow-ups have a gateway branch; consistent acknowledged selection across modes, follow-up scope, interruption and latency still need acceptance. |
| TV | Book-first navigation, full-size search, shared renderer, reading, chapter visuals, boards and Jeff Live | Persistent active-session snapshots exist. An ordered turn log, durable image-job recovery and the full dynamic component roadmap remain partial. The local review includes simulated steps. |

The last recorded rollout was **Even private beta 0.2.35**, standalone iPhone **0.2.35**, and Sony TV **0.2.5**. Treat these as the baseline of this handbook. Verify the installed build before diagnosing a newer report. [Verification and release ledger](release.md)

## Find the right reference

The [main README](../../README.md) covers onboarding, and [PRIVACY.md](../../PRIVACY.md) describes user data. The [glasses design gallery](../glasses-redesign/README.md) and [TV Pen review](../tv-redesign/pen/README.md) explain the visual intent. Their captures span several builds. The [assistant redesign](../assistant-redesign-plan.md), [TV implementation plan](../tv-redesign/implementation-plan.md), [Intelligent Notebook](../tv-redesign/intelligent-notebook.md), and [product audit](../product-audit/README.md) contain proposals and release gates. Use the shipping code and the latest applicable device evidence when those documents describe a target rather than an implementation.
