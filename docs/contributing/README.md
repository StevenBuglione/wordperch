# Working on WordPerch

Browse the [project board](https://github.com/users/StevenBuglione/projects/1), [choose or propose a task](planning.md) with [`tools/dev/board`](board.md) and [install the Git hooks](releases.md#install-the-git-hooks) once per clone. To work on several items at once, see [parallel work](parallel-work.md).

## WordPerch 2.0

Start with the [sample app](#run-a-sample-library) to work on a feature, or the [WordPerch Studio](studio.md) for a visual change. An AI account and a personal book collection are both optional. For a self-hosted installation, use [Docker Compose](../../deploy/README.md).

### Find the code

Develop the reader and Studio in [apps/flutter](../../apps/flutter). Follow the [architecture guide](flutter-architecture.md) and [client verification guide](flutter-client.md) for scope and platform checks. The [reader behaviour reference](../tv-redesign/ux-lockdown-handoff.md) describes sheets, Back and the review flow.

Follow a book from [Home](../../apps/flutter/lib/reader/front/home_page.dart) to the [reader](../../apps/flutter/lib/reader/reading_page.dart), through the [Dart API client](../../apps/flutter/lib/data/api.dart) to the [Rust reading routes](../../crates/http/src/api/reading.rs).

| If you are changing | Start here |
| --- | --- |
| The phone's Notes tab and pages | [Notebook screens](../../apps/flutter/lib/reader/notebook), [their rules](../../apps/flutter/lib/domain/notebook), [saving](../../apps/flutter/lib/data/notebook) and [how it works](../v2.0/intelligence/notebook.md#on-the-phone) |
| A screen, route or gesture | [Reader](../../apps/flutter/lib/reader), [Studio entry point](../../apps/flutter/lib/studio.dart) and [sample scenarios](../../apps/flutter/lib/studio) |
| Color, spacing or motion | [Shared kit](../../apps/flutter/lib/kit.dart) and [UI components](../../apps/flutter/lib/ui) |
| Browser, phone, tablet or TV behavior | [Web host](../../apps/flutter/web_reader), [Android](../../apps/flutter/android), [Apple](../../apps/flutter/ios) and [native bridges](../../apps/flutter/lib/native) |
| Reading positions, coverage, study or provider types | [Dart domain rules](../../apps/flutter/lib/domain) and [the server's rules](../../crates/core) |
| Network requests and session handling | [Dart data layer](../../apps/flutter/lib/data), [HTTP contract](../../contracts/v2/setup.openapi.json) and [its Rust source](../../crates/contract) |
| Who may do what: roles, switches, API key scopes | [Roles and permissions](../v2.0/platform/permissions.md), [the policies](../../crates/permissions/policies) and [the one check](../../crates/http/src/api/access.rs) |
| Kavita, reader permissions, data or APIs | [Server map](rust.md#server-map) and [Kavita adapter](../../crates/kavita) |
| Books people add themselves | [Added books](../v2.0/platform/added-books.md), [the folders domain](../../crates/folders/src/adding) and [its requests](../../crates/http/src/api/adding.rs) |
| The server, its crates and build speed | [The Rust server](../v2.0/platform/rust-server.md), [Rust development](rust.md), [crates](../../crates) |
| A plugin or its runtime | [Plugin developer kit](../v2.0/platform/plugin-kit.md) and [its tools](../../tools/plugin-kit), [Publishing a plugin](../v2.0/platform/plugin-publishing.md), [Agent harness contract](../v2.0/platform/harness-contract.md), [Reading aloud](../v2.0/platform/reading-aloud.md), [Background music](../v2.0/platform/background-music.md), [Automations and hooks](../v2.0/platform/automations.md), [Plugin UI as data](../v2.0/platform/plugin-ui.md), [Extension points](../v2.0/platform/extension-points.md), [App store compliance](../v2.0/platform/store-compliance.md), [WebAssembly plugin runtime](../v2.0/platform/wasm-runtime.md), [Core boundary](../v2.0/platform/core-boundary.md), [agent runtime](../v2.0/platform/agent-runtime.md), [recipes for AI programs](../v2.0/platform/agent-recipes.md), [plugin API (WIT)](../../plugins/wit), [SDK](../../plugins/sdk), [Open Library example](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary), [host](../../crates/plugins) |
| Helpers people make themselves | [Design and what is built](../v2.0/platform/creations.md), [keeping them and the timer](../../crates/helpers), [requests](../../crates/http/src/api/helpers), [pages](../../apps/flutter/lib/reader/helpers), [the format](../../crates/creations-api), [reading, checking, describing and running one](../../crates/creations), [examples](../../tests/fixtures/creations) |
| A library provider or the native protocol | [Provider contract](../v2.0/platform/library-provider.md), [protocol](../v2.0/platform/library-protocol.md), [Kavita provider](../../crates/kavita), [protocol client](../../crates/library-provider-api), [contract tests and reference server](../../crates/testkit/src/library) |
| AI and its accounts | [Implementation and safety checks](../v2.0/intelligence/implementation.md), [the server's Intelligence](../../crates/intelligence), [its providers](../../crates/providers) and [the app's account screens](../../apps/flutter/lib/reader/intelligence) |
| Launcher artwork | [App icon masters and exports](../../design/brand) |
| Fixtures, install or recovery checks | [Synthetic fixtures](../../tests/fixtures), [integration tests](../../tests/integration), [verification commands](../../tools/verify) and [deployment](../../deploy) |
| Build conventions and dependency versions | [Cargo workspace](../../Cargo.toml) and [Nix flake](../../flake.nix) |

### Repository root

Keep the root for project documentation, tool configuration and commands that run from a fresh checkout. Cargo owns `Cargo.toml`, `Cargo.lock` and `.cargo/`; Nix owns `flake.nix`. `VERSION` is the release version, which Release Please maintains. The Flutter Android host keeps its own Gradle wrapper in [apps/flutter/android](../../apps/flutter/android). Docker Compose starts from [compose.yaml](../../compose.yaml). Put optional overrides in [deploy/](../../deploy), developer commands in [tools/](../../tools) and longer guides in [docs/](..).

Local `.dev-stack*` directories hold sample or private Playground state. The default `books/` mount and the server’s `data/` directory can contain personal reading data. Leave these out of Git and preserve them when cleaning build output.

### Run a sample library

Use Flutter 3.50.3, Python 3, Docker and the Rust toolchain that `tools/dev/cargo` provides ([Rust development](rust.md)). `nix build .#wordperch-server` also builds the Go helpers that run inside agent containers; a `tools/dev/cargo` build finds them through `WORDPERCH_AGENT_HELPERS`, and without them the server refuses agent runs. For Android builds on the NixOS workstation, first run `nix-build tools/android/sdk.nix -o .android-sdk`.

```sh
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
export WORDPERCH_RUST_SERVER=target/debug/wordperch
tools/dev/flutter-reader
python3 -I tools/dev/stack.py
```

Open [the sample reader](http://127.0.0.1:18791/reader/). The stack launches stock Kavita, loads original sample EPUBs, starts WordPerch and makes a WordPerch account for a test reader with their own Kavita account connected. It prints the path to a disposable `reader.json` under `.dev-stack-sample/`, which holds the username and password to sign in with. Ctrl+C removes that run’s files. Use a separate `WORDPERCH_DEV_STATE` and `WORDPERCH_DEV_PORT` for a second instance. The script refuses port 18790 on a computer with a [household installation](../../deploy/household/README.md), and any port already in use.

To use an existing Kavita server, set `WORDPERCH_DEV_KAVITA` to its origin before starting the script. Claim the server with the one-time code in `.dev-stack/claim.code` and enter the Kavita key on the setup screen. Keep private library data out of screenshots and test fixtures.

### Choose a client

- **Web** · Run `tools/dev/flutter-reader` to build `apps/flutter/build/reader`. Test setup, administration, keyboard controls and offline launches in the browser.
- **Android** · Use `tools/dev/flutter-native android` for an unsigned release package or `tools/dev/flutter-native emulator` for an isolated preview. For a connected development emulator, use `adb -s <serial> reverse tcp:18791 tcp:18791`. Leave the household TV’s tunnel on port 18790 untouched. Read the [native checks](flutter-client.md#native-checks) before connecting a device.
- **Phone screens on Android** · Use [`tools/dev/look`](phone-screens.md) for pictures and films of your worktree's app, several at once.
- **A server to try everything on** · [`tools/dev/sitting-machine`](sitting-machine.md) makes a throwaway one with the real installer, for a phone and a TV over https. [`tools/dev/one-sitting`](one-sitting.md) fills it with books, readers and a past.
- **iPhone and iPad** · On macOS, use `tools/dev/flutter-native simulator` or `tools/dev/flutter-native iphone`. The device package is unsigned. Signing and distribution are separate steps. See [how these builds reuse work](ios-builds.md).
- **Studio** · Use the [interactive reader review](../../apps/flutter/README.md). Its fixtures and simulated actions stay out of the production reader.

### Check a change

Use [Conventional Commits and the beta release workflow](releases.md). GitHub Actions runs only Google Release Please. Run the applicable checks locally from the repository root. Each crate keeps its tests in `src` and `tests`, and nextest runs every test in a sealed temporary home. `tests/integration` exercises installed components together.

| Scope | Command |
| --- | --- |
| Server, Flutter and unsigned Android build checks | `tools/dev/flutter-gate` |
| Shared reading, format, OPDS, assistant and plugin vectors in the server's crates | `./tools/verify fixture-parity` |
| Reader and UI | `tools/dev/flutter-review check` |
| Browser bundle | `tools/dev/flutter-reader` |
| Server, contract and Dart client | `tools/dev/rust-gate check` |
| Repository checks in Python, Node, Go and Java | `tools/dev/test-files run`, and `tools/dev/test-files run --clone` for those that need Git history |
| Checks of a built server and web reader | `tools/dev/rust-gate conformance-build`, `tools/dev/flutter-reader`, then `tools/dev/rust-gate server-run` |
| End-to-end household and browser | `./tools/verify household` after the sample build, with Docker, Python Playwright and Chromium available |
| Backup and restore | Run `python3 -I tests/integration/database_backup.py` after building the server. See [recovery procedures](../v2.0/WP-10-OPERATIONS.md). |

For the household test, install Playwright in a Python virtual environment. Set `CHROME_BIN` to a Chromium executable or run `python -m playwright install chromium` in that environment. `WEBKIT_BIN` and `FIREFOX_BIN` do the same for the other two engines. Every browser check starts its browsers through `tests/integration/browser.py`, which prints the engine and version and stops the check if another engine answers. To read what the server answered the app, use `answered` or `answers` from `tests/integration/answers.py`: Chromium sometimes drops the contents before a check reads them from `page.expect_response`. The test uses its own server and books. Use `./tools/verify household --private-ca --subpath` for the private TLS fixture or `./tools/verify household --same-origin-replacement` to exercise recovery after replacing the upstream server. For image tests, see [installation checks](../../deploy/README.md#reproduce-the-local-development-evidence).

Record what ran, including the build, transport and device for user-facing changes. See [current scope](../v2.0/IMPLEMENTATION_STATUS.md) and [agent publishing instructions](../../AGENTS.md#finish-and-publish-completed-work).
