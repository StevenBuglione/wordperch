# System design review

Reviewed December 9, 2026, against the code on `v2.0` (`c2634d1`). This chapter records what the review found, the design that replaces it, and the decisions it settled. Where it differs from the earlier chapters, this chapter wins, and the earlier chapter links here.

## What the review found

The 2.0 server already implements most of the reading journey and is verified against stock Kavita. Its organization made each further feature more expensive:

| Finding | Effect |
|---|---|
| One flat package. `Main.kt` held every route in one 1,090-line function, with about 90 error codes mapped in one `when`. | Every feature edit touched the same file, and no boundary told a reader where a feature ended. |
| `Library.kt` (about 1,400 lines) is a facade over every domain, holds all session and grant checks, and writes other domains' tables directly. | Two features cannot change in parallel without merge conflicts, and a table's rules live in more than one file. |
| The same SQL appears in several files: the reading-resource lookup 7 times, the active-reader join 5 times. `library_reader` is read or written by 10 files. | A schema change has to find every copy. |
| Two pairs of files call each other (reading evidence and shared reading, study notes and vault search). | Neither can move or be tested alone. |
| AI providers were chosen from environment variables at startup, and the study path bypassed the registry. | Adding a provider needed a code change, a release and a restart. |
| The OpenAPI contract covered about 80% of routes, and nothing checked the server against it. | Clients could drift from the server unnoticed. |
| Seven assistant and retention functions have no route or schedule. | Built and tested, but not reachable. |

## The design

```mermaid
flowchart TB
  subgraph Clients
    web["apps/web-kmp · Compose for the web (WebAssembly)"]
    android["apps/android · Compose (phone, tablet, Android TV)"]
    ios["apps/ios · Compose in a SwiftUI host (iPhone, iPad)"]
  end
  subgraph Shared["Kotlin Multiplatform"]
    core["shared/core · locators, ranges, pacing"]
    client["shared/client · typed API client, session, offline queue"]
    ui["ui/tokens · ui/kit · ui/screens"]
  end
  subgraph Server["services/server · one JVM process"]
    http["http · conventions, error mapping"]
    features["feature packages: install, library, content, reading, display, study, assistant, metadata, legacy, ops"]
    host["services/plugin-host · load, upgrade, unload"]
  end
  api["plugin/api · the only WordPerch code a plugin sees"]
  plugins["plugins/* · JARs in the plugins folder"]
  web --> ui
  web --> client
  client --> http
  android --> client
  ios --> client
  client --> core
  android --> ui
  ios --> ui
  http --> features
  features --> host
  host --> api
  plugins --> api
```

### Dependency rules

1. A plugin compiles against `plugin/api` only. At run time its class loader can reach the JDK and the shared API, Kotlin, coroutines and serialization runtimes, and nothing of the server.
2. `services/plugin-host` knows nothing about WordPerch's domain. It loads JARs, enforces permissions and keeps state through the `PluginStateStore` interface the server implements.
3. Feature packages in the server talk through functions, not each other's tables. Moving existing cross-table writes behind their owning feature is the next step (below). New code must not add cross-feature table access.
4. Screens in `ui/screens` take state and emit events. They never import networking or storage. `shared/client` owns both.
5. Generated code (OpenAPI types, design tokens) is checked into the source tree and regenerated in CI. A diff fails the build.

### Repository layout

| Path | Contents | Build |
|---|---|---|
| `build-logic/` | Gradle conventions: `wordperch.jvm`, `wordperch.plugin`, `wordperch.kmp`, `wordperch.compose` | included build |
| `plugin/api/` | The plugin API (stable, versioned by `PluginApi.MAJOR`) | `:plugin:api` |
| `services/plugin-host/` | The plugin runtime | `:services:plugin-host` |
| `services/server/` | The server, by feature package | `:services:server` |
| `plugins/` | First-party plugins, each its own module and JAR. `plugins/testing/` holds the runtime's fixtures. | `:plugins:*` |
| `shared/core/`, `shared/client/` | KMP logic and the API client | `:shared:*` |
| `ui/` | The Compose tokens, kit, screens and catalog renderer | `:ui:*` |
| `apps/web-kmp/`, `apps/android/`, `apps/ios/` | One app per platform family, all drawing the shared `ui/screens` | `:apps:web-kmp`, `:apps:android`, Xcode |
| `contracts/`, `fixtures/`, `design/` | API contract, shared fixtures, the Pencil kit export | — |
| `deploy/`, `ops/`, `tests/`, `tools/` | Packaging, operator scripts, cross-system tests, developer tooling (`tools/dev/gradlew`, `tools/dev/stack.py`) | — |

The 1.x reader (`src/`, `server/`, `ios/App`, `ios/Gateway`, `android-tv/`, `simulator/`, `public/`) stays at its paths until the V1 cutover in WP-09. `main` still ships it from those paths, and moving it now would make every merge from `main` conflict. At cutover it moves to `legacy/` in one commit, or is removed.

## The plugin runtime

The server is a JVM so it can load and unload code while it runs. Plugins are how WordPerch adds metadata sources, reading assistants, endpoints and views without a release.

**Install.** A plugin is one JAR with `META-INF/wordperch/plugin.json`: id, version, plugin API major, entry class, permissions and settings. An owner uploads it (`POST /api/v2/admin/plugins`), or an operator copies it into the plugins folder (`WORDPERCH_PLUGINS_DIR`, default `state/plugins`). The folder is the source of truth. A directory watcher, backed by a two-second poll for mounts without file events, reconciles the running set within seconds. A file still being copied is skipped until it has not changed for 750 ms.

**Approve.** The host reads the manifest without running any code. A new plugin waits in *awaiting approval* until the owner grants exactly the permissions it lists. An upgrade that asks for nothing new keeps running. One that asks for more goes back to awaiting approval. Required settings must be set before it starts.

**Run.** Each plugin gets its own class loader (`IsolatingClassLoader`). The plugin API and the Kotlin runtimes come from the host, so types match across the boundary. Everything else resolves inside the JAR or the JDK. Services check grants at the point of use:

| Permission | Allows |
|---|---|
| `storage` | Its own key-value store (`plugin_storage`), kept across upgrades and deleted on uninstall |
| `library:read` | Metadata sources, and book titles in book-detail views |
| `text:read` | Reading assistants, which receive passages of book text |
| `network:<host>` | HTTPS GETs to that host or `*.domain`. No redirects, 30-second timeout, 4 MiB limit. |

**Upgrade and unload.** The host marks the old version closing, so new calls go to the new version, and waits up to ten seconds for calls in progress. Then it cancels scheduled tasks, calls `stop()` and closes the class loader. It keeps a weak reference to each retired loader. `GET /api/v2/admin/plugins` lists any that the JVM still holds, which is how a leaking plugin shows up. A test proves the loader is collected.

**Extension points** (closed, defined by the host): `MetadataSources`, `ReadingAssistants`, `Endpoints` (served at `/api/v2/plugins/{id}/api/…`, owner- or reader-only), and `Views` (declarative, below). Plugin reading assistants join the provider registry. They need the same per-reader provider grant and remote-provider consent as built-in providers, and their quotes are checked against the passage the same way.

**Views (decision D-1).** A plugin returns a tree from a closed catalog (`ViewNode`: section, text, row, chips, link, button, progress) for a slot (home, book detail, settings). Each client renders the tree with its own kit components, so a plugin can add a panel to the TV, the phone and the web without shipping UI code. Adding a part to the catalog is an API minor release plus an app release.

**Trust.** JVM plugins run in the server process. The JDK no longer offers an in-process sandbox, so isolation protects against mistakes, not against a hostile plugin. The defenses are the owner's explicit approval, a manifest read before any code runs, permission checks on every host service, and no route from a plugin to the server's classes, database or credentials. A plugin that must not be trusted with the process belongs out of process. The API does not prevent adding that later.

**Failure.** A plugin whose `start()` throws is marked *failed* with the reason, and is not retried until its file or the owner's decision changes. Endpoint calls time out after 30 seconds, views after 5 and lookups after 15. A failing view is left out, and the rest of the page renders.

## The native apps

One Compose codebase draws every native screen. Android phones, tablets and TVs run it as `apps/android`. iPhone and iPad run it in a SwiftUI host, `apps/ios`. The browser host `apps/web-kmp` renders the shared reader, setup and owner administration screens using Compose for Kotlin/Wasm.

| Module | Holds | Depends on |
|---|---|---|
| `ui/tokens` | `Tokens.kt` and `KitMetrics.kt`, generated from `design/kit/*.json` by `design/pencil/scripts/compose_tokens.py` | — |
| `ui/kit` | Theme, fonts (Inter, Newsreader, both OFL), Lucide icons generated by `compose_icons.py`, and the kit parts (buttons, chips, rows, fields, covers, navigation, sheets) | `ui/tokens` |
| `ui/screens` | `AppModel`, the screens, plugin view rendering, and the iOS entry point `MainViewController()` | `ui/kit`, `shared/client` |
| `shared/client` | `WordPerchClient` (Ktor: OkHttp, Darwin, Java), the models, `StoredCookies` | — |
| `ui/catalog` | A desktop renderer that draws the kit and every screen for phone, tablet and TV against a fake server | `ui/screens` |

Gradle conventions `wordperch.kmp` and `wordperch.compose` in `build-logic/` give each module the same targets (desktop JVM, iosArm64, iosSimulatorArm64, Android) and SDK levels. A platform supplies only a `Platform`: device class, a key-value store for the session, a device name and a URL opener.

**Two ways in.** A phone or tablet signs in with the reader's library key and keeps a session cookie. A TV does not take a key. It pairs as a display: it shows a code, the reader enters it on their phone under Settings → Connect a TV (or on the web), and the TV then acts for that reader with its own revocable display session. Plugin views and reading progress resolve the display to its reader, so a TV shows the same views and resumes the same position.

**Ten-foot layout.** TV tokens are drawn for a 1920-point canvas, as on tvOS. `TvCanvas` sets the density so the screen is 1920 units wide on any panel. On a remote:

- The screen below the floating navigation is one focus group, and the navigation's arrow toward it enters the group. A scrolling column starts under the navigation, so geometric focus search alone cannot find it.
- A text field focuses like a button. Selecting it moves focus into the text and opens the keyboard. A text field that opens the keyboard as soon as it is focused traps the remote on the way past, and the keyboard takes the select key's release as a press of its own key.
- Each screen gives initial focus to its first action (Continue on the home and book screens).

**Reading position.** The touch reader lists the server's verified text blocks and holds space for unloaded blocks in proportion to their length, so it can open at the saved block. It saves only positions the reader scrolled to, with the revision it last saw. When another device moved on, it offers to go there. The TV reader pages through sections with the remote and saves through the display API.

**Building.** Use `tools/dev/gradlew` on Linux. It runs the wrapper under JDK 17 from nixpkgs, points Android builds at `.android-sdk` (`tools/android/sdk.nix`), and supplies the native libraries that Compose Desktop's renderer needs on NixOS. Compose 1.13 needs Android `compileSdk` 37.1, which `sdk.nix` adds from Google's repository by checksum. iOS builds on macOS: run `xcodegen` in `apps/ios`, and its build phase runs `./gradlew :ui:screens:embedAndSignAppleFrameworkForXcode`.

**Development stack.** `python3 -I tools/dev/stack.py` starts stock Kavita with eight original sample books, a test reader, the packaged server on `127.0.0.1:18790`, and the approved Open Library plugin. The server trusts only its own loopback origin, so devices reach it through `adb reverse tcp:18790 tcp:18790` or an SSH tunnel. The stack writes its test key under the git-ignored `.dev-stack/`.

## Server next steps

These are ordered so each leaves the tests green:

1. **Repositories per table group.** Move the duplicated lookups (reading resource text, active reader, reader name) into one function each in their owning package, and route the cross-feature writes in `Library.kt` through them.
2. **Split `Library`.** Each feature package gets its own service class built on a shared `ReaderAccess` (sign-in, grant, upstream check). `Library` shrinks to source switching.
3. **Per-feature error mapping.** Each package lists its failure codes and statuses, and `http` combines them. A test fails on a code with no status.
4. **Contract test.** A Kotlin test walks the Ktor route tree and fails on any route missing from `contracts/v2`, or any contract path with no route.
5. **Wire the unreached functions.** Dictation intake, retention cleanup and vault export get routes or schedules. Otherwise they are removed.

## Decisions settled by this review

D-0 and D-8 were accepted earlier. The review accepts the recommendations for D-1 to D-7 in [the product features chapter](08-product-features.md#conflicts-with-the-existing-plan):

- **D-1** Plugins return declarative views from the closed catalog, as implemented above.
- **D-2** Uploads go to one designated folder per uploads library, with a scan requested through the Kavita API.
- **D-3** Metadata changes stay as overrides. Writing into files is an admin opt-in that records old and new digests as the same edition.
- **D-4** No remote push in 2.x.
- **D-5** Evaluate adopting an audiobook server first, with a folder plugin as the fallback.
- **D-6** Reading together uses per-thread share grants, filtered by each viewer's confirmed range.
- **D-7** Third-party lookups are off in the local-only profile. In the plugin model, egress is a plugin's `network:` permission, which the owner approves and the plugin list shows. The Open Library plugin is the first example.

## Verification

| Check | Command | Result, December 9, 2026 |
|---|---|---|
| Server, plugin runtime and plugins | `./gradlew check` (Gradle 9.9.3, JDK 17.0.20.1) | 37 server tests (1 opt-in load test skipped), 9 plugin-host tests, 2 Open Library tests. All pass. |
| Live hot loading on the packaged server | `installDist`, then copy, replace and delete a JAR in `state/plugins` | One process throughout: v1 installed and awaited approval, ran once approved, was replaced by v2 with its storage kept, and was unloaded on delete (HTTP 404). |
| Plugins through the product | Owner page at `/reader/`, on the development stack | One process: Open Library turned off and on, the greeter uploaded and approved, its view shown on the Android phone, upgraded to v2 and removed. |
| Native apps on devices | `tools/dev/stack.py`, then each device | Android phone, tablet and TV emulators (API 36), a physical Sony BRAVIA (Android 12), and iPhone 17 and iPad Pro simulators (iOS 26.5, XCUITest `ReaderFlowTests`). All passed. See the [status ledger](IMPLEMENTATION_STATUS.md#december-9-native-apps-and-plugin-administration). |
