# Architecture, ownership and adoption

## Change the boundaries before changing the languages

The existing gateway accepts one OPDS configuration and one gateway identity. Its README advises a separate gateway and database for each library owner. The shared TypeScript reader centralizes navigation, transfers, display and assistant state in a 2,835-line `src/app.ts`. Android TV ships Kotlin and a browser renderer, and prepares content using tooling under a design directory. The separately signed iPhone Perch host owns Bluetooth lifecycle. Parts of live presentation and generation still live in process memory. Each design made a pilot possible. Together they explain why changing a server address, adding a second reader or reinstalling a client can require developer intervention. [Current architecture](../contributing/architecture.md) · [Gateway operations](../contributing/gateway.md) · [Release evidence](../contributing/release.md)

The deployable unit for 2.0 is a modular Kotlin/JVM server serving a compiled web UI, one local SQLite data set and a private directory for content-addressed assets. Optional services expose documented local interfaces. Run web requests, the durable dispatcher and a bounded number of workers under one server installation to start. Keep external CLI/provider processes outside the trusted database and credentials boundary. Prefer an isolated optional adapter service when a provider needs its own operating system account, SDK or writable profile. Place domain policy in Kotlin, share pure client-relevant logic through KMP, and inject OS adapters at the host. Keep scheduling, file access, network authorization and provider policy on the server.

```mermaid
flowchart TD
    Web["Web or iPhone UI"] --> Server["WordPerch server on the user's host"]
    TV["TV or glasses host"] --> Server
    Server --> Kavita["Stock Kavita under each reader's grant"]
    Server --> Store["WordPerch database and assets"]
    Server --> Runner["Optional isolated provider adapter"]
    Runner --> Local["Local model or official harness"]
    Runner --> Remote["Explicitly selected external provider"]
```

## Who controls each record

| Information | Authority and reconciliation |
| --- | --- |
| Media files, canonical catalog, collections, covers, library and user access | Kavita manages these. WordPerch caches a permission-filtered view and joins it to local records. Read through the user's scoped adapter. Recheck privileges before acquisition, enrichment and delivery. Preserve the upstream provenance when an editor adds a local display override. |
| Edition text, prepared blocks, chapter order, token positions | Derive from a verified source resource. Record the source hash and text algorithm version. Store derived content under WordPerch control. Rebuild only from matching bytes and the recorded algorithm. |
| Exact restart point and confirmed reading | Separate per-user records. A seek, TV preview or rough upstream progress cannot grant spoiler scope. Map coarse progress only when the versioned adapter can round-trip it with declared loss. |
| Notes, recordings, sessions, paired devices, preferences, job history, edits and exports | WordPerch owns user-scoped records on this installation. A shared display receives a revocable projection of one session. Immutable blobs may deduplicate internally. Content equality confers no access. |
| Device playback, microphone permissions, offline files and queued edits | The device owns local state until the server acknowledges a durable operation. Preserve pending items across restarts. Partition downloads and caches by installation and principal. |
| Provider account and credentials | The provider governs login and permitted usage. WordPerch stores scoped references and any approved local secret encrypted, separates instance and personal profiles, records consent and revocation. |
| Network identity, access and TLS | The operator's tailnet or HTTPS proxy. Reachability is distinct from reader identity. All authenticated routes continue to enforce WordPerch grants. |

## Repository layout to introduce incrementally

These are proposed **destinations**, not paths on the baseline. Use the project Gradle wrapper, version catalog and existing npm lockfile/workspaces. Keep one package manager in the UI. Introduce a path at the first packet that needs it. Standardize a tested JDK for the new JVM build and retain the baseline Android toolchain while it is supported.

| Destination | Responsibility and forbidden dependency |
| --- | --- |
| `contracts/` and `fixtures/v2/` | Versioned OpenAPI, JSON Schemas for event payloads/enrichment/exports, capability identifiers, executable positive and negative examples, stock-Kavita captures. Generate TypeScript client DTOs and verify Kotlin serialization in CI. Keep auth and presentation behavior out of generated types. |
| `shared/core/` | KMP module for canonical locators, read-range math, revision and receipt value types, deterministic text or pacing behavior needed by multiple targets. Include common tests and target-specific vectors. JVM + Kotlin/JS first, Android/iOS consume through stable facades as needed. Export a small typed JS facade with explicit scalar/array boundaries. Keep all authoritative entitlement checks server-side. |
| `services/server/` | Ktor JVM HTTP layer, auth/session, Kavita adapter, persistence and migrations, jobs, notebook, settings, static UI hosting. Organize packages by feature. Isolate upstream DTOs in the adapter. Keep pure logic out of route handlers. |
| `design/kit/`, `design/pencil/scripts/`, `design/fixtures/` | The design kit exported from Pencil: tokens, component contracts, goldens and layout boxes, the export and drawing scripts, and shared sample data. Generated only by the export step in [the design kit chapter](09-design-kit.md). Never edited by hand. |
| `ui/tokens/`, `ui/kit/`, `ui/screens/`, `ui/fixtures/`, `ui/catalog/` | Compose Multiplatform: generated tokens (also emitting Swift and CSS), WordPerch's components, stateless screens per inventory row, screen fixtures and the desktop catalog that renders goldens. Screens depend on the kit and on view models, never on network or storage code. |
| `apps/web-kmp/` | The web app: the shared Compose screens (`ui/screens`) compiled to WebAssembly, so the browser shows the same UI as the phone, tablet and TV apps. It holds the reader, first-run setup and server admin. The earlier React and Astryx web app was retired on December 10. |
| Existing `ios/`, `android-tv/`, Even entry and simulator | Native device lifecycle, transport, secure storage, D-pad, audio/background behavior, and store packaging. One thin adapter per OS/SDK. Same wire contracts, feature catalog and fixtures as production web. |
| `deploy/`, `ops/`, `tests/integration/` | Release bundle and lock, setup/restore/update entry points, synthetic install harnesses, versioned upgrade samples, and completed evidence. Keep the Docker control plane out of the web process. |

Align alternative module names proposed in a component chapter to these ownership boundaries in WP-00. Change module names in one reviewed layout decision and its dependent commands. Persist wire types once in `contracts/`. A model proposed by a library adapter, the assistant, or a UI component may never silently become a second public protocol.

## Dependency register

Status here is a design decision. Support means a pinned artifact passed the tests in the release matrix. For each selected dependency, check in a record with upstream owner/URL, release tag and revision, registry and per-platform digest where relevant, license and notice file, required capabilities, interface used, data sent, upgrade owner, maintenance signal, last compatibility run and replacement/disable procedure. Record SDK redistribution terms before bundling binaries or models.

| Adopt or evaluate | Decision and first experiment |
| --- | --- |
| [Kavita](https://github.com/Kareadita/Kavita) and [stock HTTP API](https://wiki.kavitareader.com/guides/api/) | Reference library. Test an unmodified stable image with two real users and a source rescan. Use upstream UI for initial account/library/scan. Keep acquisition and progress contracts in one adapter. Read upstream artwork, avoid regenerating it by default. |
| [Ktor](https://ktor.io/docs/server-testing.html), [Kotlin Multiplatform](https://kotlinlang.org/docs/multiplatform/multiplatform-share-on-platforms.html) | Use JVM for the app and KMP where there are actual consumers. Test the JS export in a real browser and the native mapping in a host. Persist a golden anchor acceptance corpus before changing parsing. |
| [EPUB 3.3](https://www.w3.org/TR/epub-33/), [Readium locator model](https://readium.org/architecture/models/locators/) | Evaluate maintained EPUB parsing/reading libraries against the baseline normalization corpus, media support, licensing and target size. Keep an explicit WordPerch text-version extension for exact RSVP. Treat an interoperable href/locator as a useful external reference. Prove a word match with edition and normalized text. |
| [Compose Multiplatform](https://kotlinlang.org/docs/multiplatform/supported-platforms.html), existing React/Astryx for the web, Even SDK and Mentra | Decision D-0 ([design kit](09-design-kit.md)): Compose Multiplatform renders the product UI on Android, Android TV, iPhone and iPad. The web stays on React/Astryx. Apple TV and system surfaces use their native frameworks with generated tokens. Capacitor and the TV WebView are retired as each Compose host reaches parity. Prove host-specific constraints with physical checks. Record and periodically re-evaluate the pinned Mentra patch. Preserve upstream attribution and notices. |
| [SQLite](https://sqlite.org/wal.html), [db-scheduler](https://github.com/kagkarlsson/db-scheduler) | One writable local DB and a durable JVM scheduler candidate. Validate actual SQLite support in the chosen release, busy behavior, lease takeover and single-writer throughput. If it fails, record the measured failure and test the smallest maintained alternative before introducing a broker or a second DB. |
| [Docker Compose](https://docs.docker.com/compose/how-tos/profiles/), [Tailscale Serve](https://tailscale.com/docs/features/tailscale-serve) | Standard installation and private ingress. Support operator-supplied HTTPS. Users may bring existing networking or run the tested Tailscale container. An operator who requires independent network coordination can supply their own ingress. |
| [Ollama](https://docs.ollama.com/capabilities/structured-outputs), [T3 Code](https://t3.codes/docs/cli), [ACP](https://agentclientprotocol.com/get-started/introduction), official vendor SDKs/CLIs | Local provider first. Compare headless T3, an appropriate ACP adapter and direct official harnesses per provider. Choose the first maintained option that satisfies the entire acceptance suite. Local inference, remote inference and a coding harness are separate capabilities. |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp), existing OS audio and synthesis | Optional transcription via an operator-supplied local service or pinned supported profile, with explicit model installation and license. Require a bounded audio test on CPU. Use host audio APIs for delivery. Select higher-cost realtime only after consent and hardware proof. |
| [Renovate](https://docs.renovatebot.com/modules/manager/docker-compose/), [GitHub attestations](https://cli.github.com/manual/gh_attestation_verify), [restic](https://restic.readthedocs.io/en/stable/045_working_with_repos.html) | Existing tools can propose dependency changes, verify release artifacts, and move snapshots to an operator's backup system. WordPerch owns the compatibility lock, database-consistent export and smoke checks. No custom update daemon or backup transport in the server. |
| calibre OPDS and local EPUB import | Preserve local import/offline reading. Keep legacy calibre access via a constrained compatibility adapter or the documented v1 migration path until a scoped replacement passes. Advertise exactly which mode was qualified. Kavita is the mandatory v2 reference and the sole library server in the supported Compose bundle. |

## Decisions requiring measurements

1. **Upstream permissions and edition identity.** Run real grant/denial, duplicate-title, changed-byte and pagination fixtures before any backend port. An unavailable upstream capability disables the corresponding action and displays the reason.
2. **Canonical text and host distribution.** Resolve text/offset parity, browser bundle cost, actual TV/device behavior and the Even-origin constraint before promising one build. Keep a recorded alternative for each failing host.
3. **Hardware and inference.** Default core installation must run without GPU, model downloads or external inference. Publish measured sizes, peak memory, disk high-water mark and latency for core and each optional profile separately.
4. **Database limit.** Exercise progress writes, a scheduled batch, a live display, authenticated reads and a backup concurrently under a documented budget. Tune bounded workers and indexes first. A future database choice needs measured contention or an explicit multi-host requirement.
5. **Service lifecycle.** Test each approved combination on both CPU architectures intended for release and prove backup and rollback from an induced migration failure. A failing profile stays out of the install matrix until recovered.
