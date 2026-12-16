# Working on WordPerch

Browse the [project board](https://github.com/users/StevenBuglione/projects/1), [choose or propose a task](planning.md) and [install the Git hooks](releases.md#install-the-git-hooks) once per clone. To work on several items at once, see [parallel work](parallel-work.md).

## WordPerch 2.0

Start with the [sample app](#run-a-sample-library) to work on a feature, or the [Playground](../tv-redesign/ux-lockdown-handoff.md) for a visual change. An AI account and a personal book collection are both optional. For a self-hosted installation, use [Docker Compose](../../deploy/README.md).

### Find the code

The [Flutter comparison](../../apps/flutter/README.md) is an isolated design review. Follow the [client migration and retirement plan](flutter-migration.md) for scope, evidence and owner approval. See the [Flutter client boundary and local checks](flutter-client.md) for the server integration.

One [Gradle build](../../settings.gradle.kts) connects the clients and server. Follow a book from [Home](../../ui/screens/src/commonMain/kotlin/wordperch/ui/screens/library/Home.kt) to the [reader](../../ui/screens/src/commonMain/kotlin/wordperch/ui/screens/reader/Reader.kt), through [WordPerchClient](../../shared/client/src/commonMain/kotlin/wordperch/client/WordPerchClient.kt) to the [reading routes](../../services/server/src/main/kotlin/wordperch/server/reading/ReadingRoutes.kt).

| If you are changing | Start here |
| --- | --- |
| A screen, route or gesture | [Compose feature packages](../../ui/screens/README.md) and [reusable controls](../../ui/kit) |
| Color, spacing or motion | [Design sources](../../design/kit) and [Kotlin tokens](../../ui/tokens) |
| Browser, phone, tablet or TV behavior | [Web host](../../apps/web-kmp), [Android host](../../apps/android), [Apple host](../../apps/ios) and the platform source sets in `ui/screens` |
| Reading positions, coverage, study or provider types | [Shared core](../../shared/core/src/commonMain/kotlin/wordperch) |
| Network requests and session handling | [Shared client](../../shared/client) and [HTTP contract](../../contracts/v2/setup.openapi.json) |
| Kavita, reader permissions, data or APIs | [Kotlin server](../../services/server/README.md) |
| A plugin or its runtime | [Plugin developer kit](../v2.0/platform/plugin-kit.md), [Automations and hooks](../v2.0/platform/automations.md), [Plugin UI as data](../v2.0/platform/plugin-ui.md), [Extension points](../v2.0/platform/extension-points.md), [App store compliance](../v2.0/platform/store-compliance.md), [WebAssembly plugin runtime](../v2.0/platform/wasm-runtime.md), [Core boundary](../v2.0/platform/core-boundary.md), [agent runtime](../v2.0/platform/agent-runtime.md), [Plugin API](../../plugins/api), [Open Library example](../../plugins/open-library), [host](../../services/plugin-host) |
| A library provider or the native protocol | [Provider contract](../v2.0/platform/library-provider.md), [protocol](../v2.0/platform/library-protocol.md), [Kavita provider](../../plugins/kavita), [protocol client](../../plugins/library-protocol), [contract tests and reference server](../../plugins/testing/library-contract) |
| AI or optional personal accounts | [Implementation and safety checks](../v2.0/intelligence/implementation.md), [JVM contracts](../../shared/intelligence) and [connector](../../apps/connector) |
| Launcher artwork | [App icon masters and exports](../../design/brand) |
| Fixtures, install or recovery checks | [Synthetic fixtures](../../tests/fixtures), [integration tests](../../tests/integration), [verification commands](../../tools/verify) and [deployment](../../deploy) |
| Build conventions and dependency versions | [Build logic](../../build-logic/src/main/kotlin), [version catalog](../../gradle/libs.versions.toml) |

### Repository root

Keep the root for project documentation, tool configuration and commands that run from a fresh checkout. Gradle owns the wrapper, build scripts, lockfiles and `kotlin-js-store/`. Docker Compose starts from [compose.yaml](../../compose.yaml). Put optional overrides in [deploy/](../../deploy), developer commands in [tools/](../../tools) and longer guides in [docs/](..).

Local `.dev-stack*` directories hold sample or private Playground state. The default `books/` mount and the server’s `data/` directory can contain personal reading data. Leave these out of Git and preserve them when cleaning build output.

### Run a sample library

Use JDK 17, Python 3 and Docker. Go 1.26 builds the egress proxy that ships with the server; without it the server is built without the proxy. The desktop renderer uses a JDK 21 toolchain. The Gradle wrapper manages the web toolchain. On the NixOS workstation, first run `nix-build tools/android/sdk.nix -o .android-sdk` and substitute `tools/dev/gradlew` for `./gradlew`. Use `nix shell nixpkgs#jdk17 -c python3 -I tools/dev/stack.py` to start the stack there.

```sh
./gradlew :services:server:installDist :plugins:open-library:jar :apps:web-kmp:verifyWebDistribution
python3 -I tools/dev/stack.py
```

To rehearse the [Flutter port with the sample library](flutter-client.md#disposable-stock-library), omit the Gradle web task, run `tools/dev/flutter-reader` separately and pass `--flutter` to `stack.py`.

Open [the sample reader](http://127.0.0.1:18791/reader/). The stack launches stock Kavita, loads original sample EPUBs, creates a test reader and starts WordPerch. It prints the path to a disposable `reader.key` under `.dev-stack-sample/`. Ctrl+C removes that run’s files. Use a separate `WORDPERCH_DEV_STATE` and `WORDPERCH_DEV_PORT` for a second instance. The script refuses port 18790 on a computer with a [household installation](../../deploy/household/README.md), and any port already in use.

To use an existing Kavita server, set `WORDPERCH_DEV_KAVITA` to its origin before starting the script. Claim the server with the one-time code in `.dev-stack/claim.code` and enter the Kavita key on the setup screen. Keep private library data out of screenshots and test fixtures.

### Choose a client

- **Web** · Kotlin/Wasm runs the shared screens at `/reader/`. Setup and administration live at `#/setup` and `#/admin`. Rebuild with `./gradlew :apps:web-kmp:verifyWebDistribution` and reload. The server reads `apps/web-kmp/build/dist/wasmJs/productionExecutable`. Verify routing, offline behavior and keyboard interaction in a browser.
- **Android** · Set `ANDROID_HOME` to an SDK with platforms 37.1 and 37.2 and build tools 36.0.0. Run `./gradlew :apps:android:assembleDebug` for phone, tablet and TV. Use `adb -s <serial> reverse tcp:18791 tcp:18791` for a connected development device, which leaves the household TV's 18790 tunnel alone.
- **iPhone and iPad** · On macOS, run `xcodegen` in `apps/ios` and build the `WordPerch` scheme in Xcode. The UI tests use `TEST_RUNNER_WP_SERVER` and `TEST_RUNNER_WP_KEY` with a disposable account.
- **Desktop Playground** · [Run a preview or render the screen matrix](../tv-redesign/ux-lockdown-handoff.md). This is a development tool. The desktop reading client is the web app.

### Check a change

Use [Conventional Commits and the beta release workflow](releases.md). GitHub Actions runs only Google Release Please. Run the applicable checks locally from the repository root. Let one Gradle invocation finish before launching another that writes to the same module outputs. The test modules use their usual Gradle source sets. `tests/integration` exercises installed components together.

| Scope | Command |
| --- | --- |
| Kotlin build and tests, including Android | `./gradlew check` |
| Shared reading vectors on JVM and Wasm | `./tools/verify fixture-parity` |
| Reader and UI | `./gradlew :shared:client:desktopTest :ui:kit:desktopTest :ui:screens:desktopTest` |
| Browser bundle | `./gradlew :apps:web-kmp:verifyWebDistribution` |
| Server and connector | `./gradlew :services:server:test :apps:connector:test` |
| Reading fixtures and repository checks | `python3 -m unittest discover -s tests/integration` |
| End-to-end household and browser | `./tools/verify household` after the sample build, with Docker, Python Playwright and Chromium available |
| Web reader Escape | Run `python3 -I tests/integration/escape_back.py` after `:apps:web-kmp:verifyWebDistribution :services:server:distZip`, with Python Playwright, WebKit and Chromium. One Escape from a book page, shelf, reader, sheet or menu must go back exactly one step. |
| Backup and restore | Run `python3 -I tests/integration/database_backup.py` after `:services:server:installDist`. See [recovery procedures](../v2.0/WP-10-OPERATIONS.md). |

For the household test, install Playwright in a Python virtual environment. Set `CHROME_BIN` to a Chromium executable or run `python -m playwright install chromium` in that environment. The test uses its own server and books. Use `./tools/verify household --private-ca --subpath` for the private TLS fixture or `./tools/verify household --same-origin-replacement` to exercise recovery after replacing the upstream server. For image tests, see [installation checks](../../deploy/README.md#reproduce-the-local-development-evidence).

Record what ran, including the build, transport and device for user-facing changes. See [current scope](../v2.0/IMPLEMENTATION_STATUS.md) and [agent publishing instructions](../../AGENTS.md#finish-and-publish-completed-work).
