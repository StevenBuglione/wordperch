# Working on WordPerch

Browse the [project board](https://github.com/users/StevenBuglione/projects/1), [choose or propose a task](planning.md) and [install the Git hooks](releases.md#install-the-git-hooks) once per clone. To work on several items at once, see [parallel work](parallel-work.md).

## WordPerch 2.0

Start with the [sample app](#run-a-sample-library) to work on a feature, or the [Flutter Playground](../../apps/flutter/README.md) for a visual change. An AI account and a personal book collection are both optional. For a self-hosted installation, use [Docker Compose](../../deploy/README.md).

### Find the code

Develop the reader and Playground in [apps/flutter](../../apps/flutter). Follow the [migration plan](flutter-migration.md) and [qualification record](flutter-client.md) for scope, platform checks and rollback. The archived [Kotlin web client](https://github.com/StevenBuglione/wordperch/tree/db864662113a2885e69f3836181da25b6b8e7a00/apps/web-kmp) is the pre-cutover behavior and rollback reference. The [frozen Playground](https://github.com/StevenBuglione/wordperch/tree/0fc2f152278143116a1e92fa8a91528ee333a847/ui/catalog) is the prototype reference.

Follow a book from [Home](../../apps/flutter/lib/reader/home_hero.dart) to the [reader](../../apps/flutter/lib/reader/reading_page.dart), through the [Dart API client](../../apps/flutter/lib/data/api.dart) to the [Rust reading routes](../../crates/wordperch-http/src/api/reading.rs).

| If you are changing | Start here |
| --- | --- |
| A screen, route or gesture | [Reader](../../apps/flutter/lib/reader), [Playground](../../apps/flutter/lib/playground.dart) and [prototype features](../../apps/flutter/lib/features) |
| Color, spacing or motion | [Shared kit](../../apps/flutter/lib/kit.dart) and [UI components](../../apps/flutter/lib/ui). The [archived design kit](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/design/kit) holds the Kotlin-era reference measurements |
| Browser, phone, tablet or TV behavior | [Web host](../../apps/flutter/web_reader), [Android](../../apps/flutter/android), [Apple](../../apps/flutter/ios) and [native bridges](../../apps/flutter/lib/native) |
| Reading positions, coverage, study or provider types | [Dart domain rules](../../apps/flutter/lib/domain) and [the server's rules](../../crates/wordperch-domain) |
| Network requests and session handling | [Dart data layer](../../apps/flutter/lib/data), [HTTP contract](../../contracts/v2/setup.openapi.json) and [its Rust source](../../crates/wordperch-api) |
| Kavita, reader permissions, data or APIs | [Server map](rust.md#server-map) and [Kavita adapter](../../crates/wordperch-kavita) |
| The server, its crates and build speed | [Rust server record](../v2.0/platform/rust-server.md), [Rust development](rust.md), [crates](../../crates) |
| A plugin or its runtime | [Plugin developer kit](../v2.0/platform/plugin-kit.md) and [its tools](../../tools/plugin-kit), [Publishing a plugin](../v2.0/platform/plugin-publishing.md), [Automations and hooks](../v2.0/platform/automations.md), [Plugin UI as data](../v2.0/platform/plugin-ui.md), [Extension points](../v2.0/platform/extension-points.md), [App store compliance](../v2.0/platform/store-compliance.md), [WebAssembly plugin runtime](../v2.0/platform/wasm-runtime.md), [Core boundary](../v2.0/platform/core-boundary.md), [agent runtime](../v2.0/platform/agent-runtime.md), [plugin API (WIT)](../../plugins/wit), [SDK](../../plugins/sdk), [Open Library example](../../plugins/open-library), [host](../../crates/wordperch-plugins); the retired Java system's [plugin API](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api) and [host](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/plugin-host) |
| A library provider or the native protocol | [Provider contract](../v2.0/platform/library-provider.md), [protocol](../v2.0/platform/library-protocol.md), [Kavita provider](../../crates/wordperch-kavita), [protocol client](../../crates/wordperch-library-protocol), [contract tests and reference server](../../crates/wordperch-testkit/src/library) |
| AI or optional personal accounts | [Implementation and safety checks](../v2.0/intelligence/implementation.md), [the server's Intelligence](../../crates/wordperch-intelligence) and device account adapters for [Android](../../apps/flutter/android/app/src/debug/kotlin/wordperch/connector) and [Apple](../../shared/accounts/src/ios/swift) |
| Launcher artwork | [App icon masters and exports](../../design/brand) |
| Fixtures, install or recovery checks | [Synthetic fixtures](../../tests/fixtures), [integration tests](../../tests/integration), [verification commands](../../tools/verify) and [deployment](../../deploy) |
| Build conventions and dependency versions | [Cargo workspace](../../Cargo.toml), [Nix flake](../../flake.nix) and the Android host's [version catalog](../../apps/flutter/android/gradle/libs.versions.toml) |

### Repository root

Keep the root for project documentation, tool configuration and commands that run from a fresh checkout. Cargo owns `Cargo.toml`, `Cargo.lock` and `.cargo/`; Nix owns `flake.nix`. The Flutter Android host keeps its own Gradle wrapper and version catalog in [apps/flutter/android](../../apps/flutter/android); the root `gradle/` holds only the release version file, `wordperch-version.txt`. Docker Compose starts from [compose.yaml](../../compose.yaml). Put optional overrides in [deploy/](../../deploy), developer commands in [tools/](../../tools) and longer guides in [docs/](..).

Local `.dev-stack*` directories hold sample or private Playground state. The default `books/` mount and the server’s `data/` directory can contain personal reading data. Leave these out of Git and preserve them when cleaning build output.

### Run a sample library

Use Flutter 3.47.4, Python 3, Docker and the Rust toolchain that `tools/dev/cargo` provides ([Rust development](rust.md)). `nix build .#wordperch-server` also builds the Go helpers that run inside agent containers; a `tools/dev/cargo` build finds them through `WORDPERCH_AGENT_HELPERS`, and without them the server refuses agent runs. For Android builds on the NixOS workstation, first run `nix-build tools/android/sdk.nix -o .android-sdk`.

```sh
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
export WORDPERCH_RUST_SERVER=target/debug/wordperch
tools/dev/flutter-reader
python3 -I tools/dev/stack.py --flutter
```

Run the installed-client comparisons from [the pinned shipping revision](../../tests/integration/flutter_shipping.py) with disposable data. The development stack validates the Flutter reader even if a stale Kotlin bundle exists.

Open [the sample reader](http://127.0.0.1:18791/reader/). The stack launches stock Kavita, loads original sample EPUBs, creates a test reader and starts WordPerch. It prints the path to a disposable `reader.key` under `.dev-stack-sample/`. Ctrl+C removes that run’s files. Use a separate `WORDPERCH_DEV_STATE` and `WORDPERCH_DEV_PORT` for a second instance. The script refuses port 18790 on a computer with a [household installation](../../deploy/household/README.md), and any port already in use.

To use an existing Kavita server, set `WORDPERCH_DEV_KAVITA` to its origin before starting the script. Claim the server with the one-time code in `.dev-stack/claim.code` and enter the Kavita key on the setup screen. Keep private library data out of screenshots and test fixtures.

### Choose a client

- **Web** · Run `tools/dev/flutter-reader` to build `apps/flutter/build/reader`. Test setup, administration, keyboard controls and offline launches in the browser.
- **Android** · Use `tools/dev/flutter-native android` for an unsigned release package or `tools/dev/flutter-native emulator` for an isolated preview. For a connected development emulator, use `adb -s <serial> reverse tcp:18791 tcp:18791`. Leave the household TV’s tunnel on port 18790 untouched. Read the [native checks](flutter-client.md#native-checks) before connecting a device.
- **iPhone and iPad** · On macOS, use `tools/dev/flutter-native simulator` or `tools/dev/flutter-native iphone`. The device package is unsigned. Signing and distribution are separate steps.
- **Playground** · Use the [synthetic comparison](../../apps/flutter/README.md). Its fixtures and simulated actions stay out of the production reader.

### Check a change

Use [Conventional Commits and the beta release workflow](releases.md). GitHub Actions runs only Google Release Please. Run the applicable checks locally from the repository root. Each crate keeps its tests in `src` and `tests`, and nextest runs every test in a sealed temporary home. `tests/integration` exercises installed components together.

| Scope | Command |
| --- | --- |
| Server, Flutter and unsigned Android build checks | `tools/dev/flutter-gate` |
| Shared reading, format, OPDS, OpenUI, assistant and plugin vectors in the server's crates | `./tools/verify fixture-parity` |
| Reader and UI | `tools/dev/flutter-review check` |
| Browser bundle | `tools/dev/flutter-reader` |
| Server, contract and Dart client | `tools/dev/rust-gate check` |
| Reading fixtures and repository checks | `python3 -m unittest discover -s tests/integration` |
| End-to-end household and browser | `./tools/verify household --flutter` after the sample build, with Docker, Python Playwright and Chromium available |
| Backup and restore | Run `python3 -I tests/integration/database_backup.py` after building the server. See [recovery procedures](../v2.0/WP-10-OPERATIONS.md). |

For the household test, install Playwright in a Python virtual environment. Set `CHROME_BIN` to a Chromium executable or run `python -m playwright install chromium` in that environment. The test uses its own server and books. Use `./tools/verify household --flutter --private-ca --subpath` for the private TLS fixture or `./tools/verify household --flutter --same-origin-replacement` to exercise recovery after replacing the upstream server. For image tests, see [installation checks](../../deploy/README.md#reproduce-the-local-development-evidence).

Record what ran, including the build, transport and device for user-facing changes. See [current scope](../v2.0/IMPLEMENTATION_STATUS.md) and [agent publishing instructions](../../AGENTS.md#finish-and-publish-completed-work).
