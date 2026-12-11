# Wordperch contributor handbook

Start here when changing Wordperch or diagnosing a report. This handbook describes the implementation inspected at `f9b92ae` on December 7, 2026. It covers the reader, Even G2 and R1, the standalone iPhone app, the separate Perch Gateway, Android TV, and the private library service.

| If you need to… | Start here |
| --- | --- |
| Run the app, find a control, or reproduce a workflow | [Surface guides](surfaces.md) |
| Test import, download and resume with a disposable EPUB and gateway | [Local reproduction](local-reproduction.md) |
| Find the code that owns a feature or understand how data moves | [Architecture and design](architecture.md) |
| Configure a gateway, AI provider, TV edition, or backup | [Gateway and data operations](gateway.md) |
| Investigate an actual failure | [Debugging runbook](debugging.md) |
| Pick tests, verify hardware, package a build, or hand off a change | [Verification and releases](release.md) |

## First 15 minutes

1. Read the repository [agent instructions](../../AGENTS.md). Check your working tree and branch. `wordperch` is the active repository. Historical local checkouts such as `flowread-even` contain earlier experiments and may have uncommitted work.
2. Use Node 24 and Python 3.10 or newer. Use Python 3.11 or newer for Synology backup and recovery tooling. The checked-in [development environment](../../devenv.nix) provides Node 24 and Python. Run the commands below from the repository root.
3. Open the phone reader, import a text EPUB you can share, and exercise the user path before changing it. Use the included fictional TV review and glasses fixtures when private device or gateway access is unavailable.
4. Use the architecture and runbook to identify the responsible boundary. A symptom can originate in the reader, phone host, bridge, firmware, gateway, or TV. Record the build and observed state at each relevant boundary.

```sh
npm ci
npm run check
python3 -m unittest discover -s server
npm run dev -- --host 127.0.0.1
```

The phone preview is at [localhost:5173/?phone=1](http://127.0.0.1:5173/?phone=1). The `phone` parameter suppresses the optional Even SDK connection in a normal browser. The default Vite development config listens on all interfaces, so the explicit loopback flag is appropriate for single-machine work. The Even simulator can attach to the same origin without the `phone` parameter.

## WordPerch 2.0 on the `v2.0` branch

2.0 replaces the gateway with a Kotlin server, and the reader apps with one Compose codebase for Android (phone, tablet and TV) and iOS (iPhone and iPad). The web keeps React with Astryx. The [system design](../v2.0/10-system-design.md) maps the modules. The [implementation status](../v2.0/IMPLEMENTATION_STATUS.md) records what has been verified, and on which devices.

```sh
tools/dev/gradlew check                          # server, plugin runtime, plugins, client
tools/dev/gradlew :apps:android:assembleDebug    # one APK for phone, tablet and TV
tools/dev/gradlew :ui:catalog:render             # every screen for phone, tablet and TV, as PNGs
nix shell nixpkgs#jdk17 -c python3 -I tools/dev/stack.py   # Kavita, sample books, a reader, the server
WORDPERCH_DEV_KAVITA=http://<kavita>:5000 nix shell nixpkgs#jdk17 -c python3 -I tools/dev/stack.py   # your own Kavita
```

With `WORDPERCH_DEV_KAVITA`, the stack starts only the server and writes the owner claim code to `.dev-stack/claim.code`. Claim the server at `/reader/` and paste your Kavita key there yourself: the stack never reads it. A second stack can run beside the first with `WORDPERCH_DEV_PORT` and `WORDPERCH_DEV_STATE` (for example `18791` and `.dev-stack-sample`).

To build your library's sign-in wall into your own builds, run `nix-shell -p imagemagick --run "python3 -I tools/dev/wall.py http://127.0.0.1:18790"`. The covers land in a git-ignored folder and never reach git or CI builds. The web app is at `/reader/`: reader pages at `#/`, server admin at `#/admin` and setup at `#/setup`. It is the Compose UI compiled to WebAssembly; rebuild it with `tools/dev/gradlew :apps:web-kmp:wasmJsBrowserDistribution`, and a reload picks it up without restarting the server.

The stack serves `http://127.0.0.1:18790` and keeps its test reader key in the git-ignored `.dev-stack/`. The server trusts only that loopback origin, so connect devices through `adb reverse tcp:18790 tcp:18790`, or for iOS simulators through `ssh -R 18790:127.0.0.1:18790` to the Mac. On macOS, run `xcodegen` in `apps/ios` and build the `WordPerch` scheme. `WordPerchUITests` drives the whole reader flow when given `TEST_RUNNER_WP_SERVER` and `TEST_RUNNER_WP_KEY`. Plugins are managed from the owner's page at `/reader/` and load without a restart.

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

## Current baseline and gaps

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
